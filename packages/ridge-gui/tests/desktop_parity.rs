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
        let mut app = ridge_gui::RidgeApp::new(
            link,
            endpoint.clone(),
            std::env::temp_dir().display().to_string(),
        );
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
fn rapid_resize_keeps_the_stream_alive() {
    use ridge_client::events::HostCommand as Cmd;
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

    let mut marker = 0u32;
    let mut output: Vec<u8> = Vec::new();
    let mut ready = false;
    let mut sent = false;
    let mut finished = 0u64;
    // Phase 1: connect, spawn and prove the stream with marker 2021.
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        for event in link.drain_events(256) {
            match event {
                HostEvent::PaneReady { .. } => ready = true,
                HostEvent::Output { bytes, .. } => output.extend_from_slice(&bytes),
                HostEvent::CommandFinished { ok: true, id, .. } => {
                    finished = finished.max(id.0);
                }
                HostEvent::Fault { context, error } => {
                    panic!("fault during phase 1: {context}: {error}")
                }
                _ => {}
            }
        }
        if ready && !sent {
            sent = true;
            link.send(HostCommand::WriteStdin {
                id: CommandId(2),
                pane: key,
                bytes: b"set /a 2000+21\r\necho $((2000+21))\r\n".to_vec(),
            })
            .expect("marker 1");
        }
        if sent && ridge_gui::test_support::has_marker(&output, "2021") {
            marker = 1;
            break;
        }
        assert!(Instant::now() < deadline, "phase 1 deadline; out={output:?}");
        std::thread::sleep(Duration::from_millis(20));
    }

    // Phase 2: rapid-fire resizes exactly like a splitter drag (no waits),
    // sweeping through TINY sizes — a real drag bottoms out near the clamp.
    for index in 0..60u64 {
        let (cols, rows) =
            [(80, 24), (2, 2), (120, 40), (3, 2), (60, 20), (2, 2)][index as usize % 6];
        link.send(Cmd::Resize {
            id: CommandId(100 + index),
            pane: key,
            cols,
            rows,
        })
        .expect("resize queued");
    }

    // Phase 3: restore a normal grid and prove the stream delivers a whole
    // marker line again (the tauri-era drag-back contract).
    link.send(Cmd::Resize {
        id: CommandId(499),
        pane: key,
        cols: 80,
        rows: 24,
    })
    .expect("restore resize");
    link.send(HostCommand::WriteStdin {
        id: CommandId(500),
        pane: key,
        bytes: b"set /a 3000+23\r\necho $((3000+23))\r\n".to_vec(),
    })
    .expect("marker 2");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        for event in link.drain_events(256) {
            match event {
                HostEvent::Output { bytes, .. } => output.extend_from_slice(&bytes),
                HostEvent::PaneClosed { .. } => {
                    panic!("resize storm killed the pane (shell died?)")
                }
                HostEvent::Fault { context, error } => {
                    panic!("fault during resize storm: {context}: {error}")
                }
                _ => {}
            }
        }
        if ridge_gui::test_support::has_marker(&output, "3023") {
            marker = 2;
            break;
        }
        assert!(
            Instant::now() < deadline,
            "phase 3 deadline (resize killed the stream?); out={output:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(marker, 2, "stream alive through the resize storm");
    let _ = ridge_client::kernel_client::destroy_domain_pty(&endpoint, pane.0);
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
