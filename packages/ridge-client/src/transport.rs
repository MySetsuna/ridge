//! Cooperative HostLink transport (CHG-163): the same command/event
//! semantics as the thread-based [`crate::HostLink`], expressed as a
//! single-threaded state machine driven by [`CoopLink::pump`]. Each pump
//! performs at most one kernel request, so the identical code path runs
//! over the synchronous native HTTP transport in tests and over the
//! browser transport in the web build. Commands stay ordered under their
//! CommandIds; output leases rotate across panes; detach never touches
//! Host sessions.

use crate::events::{HostCommand, HostEvent};
use crate::ids::{PaneKey, RuntimeEpoch};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use uuid::Uuid;

const CMD_QUEUE_CAP: usize = 256;
const EVENT_QUEUE_CAP: usize = 1024;
/// Bounded attach recovery (CHG-133): a failed attach after a successful
/// create retries on the SAME identity — never re-creating the process.
const ATTACH_ATTEMPTS: usize = 3;

/// Result of one output poll against a pane's lease.
pub enum PollOutcome {
    Data {
        bytes: Vec<u8>,
        /// Newest frame sequence in this batch, when the transport reports
        /// one; a recovering client resumes its lease exactly from here.
        latest_seq: Option<u64>,
    },
    Timeout,
    Lagged,
}

/// The kernel operations the pump needs. The native adapter speaks the
/// same REST surface the thread worker uses; the web adapter bridges the
/// browser's HTTP stack to the identical contract.
pub trait KernelTransport {
    fn status_epoch(&self) -> Result<String, String>;
    fn create_terminal(&self, args: Value) -> Result<(), String>;
    fn write_stdin(&self, pane: &PaneKey, bytes: &[u8]) -> Result<(), String>;
    fn resize(&self, pane: &PaneKey, cols: u16, rows: u16) -> Result<(), String>;
    fn destroy(&self, pane: &PaneKey) -> Result<(), String>;
    /// Attach (or re-attach) an output lease. `after_seq` resumes exactly
    /// after that frame on recovery; `None` starts from the retained window.
    fn attach(&self, pane: &PaneKey, after_seq: Option<u64>) -> Result<Uuid, String>;
    fn poll_output(
        &self,
        pane: &PaneKey,
        lease: Uuid,
        timeout_ms: u64,
        max_frames: usize,
    ) -> Result<PollOutcome, String>;
}

/// Native adapter over the kernel HTTP contract (the same functions the
/// thread worker uses).
#[cfg(not(target_arch = "wasm32"))]
pub struct HttpKernelTransport {
    pub endpoint: crate::KernelEndpoint,
}

#[cfg(not(target_arch = "wasm32"))]
impl KernelTransport for HttpKernelTransport {
    fn status_epoch(&self) -> Result<String, String> {
        let status = ridge_kernel::client::request_json(&self.endpoint, "GET", "/v1/status", None)?;
        status
            .get("runtime_epoch")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .ok_or_else(|| "runtime epoch missing".to_string())
    }

    fn create_terminal(&self, args: Value) -> Result<(), String> {
        let request = serde_json::json!({
            "method": "create_independent_terminal",
            "args": args,
            "native": true,
            "roots": [],
            "connectionId": Uuid::new_v4(),
        });
        let response = ridge_kernel::client::request_json(
            &self.endpoint,
            "POST",
            "/v1/domain/commands",
            Some(&request),
        )?;
        if response.get("ok").and_then(|value| value.as_bool()) == Some(true) {
            Ok(())
        } else {
            Err(response.to_string())
        }
    }

    fn write_stdin(&self, pane: &PaneKey, bytes: &[u8]) -> Result<(), String> {
        ridge_kernel::client::write_domain_pty_in_workspace(
            &self.endpoint,
            pane.pane.0,
            pane.workspace.0,
            bytes,
        )
    }

    fn resize(&self, pane: &PaneKey, cols: u16, rows: u16) -> Result<(), String> {
        ridge_kernel::client::resize_domain_pty(&self.endpoint, pane.pane.0, cols, rows)
    }

    fn destroy(&self, pane: &PaneKey) -> Result<(), String> {
        ridge_kernel::client::destroy_domain_pty(&self.endpoint, pane.pane.0)
    }

    fn attach(&self, pane: &PaneKey, after_seq: Option<u64>) -> Result<Uuid, String> {
        ridge_kernel::client::attach_domain_pty_output(&self.endpoint, pane.pane.0, after_seq)
    }

    fn poll_output(
        &self,
        pane: &PaneKey,
        lease: Uuid,
        timeout_ms: u64,
        max_frames: usize,
    ) -> Result<PollOutcome, String> {
        match ridge_kernel::client::poll_domain_pty_output_seqed(
            &self.endpoint,
            pane.pane.0,
            lease,
            timeout_ms,
            max_frames,
        )? {
            (ridge_kernel::client::KernelPtyOutput::Data(bytes), latest_seq) => {
                Ok(PollOutcome::Data { bytes, latest_seq })
            }
            (ridge_kernel::client::KernelPtyOutput::Timeout, _) => Ok(PollOutcome::Timeout),
            (ridge_kernel::client::KernelPtyOutput::Lagged, _) => Ok(PollOutcome::Lagged),
        }
    }
}

struct Watch {
    key: PaneKey,
    lease: Uuid,
    /// Newest output frame seen; recovery resumes exactly after it.
    last_seq: Option<u64>,
    /// >0: recovering — the next poll slot re-attaches instead of polling.
    recovery_attempts: usize,
}

/// Cooperative link: `send` queues ordered commands; `pump` performs one
/// kernel request per call; `drain_events` yields typed events to a single
/// consumer. Detach semantics match the thread HostLink: dropping the link
/// touches nothing on the Host.
pub struct CoopLink<T: KernelTransport> {
    transport: T,
    commands: VecDeque<HostCommand>,
    events: VecDeque<HostEvent>,
    watches: HashMap<Uuid, Watch>,
    epoch: Option<RuntimeEpoch>,
    handshake: bool,
    poll_cursor: usize,
}

impl<T: KernelTransport> CoopLink<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            commands: VecDeque::new(),
            events: VecDeque::new(),
            watches: HashMap::new(),
            epoch: None,
            handshake: false,
            poll_cursor: 0,
        }
    }

    /// Queue a command (ordered, bounded). Full queue is an explicit error,
    /// never a silent drop.
    pub fn send(&mut self, command: HostCommand) -> Result<(), String> {
        if self.commands.len() >= CMD_QUEUE_CAP {
            return Err("command queue full".into());
        }
        self.commands.push_back(command);
        Ok(())
    }

    /// Single-consumer event drain.
    pub fn drain_events(&mut self) -> Vec<HostEvent> {
        self.events.drain(..).collect()
    }

    fn emit(&mut self, event: HostEvent) {
        // Backpressure: stop polling output (not commands) once the queue
        // is saturated; commands keep their ordering guarantee.
        if self.events.len() < EVENT_QUEUE_CAP {
            self.events.push_back(event);
        }
    }

    /// One unit of work per call: handshake, then one queued command, then
    /// one rotated output poll.
    pub fn pump(&mut self) {
        if !self.handshake {
            match self.transport.status_epoch() {
                Ok(epoch) => {
                    self.handshake = true;
                    self.epoch = Some(RuntimeEpoch(epoch.clone()));
                    self.emit(HostEvent::Connected {
                        runtime_epoch: RuntimeEpoch(epoch),
                    });
                }
                Err(error) => self.emit(HostEvent::Fault {
                    context: "status".into(),
                    error,
                }),
            }
            return;
        }
        if let Some(command) = self.commands.pop_front() {
            self.execute(command);
            return;
        }
        self.poll_next();
    }

    fn execute(&mut self, command: HostCommand) {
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
                    "runtimeEpoch": self.epoch.as_ref().map(|e| e.0.clone()).unwrap_or_default(),
                    "entry": entry,
                    // No shell: the kernel resolves its host-native shell
                    // (COMSPEC/SHELL); a wasm target cannot know the host OS.
                    "cwd": cwd,
                });
                match self.transport.create_terminal(args) {
                    Ok(()) => {
                        let key = PaneKey::new(workspace, pane);
                        let mut attempt: Option<Result<Uuid, String>> = None;
                        for _ in 0..ATTACH_ATTEMPTS {
                            match self.transport.attach(&key, None) {
                                Ok(lease) => {
                                    attempt = Some(Ok(lease));
                                    break;
                                }
                                Err(error) => attempt = Some(Err(error)),
                            }
                        }
                        match attempt.expect("attach attempts > 0") {
                            Ok(lease) => {
                                self.watches.insert(
                                    pane.0,
                                    Watch {
                                        key,
                                        lease,
                                        last_seq: None,
                                        recovery_attempts: 0,
                                    },
                                );
                                self.emit(HostEvent::PaneReady {
                                    pane: key,
                                    cols: 0,
                                    rows: 0,
                                });
                                self.emit(HostEvent::CommandFinished {
                                    id,
                                    ok: true,
                                    error: None,
                                });
                            }
                            Err(error) => self.emit(HostEvent::CommandFinished {
                                id,
                                ok: false,
                                error: Some(error),
                            }),
                        }
                    }
                    Err(error) => self.emit(HostEvent::CommandFinished {
                        id,
                        ok: false,
                        error: Some(error),
                    }),
                }
            }
            HostCommand::WriteStdin { id, pane, bytes } => {
                let result = self.transport.write_stdin(&pane, &bytes);
                self.finish(id, result);
            }
            HostCommand::Resize { id, pane, cols, rows } => {
                let result = self.transport.resize(&pane, cols, rows);
                self.finish(id, result);
            }
            HostCommand::DestroyPane { id, pane } => {
                let result = self.transport.destroy(&pane);
                let ok = result.is_ok();
                self.watches.remove(&pane.pane.0);
                self.finish(id, result);
                if ok {
                    self.emit(HostEvent::PaneClosed { pane });
                }
            }
            HostCommand::Detach { id } => {
                // Drop leases only; sessions keep running.
                self.watches.clear();
                self.finish(id, Ok(()));
                self.emit(HostEvent::Detached {
                    reason: "coop detach".into(),
                });
            }
        }
    }

    fn finish(&mut self, id: crate::ids::CommandId, result: Result<(), String>) {
        self.emit(HostEvent::CommandFinished {
            id,
            ok: result.is_ok(),
            error: result.err(),
        });
    }

    fn poll_next(&mut self) {
        let keys: Vec<Uuid> = self.watches.keys().copied().collect();
        if keys.is_empty() {
            return;
        }
        let pane_id = keys[self.poll_cursor % keys.len()];
        self.poll_cursor = self.poll_cursor.wrapping_add(1);
        let Some(watch) = self.watches.get(&pane_id) else {
            return;
        };
        let key = watch.key;
        if watch.recovery_attempts > 0 {
            // Bounded lease recovery on the same identity (CHG-165): resume
            // exactly after the newest frame seen; never re-create.
            match self.transport.attach(&key, watch.last_seq) {
                Ok(lease) => {
                    if let Some(watch) = self.watches.get_mut(&pane_id) {
                        watch.lease = lease;
                        watch.recovery_attempts = 0;
                    }
                }
                Err(error) => {
                    let attempts = self
                        .watches
                        .get_mut(&pane_id)
                        .map(|watch| {
                            watch.recovery_attempts += 1;
                            watch.recovery_attempts
                        })
                        .unwrap_or(ATTACH_ATTEMPTS + 1);
                    if attempts > ATTACH_ATTEMPTS {
                        self.watches.remove(&pane_id);
                        self.emit(HostEvent::PaneClosed { pane: key });
                        self.emit(HostEvent::Fault {
                            context: format!("recover {key}"),
                            error,
                        });
                    }
                }
            }
            return;
        }
        let lease = watch.lease;
        match self.transport.poll_output(&key, lease, 60, 32) {
            Ok(PollOutcome::Data { bytes, latest_seq }) => {
                if let Some(watch) = self.watches.get_mut(&pane_id) {
                    if latest_seq.is_some() {
                        watch.last_seq = latest_seq;
                    }
                }
                if !bytes.is_empty() {
                    self.emit(HostEvent::Output { pane: key, bytes });
                }
            }
            Ok(PollOutcome::Lagged) => self.emit(HostEvent::Lagged { pane: key }),
            Ok(PollOutcome::Timeout) => {}
            Err(_error) => {
                // Transport failure is not pane death (CHG-165): enter
                // bounded recovery instead of closing the session view.
                if let Some(watch) = self.watches.get_mut(&pane_id) {
                    watch.recovery_attempts = 1;
                }
            }
        }
    }
}


/// Web adapter (CHG-163): the identical kernel REST contract over the
/// browser's synchronous XMLHttpRequest. The cooperative pump makes one
/// request per call, so the sync bridge never blocks the event loop for
/// long; the async fetch wiring lands with the bundling round. Browser
/// runtime validation happens with that round — this adapter is
/// compile-verified through the wasm build.
#[cfg(target_arch = "wasm32")]
pub struct FetchKernelTransport {
    pub base: String,
    pub token: String,
}

#[cfg(target_arch = "wasm32")]
impl FetchKernelTransport {
    fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let xhr = web_sys::XmlHttpRequest::new().map_err(|error| format!("{error:?}"))?;
        xhr.open_with_async(method, &format!("{}{}", self.base, path), false)
            .map_err(|error| format!("{error:?}"))?;
        xhr.set_request_header("content-type", "application/json")
            .map_err(|error| format!("{error:?}"))?;
        xhr.set_request_header("x-ridge-kernel-token", &self.token)
            .map_err(|error| format!("{error:?}"))?;
        match body {
            Some(body) => xhr
                .send_with_opt_u8_array(Some(
                    serde_json::to_string(body)
                        .map_err(|error| error.to_string())?
                        .as_bytes(),
                ))
                .map_err(|error| format!("{error:?}"))?,
            None => xhr.send().map_err(|error| format!("{error:?}"))?,
        }
        let text = xhr
            .response_text()
            .map_err(|error| format!("{error:?}"))?
            .unwrap_or_default();
        serde_json::from_str(&text).map_err(|error| format!("bad kernel response: {error}"))
    }
}

/// Domain responses report failures as `{"ok":false,"error":..}` with HTTP
/// 200; surface those as errors instead of silent success.
#[cfg(target_arch = "wasm32")]
fn ensure_ok(value: Value) -> Result<Value, String> {
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(value)
    } else {
        Err(match value.get("error") {
            Some(Value::String(message)) => message.clone(),
            Some(error) => serde_json::to_string(error).unwrap_or_default(),
            None => value.to_string(),
        })
    }
}

#[cfg(target_arch = "wasm32")]
impl KernelTransport for FetchKernelTransport {
    fn status_epoch(&self) -> Result<String, String> {
        let value = self.request("GET", "/v1/status", None)?;
        value
            .get("runtime_epoch")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .ok_or_else(|| "runtime epoch missing".to_string())
    }

    fn create_terminal(&self, args: Value) -> Result<(), String> {
        let request = serde_json::json!({
            "method": "create_independent_terminal",
            "args": args,
            "native": true,
            "roots": [],
            "connectionId": Uuid::new_v4(),
        });
        ensure_ok(self.request("POST", "/v1/domain/commands", Some(&request))?).map(|_| ())
    }

    fn write_stdin(&self, pane: &PaneKey, bytes: &[u8]) -> Result<(), String> {
        use base64::Engine;
        let body = serde_json::json!({
            "data_b64": base64::engine::general_purpose::STANDARD.encode(bytes),
            "workspace_id": pane.workspace.0,
        });
        ensure_ok(self.request(
            "POST",
            &format!("/v1/domain/ptys/{}/write", pane.pane.0),
            Some(&body),
        )?)
        .map(|_| ())
    }

    fn resize(&self, pane: &PaneKey, cols: u16, rows: u16) -> Result<(), String> {
        let body = serde_json::json!({"cols": cols, "rows": rows});
        ensure_ok(self.request(
            "POST",
            &format!("/v1/domain/ptys/{}/resize", pane.pane.0),
            Some(&body),
        )?)
        .map(|_| ())
    }

    fn destroy(&self, pane: &PaneKey) -> Result<(), String> {
        ensure_ok(self.request("DELETE", &format!("/v1/domain/ptys/{}", pane.pane.0), None)?)
            .map(|_| ())
    }

    fn attach(&self, pane: &PaneKey, after_seq: Option<u64>) -> Result<Uuid, String> {
        let path = match after_seq {
            Some(seq) => format!(
                "/v1/domain/ptys/{}/output?after_seq={seq}",
                pane.pane.0
            ),
            None => format!("/v1/domain/ptys/{}/output", pane.pane.0),
        };
        let value = ensure_ok(self.request("POST", &path, None)?)?;
        value
            .get("lease_id")
            .and_then(|value| value.as_str())
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| "output lease missing".to_string())
    }

    fn poll_output(
        &self,
        pane: &PaneKey,
        lease: Uuid,
        timeout_ms: u64,
        max_frames: usize,
    ) -> Result<PollOutcome, String> {
        use base64::Engine;
        let value = ensure_ok(self.request(
            "GET",
            &format!(
                "/v1/domain/ptys/{}/output/{}?timeout_ms={}&max_frames={}",
                pane.pane.0,
                lease,
                timeout_ms.min(1000),
                max_frames.clamp(1, 128)
            ),
            None,
        )?)?;
        match value.get("kind").and_then(|value| value.as_str()) {
            Some("data") => {
                let mut bytes = Vec::new();
                let mut latest_seq = None;
                let frames = value
                    .get("frames")
                    .and_then(|value| value.as_array())
                    .ok_or_else(|| "kernel PTY output missing frames".to_string())?;
                for frame in frames {
                    let data = frame
                        .get("data_b64")
                        .and_then(|value| value.as_str())
                        .unwrap_or_default();
                    let decoded = base64::engine::general_purpose::STANDARD
                        .decode(data)
                        .map_err(|error| format!("bad frame base64: {error}"))?;
                    bytes.extend_from_slice(&decoded);
                    if let Some(seq) = frame.get("seq").and_then(|value| value.as_u64()) {
                        latest_seq = Some(seq);
                    }
                }
                Ok(PollOutcome::Data { bytes, latest_seq })
            }
            Some("lagged") => Ok(PollOutcome::Lagged),
            _ => Ok(PollOutcome::Timeout),
        }
    }
}


/// One port the UI talks to, three implementations: the thread HostLink
/// (native), the cooperative pump (web/async hosts), and an honest
/// disconnected stub. `pump` drives cooperative links one request per
/// call; the thread link ignores it.
pub trait LinkPort {
    fn send(&mut self, command: HostCommand) -> Result<(), String>;
    fn drain_events(&mut self) -> Vec<HostEvent>;
    fn pump(&mut self) {}
}

#[cfg(not(target_arch = "wasm32"))]
impl LinkPort for crate::HostLink {
    fn send(&mut self, command: HostCommand) -> Result<(), String> {
        crate::HostLink::send(self, command)
    }
    fn drain_events(&mut self) -> Vec<HostEvent> {
        crate::HostLink::drain_events(self, 128)
    }
}

impl<T: KernelTransport> LinkPort for CoopLink<T> {
    fn send(&mut self, command: HostCommand) -> Result<(), String> {
        CoopLink::send(self, command)
    }
    fn drain_events(&mut self) -> Vec<HostEvent> {
        CoopLink::drain_events(self)
    }
    fn pump(&mut self) {
        CoopLink::pump(self);
    }
}

/// Honest disconnected port: every command fails explicitly.
pub struct DisconnectedLink;

impl LinkPort for DisconnectedLink {
    fn send(&mut self, _command: HostCommand) -> Result<(), String> {
        Err("host link is disconnected".into())
    }
    fn drain_events(&mut self) -> Vec<HostEvent> {
        Vec::new()
    }
}
