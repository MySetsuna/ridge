//! Desktop parity evidence (CHG-168): the live desktop run exposed two
//! wiring gaps the unit suites could not see — the in-process kernel died
//! with the window-builder closure (every pane went dead), and panes never
//! followed their allocation. These tests pin the two contracts: the kernel
//! guard outlives the builder scope and shuts down cleanly on app drop, and
//! the resize plan maps allocations to cells and reaches the kernel.
//! Deterministic: `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_gui::app::desired_grid;

#[test]
fn spawn_lands_in_the_user_workspace() {
    // The desktop entry pairs an isolated kernel data dir with an FS root of
    // the user's working directory (CHG-168): the spawn cwd lives INSIDE
    // that root and the pane becomes ready — the exact pairing run_gui and
    // request_spawn use.
    let data_dir = std::env::temp_dir().join(format!("ridge-parity-{}", uuid::Uuid::new_v4()));
    let fs_root = std::env::current_dir().expect("cwd");
    let kernel =
        ridge_client::probe::boot_inprocess_roots(data_dir, fs_root.clone()).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();
    let mut link = HostLink::connect(endpoint.clone()).expect("link");
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    link.send(HostCommand::SpawnTerminal {
        id: CommandId(1),
        workspace,
        pane,
        entry: "dashboard".into(),
        cwd: fs_root.display().to_string(),
    })
    .expect("queue spawn");
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen: Vec<HostEvent> = Vec::new();
    loop {
        seen.extend(link.drain_events(256));
        if seen
            .iter()
            .any(|event| matches!(event, HostEvent::PaneReady { .. }))
        {
            let _ = ridge_client::kernel_client::destroy_domain_pty(&endpoint, pane.0);
            return;
        }
        if let Some(HostEvent::CommandFinished { ok: false, error, .. }) =
            seen.iter().find(|event| matches!(event, HostEvent::CommandFinished { ok: false, .. }))
        {
            panic!("spawn rejected in the user workspace: {error:?}; {seen:?}");
        }
        assert!(Instant::now() < deadline, "spawn deadline; events={seen:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn desired_grid_maps_allocations_to_cells() {
    // (640x480) / (8x16 cells) = 80x30 exactly.
    assert_eq!(desired_grid(640.0, 480.0, 8.0, 16.0), (80, 30));
    // Fractional space truncates, tiny panes clamp to a usable minimum.
    assert_eq!(desired_grid(639.0, 479.0, 8.0, 16.0), (79, 29));
    assert_eq!(desired_grid(4.0, 4.0, 8.0, 16.0), (2, 2));
}

#[test]
fn kernel_guard_outlives_the_builder_scope() {
    let root = std::env::temp_dir().join(format!("ridge-parity-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();
    let link = HostLink::connect(endpoint.clone()).expect("link");

    // Simulate the window-builder closure: its captures drop at the end of
    // the block; only what the app keeps survives.
    let mut app = {
        let mut app = ridge_gui::RidgeApp::new(link, endpoint.clone());
        app.keep_alive(Box::new(kernel));
        app
    };
    let status = ridge_kernel::client::request_json(&endpoint, "GET", "/v1/status", None);
    assert!(
        status.is_ok(),
        "kernel must outlive the builder scope: {status:?}"
    );

    // Clean exit: dropping the app drops the guard and shuts the kernel down.
    drop(app);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if ridge_kernel::client::request_json(&endpoint, "GET", "/v1/status", None).is_err() {
            break;
        }
        assert!(Instant::now() < deadline, "kernel still up after guard drop");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn resize_dispatch_reaches_the_kernel() {
    let root = std::env::temp_dir().join(format!("ridge-parity-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();
    let mut link = HostLink::connect(endpoint.clone()).expect("link");
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);
    link.send(HostCommand::SpawnTerminal {
        id: CommandId(1),
        workspace,
        pane,
        entry: "dashboard".into(),
        cwd: root.display().to_string(),
    })
    .expect("queue spawn");
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut ready = false;
    let mut seen: Vec<HostEvent> = Vec::new();
    while !(ready) {
        seen.extend(link.drain_events(256));
        for event in seen.iter() {
            if let HostEvent::PaneReady { .. } = event {
                ready = true;
            }
        }
        assert!(Instant::now() < deadline, "spawn deadline; events={seen:?}");
        std::thread::sleep(Duration::from_millis(20));
    }

    // The exact command the app's resize plan dispatches.
    link.send(HostCommand::Resize {
        id: CommandId(2),
        pane: key,
        cols: 123,
        rows: 45,
    })
    .expect("queue resize");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        for event in link.drain_events(256) {
            if let HostEvent::CommandFinished { id, ok, error } = event {
                if id == CommandId(2) {
                    assert!(ok, "resize must reach the kernel: {error:?}");
                    let _ = ridge_client::kernel_client::destroy_domain_pty(&endpoint, pane.0);
                    return;
                }
            }
        }
        assert!(Instant::now() < deadline, "resize deadline");
        std::thread::sleep(Duration::from_millis(20));
    }
}
