//! Acceptance matrix slice 2 (CHG-162, acceptance `acceptance-matrix2`).
//!
//! Goal §六 second group, deterministic and flake-proof:
//! * IME: multi-paragraph preedit commits exactly once with exactly one
//!   byte batch; a pane switch drops the IME anchor so nothing leaks into
//!   the next pane; ownership stays with one translator at a time.
//! * GPU recovery semantics: rebuilding the whole render host (device
//!   teardown) leaves the kernel PTY alive and streaming, with zero
//!   re-executed commands (no extra CommandFinished beyond the new stdin).
//! * Mobile input: the scroll/selection/mouse mode state machine keeps
//!   scroll and selection mutually exclusive as specified.
//!
//! Run with `-- --test-threads=1`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_gui::input::{InputOutcome, InputTranslator, TouchMode, TouchModes};
use ridge_gui::term_view::{ensure_fonts, TermHost, TermView};
use ridge_term::term::modes::Modes;

fn ime_event(text: &str, commit: bool) -> eframe::egui::Event {
    if commit {
        eframe::egui::Event::Ime(eframe::egui::ImeEvent::Commit(text.to_string()))
    } else {
        eframe::egui::Event::Ime(eframe::egui::ImeEvent::Preedit {
            text: text.to_string(),
            active_range_chars: None,
        })
    }
}

#[test]
fn ime_commits_once_and_never_leaks_across_panes() {
    let modes = Modes::default();
    let mut pane_a = InputTranslator::new();
    let mut pane_b = InputTranslator::new();

    // Multi-paragraph preedit on pane A; the commit emits exactly one batch.
    assert_eq!(
        pane_a.on_event(&ime_event("你", false), &modes),
        InputOutcome::Preedit
    );
    assert_eq!(
        pane_a.on_event(&ime_event("你好", false), &modes),
        InputOutcome::Preedit
    );
    assert_eq!(
        pane_a.on_event(&ime_event("你好，世界", false), &modes),
        InputOutcome::Preedit
    );
    assert_eq!(pane_a.preedit(), "你好，世界");
    assert_eq!(
        pane_a.on_event(&ime_event("你好，世界", true), &modes),
        InputOutcome::Bytes("你好，世界".as_bytes().to_vec())
    );
    assert_eq!(pane_a.preedit(), "", "commit clears the anchor");
    // A second commit without preedit never duplicates the batch.
    assert_eq!(
        pane_a.on_event(&ime_event("", true), &modes),
        InputOutcome::Ignored
    );

    // Pane switch drops the anchor: a fresh preedit on A then a switch...
    assert_eq!(
        pane_a.on_event(&ime_event("残留", false), &modes),
        InputOutcome::Preedit
    );
    pane_a.reset();
    assert_eq!(pane_a.preedit(), "", "switch drops pane A's IME anchor");
    // ...and the next commit lands in pane B's translator exactly once,
    // carrying none of A's leftover preedit.
    assert_eq!(
        pane_b.on_event(&ime_event("新", false), &modes),
        InputOutcome::Preedit
    );
    assert_eq!(
        pane_b.on_event(&ime_event("新", true), &modes),
        InputOutcome::Bytes("新".as_bytes().to_vec())
    );
    assert_eq!(pane_a.preedit(), "", "pane A stays clean after pane B commits");
}

#[test]
fn mobile_modes_keep_scroll_and_selection_exclusive() {
    let mut modes = TouchModes::new();
    assert_eq!(modes.mode(), TouchMode::Scroll);
    assert!(modes.scroll_enabled(), "scroll is the default mode");

    // Explicit selection disables scrolling until the mode changes.
    modes.begin_selection();
    assert_eq!(modes.mode(), TouchMode::Select);
    assert!(!modes.scroll_enabled(), "selection must disable scroll gestures");

    // Mouse mode clears selection semantics and disables scroll gestures.
    modes.begin_mouse();
    assert_eq!(modes.mode(), TouchMode::Mouse);
    assert!(!modes.scroll_enabled(), "mouse mode drives history, not scroll");

    // Back to the default restores scrolling.
    modes.end_explicit();
    assert!(modes.scroll_enabled());

    // Re-entering selection is explicit each time (no accidental scroll).
    modes.begin_selection();
    assert!(!modes.scroll_enabled());
}

#[test]
fn gpu_recovery_keeps_the_pty_and_reruns_nothing() {
    let root = std::env::temp_dir().join(format!("ridge-acc2-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let link = HostLink::connect(kernel.endpoint.clone()).expect("host link");
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);

    let deadline = Instant::now() + Duration::from_secs(30);
    let mut finished: HashSet<u64> = HashSet::new();
    let mut output: Vec<u8> = Vec::new();
    let mut spawned = false;
    let mut marker_one = false;
    let mut sent_recovery_stdin = false;
    let mut host_built = false;
    let mut rebuilt = false;
    let win_one: &[u8] = if cfg!(windows) {
        b"\r\n4242\r\n"
    } else {
        b"\n4242\n"
    };
    let win_two: &[u8] = if cfg!(windows) {
        b"\r\n4343\r\n"
    } else {
        b"\n4343\n"
    };

    // GPU host #1: build and render once against the live pane.
    ensure_fonts().expect("fonts");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        compatible_surface: None,
        force_fallback_adapter: true,
        ..Default::default()
    }))
    .expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("acc2-device"),
            ..Default::default()
        },
    ))
    .expect("device");
    let renderer = std::sync::Arc::new(eframe::egui::mutex::RwLock::new(
        egui_wgpu::Renderer::new(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            egui_wgpu::RendererOptions::default(),
        ),
    ));
    let state = egui_wgpu::RenderState {
        adapter: adapter.clone(),
        #[cfg(not(target_arch = "wasm32"))]
        available_adapters: vec![],
        instance,
        device,
        queue,
        target_format: wgpu::TextureFormat::Rgba8UnormSrgb,
        renderer,
    };

    let mut host = None;
    let mut view = None;
    'outer: loop {
        for event in link.drain_events(128) {
            match event {
                HostEvent::Connected { .. } if !spawned => {
                    link.send(HostCommand::SpawnTerminal {
                        id: CommandId(1),
                        workspace,
                        pane,
                        entry: "dashboard".into(),
                        cwd: root.display().to_string(),
                    })
                    .expect("spawn");
                }
                HostEvent::PaneReady { .. } if !host_built => {
                    spawned = true;
                    host_built = true;
                    let built = TermHost::new(&state, 640.0, 384.0, 1.0).expect("host one");
                    let built_view =
                        TermView::new(&built, 40, 12, 8.0, 16.0, (0.0, 0.0)).expect("view one");
                    host = Some(built);
                    view = Some(built_view);
                    link.send(HostCommand::WriteStdin {
                        id: CommandId(2),
                        pane: key,
                        bytes: b"set /a 4000+242\r\n".to_vec(),
                    })
                    .expect("marker one");
                }
                HostEvent::Output { bytes, .. } => output.extend_from_slice(&bytes),
                HostEvent::CommandFinished { id, ok, .. } => {
                    assert!(ok, "commands must succeed in this scenario");
                    finished.insert(id.0);
                }
                _ => {}
            }
        }
        if !marker_one && output.windows(win_one.len()).any(|w| w == win_one) {
            marker_one = true;
            // Render once with the first host, then TEAR IT DOWN (device
            // recovery simulation): the kernel PTY must not notice.
            if let (Some(host), Some(view)) = (&host, &mut view) {
                host.borrow_mut().begin_frame();
                view.tick_at(1000.0);
                host.borrow_mut().end_frame();
            }
            drop(view.take());
            drop(host.take());
            // Host #2 rises on the same egui device.
            let built = TermHost::new(&state, 640.0, 384.0, 1.0).expect("host two");
            let mut built_view =
                TermView::new(&built, 40, 12, 8.0, 16.0, (0.0, 0.0)).expect("view two");
            // The session's history is still reachable after recovery.
            built_view.feed(&output);
            rebuilt = true;
            host = Some(built);
            view = Some(built_view);
            link.send(HostCommand::WriteStdin {
                id: CommandId(3),
                pane: key,
                bytes: b"set /a 4000+343\r\n".to_vec(),
            })
            .expect("marker two");
            sent_recovery_stdin = true;
        }
        if marker_one
            && sent_recovery_stdin
            && rebuilt
            && output.windows(win_two.len()).any(|w| w == win_two)
        {
            break 'outer;
        }
        assert!(
            Instant::now() < deadline,
            "gpu recovery deadline; out={:?}",
            String::from_utf8_lossy(&output)
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    // Recovery semantics: the PTY still exists, the second marker flowed,
    // and NOTHING re-executed — the only new command was the second stdin.
    let alive = ridge_client::kernel_client::list_domain_ptys(&kernel.endpoint)
        .expect("pty list")
        .iter()
        .any(|info| info.pty_id == pane.0);
    assert!(alive, "GPU recovery must not touch the kernel PTY");
    let expected: HashSet<u64> = [1u64, 2, 3].into_iter().collect();
    assert_eq!(
        finished, expected,
        "no command may run twice and recovery must not re-dispatch: {finished:?}"
    );
    // The rebuilt host renders again on the recovered stack.
    if let (Some(host), Some(view)) = (&host, &mut view) {
        host.borrow_mut().begin_frame();
        view.tick_at(1000.0);
        host.borrow_mut().end_frame();
    }
    let _ = ridge_client::kernel_client::destroy_domain_pty(&kernel.endpoint, pane.0);
}
