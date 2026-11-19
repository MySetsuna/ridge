//! HostLink: the shared client's single background link to a Ridge kernel.
//!
//! One worker thread owns the connection and the pane output leases (attach /
//! poll / resync); it feeds typed [`HostEvent`]s through a queue bounded by
//! BOTH event count and byte count (blocking backpressure, no silent drop) and
//! executes [`HostCommand`]s in submission order. The UI side is a single
//! writer draining bounded batches per frame. Dropping the link cancels,
//! joins and leaves the Host sessions alive (detach).

use crate::events::{HostCommand, HostEvent};
#[cfg(not(target_arch = "wasm32"))]
use crate::ids::{PaneKey, RuntimeEpoch};
#[cfg(not(target_arch = "wasm32"))]
use ridge_kernel::client::{self, KernelPtyOutput};
#[cfg(not(target_arch = "wasm32"))]
use ridge_kernel::registry::KernelEndpoint;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use uuid::Uuid;

const MAX_QUEUE_EVENTS: usize = 512;
const MAX_QUEUE_BYTES: usize = 8 * 1024 * 1024;
const MAX_BATCH_BYTES: usize = 64 * 1024;
const POLL_TIMEOUT_MS: u64 = 60;
const POLL_MAX_FRAMES: usize = 32;
const CMD_QUEUE_CAP: usize = 256;
const IDLE_RECV_TIMEOUT: Duration = Duration::from_millis(150);

struct QueueState {
    items: VecDeque<HostEvent>,
    bytes: usize,
    closed: bool,
}

/// Bounded (count + bytes) event queue: producers block under pressure, the
/// consumer drains a per-frame budget, closing wakes everybody up.
struct EventQueue {
    state: Mutex<QueueState>,
    cv: Condvar,
    cap_events: usize,
    cap_bytes: usize,
}

impl EventQueue {
    fn new(cap_events: usize, cap_bytes: usize) -> Self {
        Self {
            state: Mutex::new(QueueState {
                items: VecDeque::new(),
                bytes: 0,
                closed: false,
            }),
            cv: Condvar::new(),
            cap_events,
            cap_bytes,
        }
    }

    fn push(&self, event: HostEvent) {
        let cost = event.approx_bytes();
        let mut state = self.state.lock().unwrap();
        while !state.closed
            && (state.items.len() >= self.cap_events || state.bytes + cost > self.cap_bytes)
        {
            state = self.cv.wait(state).unwrap();
        }
        if state.closed {
            return;
        }
        state.items.push_back(event);
        state.bytes += cost;
        self.cv.notify_all();
    }

    fn drain(&self, budget: usize) -> Vec<HostEvent> {
        let mut state = self.state.lock().unwrap();
        let take = budget.min(state.items.len());
        let out: Vec<HostEvent> = state.items.drain(..take).collect();
        let freed: usize = out.iter().map(HostEvent::approx_bytes).sum();
        state.bytes = state.bytes.saturating_sub(freed);
        self.cv.notify_all();
        out
    }

    fn close(&self) {
        let mut state = self.state.lock().unwrap();
        state.closed = true;
        self.cv.notify_all();
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Watch {
    key: PaneKey,
    lease: Uuid,
}

/// The UI-facing end of the Host link. The UI is the single event writer.
pub struct HostLink {
    cmd: SyncSender<HostCommand>,
    events: Arc<EventQueue>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl HostLink {
    /// Connect to a healthy kernel endpoint and start the owned worker.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn connect(endpoint: KernelEndpoint) -> Result<Self, String> {
        if !client::health_ok(&endpoint) {
            return Err("kernel endpoint is not healthy".into());
        }
        let events = Arc::new(EventQueue::new(MAX_QUEUE_EVENTS, MAX_QUEUE_BYTES));
        let stop = Arc::new(AtomicBool::new(false));
        let (cmd, cmd_rx) = sync_channel::<HostCommand>(CMD_QUEUE_CAP);
        let worker = {
            let events = events.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("ridge-host-link".into())
                .spawn(move || worker_loop(endpoint, events, cmd_rx, stop))
                .map_err(|error| format!("spawn host link worker: {error}"))?
        };
        Ok(Self {
            cmd,
            events,
            stop,
            worker: Some(worker),
        })
    }

    /// Submit a command. Order is preserved; a full queue returns an explicit
    /// error instead of silently dropping (stdin/approval traffic must never
    /// vanish). Stdin batches above the byte bound are rejected for the caller
    /// to split, keeping one command = one ordered batch.
    pub fn send(&self, command: HostCommand) -> Result<(), String> {
        if let HostCommand::WriteStdin { bytes, .. } = &command {
            if bytes.len() > MAX_BATCH_BYTES {
                return Err(format!(
                    "stdin batch {} exceeds bound {MAX_BATCH_BYTES}; split it",
                    bytes.len()
                ));
            }
        }
        match self.cmd.try_send(command) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err("command queue full; retry after drain".into()),
            Err(TrySendError::Disconnected(_)) => Err("host link worker is gone".into()),
        }
    }

    /// Single-writer drain of at most `budget` events (call once per frame).
    pub fn drain_events(&self, budget: usize) -> Vec<HostEvent> {
        self.events.drain(budget)
    }

    /// An honest disconnected link (web entry before transport lands): the
    /// command channel is closed, so sends fail explicitly and no worker runs.
    pub fn disconnected() -> Self {
        let (cmd, cmd_rx) = sync_channel::<HostCommand>(1);
        drop(cmd_rx);
        Self {
            cmd,
            events: Arc::new(EventQueue::new(1, 1)),
            stop: Arc::new(AtomicBool::new(true)),
            worker: None,
        }
    }

    /// Cancel and join the worker. Host sessions are left running.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for HostLink {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn shell() -> &'static str {
    if cfg!(windows) {
        "cmd.exe"
    } else {
        "/bin/sh"
    }
}

/// The stdin bytes that make the pane print the marker line.
#[cfg(not(target_arch = "wasm32"))]
pub fn marker_command() -> &'static [u8] {
    if cfg!(windows) {
        // The echoed input line holds "400+488"; only the real PTY result
        // prints the standalone line "888" the probe asserts on.
        b"set /a 400+488\r\n"
    } else {
        b"printf '%d\\n' $((400+488))\n"
    }
}

/// The marker line produced by the marker command, with line boundaries so a
/// random temp-dir uuid can never satisfy the assertion.
#[cfg(not(target_arch = "wasm32"))]
pub fn marker_line() -> &'static [u8] {
    if cfg!(windows) {
        b"\r\n888\r\n"
    } else {
        b"\n888\n"
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(
    endpoint: KernelEndpoint,
    events: Arc<EventQueue>,
    cmd: Receiver<HostCommand>,
    stop: Arc<AtomicBool>,
) {
    let epoch = match client::request_json(&endpoint, "GET", "/v1/status", None) {
        Ok(status) => status
            .get("runtime_epoch")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string(),
        Err(error) => {
            events.push(HostEvent::Fault {
                context: "status".into(),
                error,
            });
            events.push(HostEvent::Detached {
                reason: "status probe failed".into(),
            });
            events.close();
            return;
        }
    };
    let epoch = RuntimeEpoch(epoch);
    events.push(HostEvent::Connected {
        runtime_epoch: epoch.clone(),
    });

    let mut watches: HashMap<Uuid, Watch> = HashMap::new();
    let mut poll_cursor: usize = 0;
    let mut running = true;
    while running && !stop.load(Ordering::Acquire) {
        // Ordered command dispatch: everything queued so far, in order.
        loop {
            match cmd.try_recv() {
                Ok(command) => {
                    running = exec_command(&endpoint, &epoch, &mut watches, command, &events);
                    if !running {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if !running {
            break;
        }
        if watches.is_empty() {
            // Idle wait: bounded so shutdown stays prompt.
            match cmd.recv_timeout(IDLE_RECV_TIMEOUT) {
                Ok(command) => {
                    running = exec_command(&endpoint, &epoch, &mut watches, command, &events);
                }
                Err(_) => {}
            }
            continue;
        }
        // Poll one watched pane per iteration, rotating through a stable
        // cursor so no pane starves when several stream at once.
        let pane = {
            let keys: Vec<Uuid> = watches.keys().copied().collect();
            if keys.is_empty() {
                None
            } else {
                let pick = keys[poll_cursor % keys.len()];
                poll_cursor = poll_cursor.wrapping_add(1);
                Some(pick)
            }
        };
        if let Some(pane) = pane {
            let Some(watch) = watches.get(&pane) else {
                continue;
            };
            match client::poll_domain_pty_output(
                &endpoint,
                pane,
                watch.lease,
                POLL_TIMEOUT_MS,
                POLL_MAX_FRAMES,
            ) {
                Ok(KernelPtyOutput::Data(bytes)) => {
                    if !bytes.is_empty() {
                        let key = watch.key;
                        for chunk in bytes.chunks(MAX_BATCH_BYTES) {
                            events.push(HostEvent::Output {
                                pane: key,
                                bytes: chunk.to_vec(),
                            });
                        }
                    }
                }
                Ok(KernelPtyOutput::Lagged) => {
                    let key = watch.key;
                    events.push(HostEvent::Lagged { pane: key });
                }
                Ok(KernelPtyOutput::Timeout) => {}
                Err(error) => {
                    let key = watch.key;
                    watches.remove(&pane);
                    events.push(HostEvent::PaneClosed { pane: key });
                    events.push(HostEvent::Fault {
                        context: format!("poll {key}"),
                        error,
                    });
                }
            }
        }
    }
    events.push(HostEvent::Detached {
        reason: if stop.load(Ordering::Acquire) {
            "client shutdown".into()
        } else {
            "detach requested".into()
        },
    });
    events.close();
}

#[cfg(not(target_arch = "wasm32"))]
fn exec_command(
    endpoint: &KernelEndpoint,
    epoch: &RuntimeEpoch,
    watches: &mut HashMap<Uuid, Watch>,
    command: HostCommand,
    events: &EventQueue,
) -> bool {
    match command {
        HostCommand::SpawnTerminal {
            id,
            workspace,
            pane,
            entry,
            cwd,
        } => {
            let args = serde_json::json!({
                "workspaceId": workspace.0,
                "paneId": pane.0,
                "runtimeEpoch": &epoch.0,
                "entry": entry,
                "shell": shell(),
                "cwd": cwd,
            });
            let request = serde_json::json!({
                "method": "create_independent_terminal",
                "args": args,
                "native": true,
                "roots": [],
                "connectionId": Uuid::new_v4(),
            });
            let outcome = client::request_json(
                endpoint,
                "POST",
                "/v1/domain/commands",
                Some(&request),
            )
            .map_err(|error| error.to_string())
            .and_then(|response| {
                if response.get("ok").and_then(|value| value.as_bool()) == Some(true) {
                    Ok(response)
                } else {
                    Err(response.to_string())
                }
            });
            match outcome {
                Ok(_) => match client::attach_domain_pty_output(endpoint, pane.0, None) {
                    Ok(lease) => {
                        let key = PaneKey::new(workspace, pane);
                        let (cols, rows) = client::list_domain_ptys(endpoint)
                            .ok()
                            .and_then(|list| list.into_iter().find(|info| info.pty_id == pane.0))
                            .map(|info| (info.cols, info.rows))
                            .unwrap_or((0, 0));
                        watches.insert(
                            pane.0,
                            Watch {
                                key,
                                lease,
                            },
                        );
                        events.push(HostEvent::PaneReady {
                            pane: key,
                            cols,
                            rows,
                        });
                        events.push(HostEvent::CommandFinished {
                            id,
                            ok: true,
                            error: None,
                        });
                    }
                    Err(error) => {
                        events.push(HostEvent::CommandFinished {
                            id,
                            ok: false,
                            error: Some(format!("attach output lease: {error}")),
                        });
                    }
                },
                Err(error) => {
                    events.push(HostEvent::CommandFinished {
                        id,
                        ok: false,
                        error: Some(error),
                    });
                }
            }
            true
        }
        HostCommand::WriteStdin { id, pane, bytes } => {
            let result = client::write_domain_pty_in_workspace(
                endpoint,
                pane.pane.0,
                pane.workspace.0,
                &bytes,
            );
            events.push(HostEvent::CommandFinished {
                id,
                ok: result.is_ok(),
                error: result.err(),
            });
            true
        }
        HostCommand::Resize { id, pane, cols, rows } => {
            let result = client::resize_domain_pty(endpoint, pane.pane.0, cols, rows);
            events.push(HostEvent::CommandFinished {
                id,
                ok: result.is_ok(),
                error: result.err(),
            });
            true
        }
        HostCommand::DestroyPane { id, pane } => {
            let result = client::destroy_domain_pty(endpoint, pane.pane.0);
            let ok = result.is_ok();
            watches.remove(&pane.pane.0);
            events.push(HostEvent::CommandFinished {
                id,
                ok,
                error: result.err(),
            });
            if ok {
                events.push(HostEvent::PaneClosed { pane });
            }
            true
        }
        HostCommand::Detach { id } => {
            // Drop leases only; the kernel keeps sessions and history.
            watches.clear();
            events.push(HostEvent::CommandFinished {
                id,
                ok: true,
                error: None,
            });
            false
        }
    }
}
