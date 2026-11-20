#![cfg(not(target_arch = "wasm32"))]
//! Deterministic kernel harness and Host connection self-check (CHG-142).
//!
//! The harness boots a REAL kernel (`ridge_kernel::server::run`) in-process on
//! its own runtime thread under an isolated data root, then a real client
//! (the shared [`crate::host_link::HostLink`]) attaches over the same
//! loopback/token contract every production shell uses. No mocks: the PTY,
//! the shell and the output lease are the production ones.

use crate::events::HostEvent;
use crate::host_link::{marker_command, marker_line, HostLink};
use crate::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_kernel::client;
use ridge_kernel::registry::KernelEndpoint;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use uuid::Uuid;

const BOOT_DEADLINE: Duration = Duration::from_secs(20);
const STEP_DEADLINE: Duration = Duration::from_secs(20);

/// A real kernel instance owned by the harness. Dropping it shuts the kernel
/// down and reclaims the registry; it never touches other Ridge data.
pub struct OwnedKernel {
    pub root: PathBuf,
    pub endpoint: KernelEndpoint,
    server: Option<JoinHandle<()>>,
}

/// Boot a kernel in-process under `root` and wait until it is healthy.
pub fn boot_inprocess(root: PathBuf) -> Result<OwnedKernel, String> {
    boot_inprocess_roots(root.clone(), root)
}

/// Boot with split roots (CHG-168): kernel state stays isolated in
/// `data_dir` while the terminal/filesystem sandbox covers `fs_root` — the
/// user's workspace, so spawned shells land somewhere useful instead of
/// being rejected as outside the sandbox.
pub fn boot_inprocess_roots(
    data_dir: PathBuf,
    fs_root: PathBuf,
) -> Result<OwnedKernel, String> {
    // Kernel-side tracing events surface in probe runs and self-checks; the
    // kernel itself does not install a subscriber.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .try_init();
    std::fs::create_dir_all(&data_dir).map_err(|error| format!("create data root: {error}"))?;
    std::fs::write(
        data_dir.join("auth.json"),
        serde_json::json!({"token":"valid","device_name":"fixture","username":"owner"})
            .to_string(),
    )
    .map_err(|error| format!("write auth fixture: {error}"))?;
    std::env::set_var("RIDGE_KERNEL_DATA_DIR", &data_dir);
    std::env::set_var("RIDGE_KERNEL_FS_ROOT", &fs_root);
    std::env::set_var("RIDGE_WORKSPACE_SAVE_DIR", &data_dir);
    std::env::set_var("RIDGE_AUTH_FILE", data_dir.join("auth.json"));

    let server = std::thread::Builder::new()
        .name("ridge-kernel-harness".into())
        .spawn(|| {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("kernel harness runtime");
            let _ = runtime.block_on(ridge_kernel::server::run("127.0.0.1", 0));
        })
        .map_err(|error| format!("spawn kernel harness: {error}"))?;

    let deadline = Instant::now() + BOOT_DEADLINE;
    loop {
        if let Ok(bytes) = std::fs::read(data_dir.join("kernel.json")) {
            if let Ok(endpoint) = serde_json::from_slice::<KernelEndpoint>(&bytes) {
                if endpoint.pid == std::process::id() && client::health_ok(&endpoint) {
                    return Ok(OwnedKernel {
                        root: data_dir,
                        endpoint,
                        server: Some(server),
                    });
                }
            }
        }
        if server.is_finished() {
            return Err("kernel harness exited during boot".into());
        }
        if Instant::now() >= deadline {
            return Err("kernel harness boot deadline".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

impl Drop for OwnedKernel {
    fn drop(&mut self) {
        // The harness kernel runs IN-PROCESS, so its endpoint pid is this very
        // process. `client::shutdown_endpoint` waits for that pid to die and
        // then terminates the process tree — i.e. us. Ask the server to stop
        // over HTTP instead and join the harness thread; the shutdown path
        // clears the registry itself.
        let _ = client::request_json(&self.endpoint, "POST", "/v1/shutdown", None);
        if let Some(server) = self.server.take() {
            // Bounded join: report, never hang the harness on a wedged kernel.
            let (done_tx, done_rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = server.join();
                let _ = done_tx.send(());
            });
            let _ = done_rx.recv_timeout(Duration::from_secs(5));
        }
    }
}

/// Everything the entry-level self-check proved, as plain data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfCheckReport {
    pub runtime_epoch: String,
    pub marker_seen: bool,
    pub output_bytes: usize,
    pub resize_observed: bool,
    pub pane_alive_after_detach: bool,
    pub pane_gone_after_destroy: bool,
    /// Ordered phase log; must be exactly
    /// `["connected","pane_ready","marker","resized","detached"]`.
    pub event_order: Vec<String>,
}

fn wait_for(
    link: &HostLink,
    deadline: Instant,
    mut want: impl FnMut(&HostEvent) -> bool,
    phase: &str,
    order: &mut Vec<String>,
    output_bytes: &mut usize,
) -> Result<(), String> {
    loop {
        for event in link.drain_events(128) {
            if let HostEvent::Output { bytes, .. } = &event {
                *output_bytes += bytes.len();
            }
            if want(&event) {
                order.push(phase.to_string());
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("timeout waiting for phase {phase}"));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// The Host connection scenario shared by the integration test and the
/// `ridge-gui --self-check` entry: cold kernel boot -> typed connect ->
/// terminal spawn -> real PTY marker -> ordered resize -> detach keeps the
/// session -> explicit destroy reclaims it.
pub fn self_check() -> Result<SelfCheckReport, String> {
    let root = std::env::temp_dir().join(format!("ridge-client-selfcheck-{}", Uuid::new_v4()));
    let kernel = boot_inprocess(root)?;
    let link = HostLink::connect(kernel.endpoint.clone())?;
    let mut order = Vec::new();
    let mut output_bytes = 0usize;

    wait_for(
        &link,
        Instant::now() + STEP_DEADLINE,
        |event| matches!(event, HostEvent::Connected { .. }),
        "connected",
        &mut order,
        &mut output_bytes,
    )?;
    let runtime_epoch = {
        let status = client::request_json(&kernel.endpoint, "GET", "/v1/status", None)
            .map_err(|error| error.to_string())?;
        status
            .get("runtime_epoch")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string()
    };

    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);
    link.send(crate::events::HostCommand::SpawnTerminal {
        id: CommandId(1),
        workspace,
        pane,
        entry: "dashboard".into(),
        cwd: kernel.root.display().to_string(),
    })
    .map_err(|error| error.to_string())?;
    wait_for(
        &link,
        Instant::now() + STEP_DEADLINE,
        |event| {
            matches!(
                event,
                HostEvent::CommandFinished {
                    id: CommandId(1),
                    ok: true,
                    ..
                }
            ) || matches!(event, HostEvent::PaneReady { .. })
        },
        "pane_ready",
        &mut order,
        &mut output_bytes,
    )?;

    link.send(crate::events::HostCommand::WriteStdin {
        id: CommandId(2),
        pane: key,
        bytes: marker_command().to_vec(),
    })
    .map_err(|error| error.to_string())?;
    let mut marker_seen = false;
    {
        let deadline = Instant::now() + STEP_DEADLINE;
        let mut acc: Vec<u8> = Vec::new();
        loop {
            for event in link.drain_events(128) {
                if let HostEvent::Output { bytes, .. } = &event {
                    output_bytes += bytes.len();
                    acc.extend_from_slice(bytes);
                    if !marker_seen && acc.windows(marker_line().len()).any(|w| w == marker_line()) {
                        marker_seen = true;
                        order.push("marker".to_string());
                    }
                }
                if matches!(
                    event,
                    HostEvent::CommandFinished {
                        id: CommandId(2),
                        ok: false,
                        ..
                    }
                ) {
                    return Err("marker stdin command failed".into());
                }
            }
            if marker_seen {
                break;
            }
            if Instant::now() >= deadline {
                return Err("marker line never arrived over the real PTY".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    link.send(crate::events::HostCommand::Resize {
        id: CommandId(3),
        pane: key,
        cols: 100,
        rows: 40,
    })
    .map_err(|error| error.to_string())?;
    let resize_observed;
    {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let _ = link.drain_events(256);
            if let Ok(list) = client::list_domain_ptys(&kernel.endpoint) {
                if list
                    .iter()
                    .any(|info| info.pty_id == pane.0 && info.cols == 100 && info.rows == 40)
                {
                    resize_observed = true;
                    order.push("resized".to_string());
                    break;
                }
            }
            if Instant::now() >= deadline {
                return Err("resize never observed on the kernel".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    link.send(crate::events::HostCommand::Detach {
        id: CommandId(4),
    })
    .map_err(|error| error.to_string())?;
    wait_for(
        &link,
        Instant::now() + Duration::from_secs(5),
        |event| matches!(event, HostEvent::Detached { .. }),
        "detached",
        &mut order,
        &mut output_bytes,
    )?;
    drop(link);

    let alive = client::list_domain_ptys(&kernel.endpoint)
        .map_err(|error| error.to_string())?
        .iter()
        .any(|info| info.pty_id == pane.0);
    client::destroy_domain_pty(&kernel.endpoint, pane.0).map_err(|error| error.to_string())?;
    let gone = client::list_domain_ptys(&kernel.endpoint)
        .map_err(|error| error.to_string())?
        .iter()
        .all(|info| info.pty_id != pane.0);

    Ok(SelfCheckReport {
        runtime_epoch,
        marker_seen,
        output_bytes,
        resize_observed,
        pane_alive_after_detach: alive,
        pane_gone_after_destroy: gone,
        event_order: order,
    })
}
