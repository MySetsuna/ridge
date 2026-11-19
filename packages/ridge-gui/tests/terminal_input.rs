//! Terminal input evidence (CHG-144, acceptance check `terminal-input`).
//!
//! Two layers, both deterministic (`-- --test-threads=1`):
//! 1. Encoder semantics: egui key/IME events translate through the ridge-term
//!    encoder; preedit stays local, commit produces exactly one byte batch,
//!    pane reset drops the IME anchor.
//! 2. Real-PTY e2e: keyboard-originated bytes travel HostLink stdin into a
//!    real cmd.exe and the executed result comes back through the output
//!    lease (line-bounded marker, immune to echoed input).

use std::time::{Duration, Instant};

use eframe::egui;
use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_gui::input::{InputOutcome, InputTranslator};
use ridge_term::term::modes::Modes;

fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn keyboard_bytes_reach_pty_and_ime_commits_once() {
    let modes = Modes::default();

    // ── 1. encoder semantics ──────────────────────────────────────────
    let mut translator = InputTranslator::new();
    assert_eq!(
        translator.on_event(&egui::Event::Text("set /a 900+900".into()), &modes),
        InputOutcome::Bytes(b"set /a 900+900".to_vec())
    );
    // IME preedit is local-only...
    let preedit = egui::ImeEvent::Preedit {
        text: "你".into(),
        active_range_chars: None,
    };
    assert_eq!(
        translator.on_event(&egui::Event::Ime(preedit), &modes),
        InputOutcome::Preedit
    );
    assert_eq!(translator.preedit(), "你");
    // ...and a commit emits exactly one byte batch, clearing the anchor.
    assert_eq!(
        translator.on_event(&egui::Event::Ime(egui::ImeEvent::Commit("你".into())), &modes),
        InputOutcome::Bytes("你".as_bytes().to_vec())
    );
    assert_eq!(translator.preedit(), "");
    // Enter encodes a carriage return; Ctrl+C encodes ETX.
    match translator.on_event(&key_event(egui::Key::Enter, egui::Modifiers::NONE), &modes) {
        InputOutcome::Bytes(bytes) => assert_eq!(bytes, b"\r"),
        other => panic!("enter must encode bytes, got {other:?}"),
    }
    match translator.on_event(
        &key_event(egui::Key::C, egui::Modifiers::CTRL),
        &modes,
    ) {
        InputOutcome::Bytes(bytes) => assert_eq!(bytes, vec![0x03]),
        other => panic!("ctrl+c must encode ETX, got {other:?}"),
    }
    // Plain letters do NOT translate through the key path (Text carries
    // them) — no double send.
    assert_eq!(
        translator.on_event(&key_event(egui::Key::A, egui::Modifiers::NONE), &modes),
        InputOutcome::Ignored
    );
    // Pane switch: the IME anchor must not follow the user.
    let preedit = egui::ImeEvent::Preedit {
        text: "好".into(),
        active_range_chars: None,
    };
    let _ = translator.on_event(&egui::Event::Ime(preedit), &modes);
    translator.reset();
    assert_eq!(translator.preedit(), "");

    // ── 2. real-PTY e2e ───────────────────────────────────────────────
    let root = std::env::temp_dir().join(format!("ridge-terminal-input-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let link = HostLink::connect(kernel.endpoint.clone()).expect("host link");
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);

    // Keyboard-originated bytes: a Text event and the Enter key, translated
    // exactly like the GUI would.
    let mut stdin_bytes = Vec::new();
    stdin_bytes.extend_from_slice(&match translator.on_event(
        &egui::Event::Text("set /a 900+900".into()),
        &modes,
    ) {
        InputOutcome::Bytes(bytes) => bytes,
        other => panic!("text: {other:?}"),
    });
    stdin_bytes.extend_from_slice(&match translator.on_event(
        &key_event(egui::Key::Enter, egui::Modifiers::NONE),
        &modes,
    ) {
        InputOutcome::Bytes(bytes) => bytes,
        other => panic!("enter: {other:?}"),
    });

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut connected = false;
    let mut spawned = false;
    let mut sent = false;
    let mut output: Vec<u8> = Vec::new();
    // The echoed input contains "900+900"; only real execution prints 1800.
    let marker_line: &[u8] = if cfg!(windows) { b"\r\n1800\r\n" } else { b"\n1800\n" };
    'outer: loop {
        for event in link.drain_events(128) {
            match event {
                HostEvent::Connected { .. } => {
                    connected = true;
                    link.send(HostCommand::SpawnTerminal {
                        id: CommandId(1),
                        workspace,
                        pane,
                        entry: "dashboard".into(),
                        cwd: root.display().to_string(),
                    })
                    .expect("spawn");
                }
                HostEvent::PaneReady { .. } => {
                    spawned = true;
                    link.send(HostCommand::WriteStdin {
                        id: CommandId(2),
                        pane: key,
                        bytes: stdin_bytes.clone(),
                    })
                    .expect("stdin");
                    sent = true;
                }
                HostEvent::Output { bytes, .. } => output.extend_from_slice(&bytes),
                HostEvent::CommandFinished { ok: false, error, .. } => {
                    panic!("command failed: {error:?}")
                }
                _ => {}
            }
        }
        if connected
            && spawned
            && sent
            && output.windows(marker_line.len()).any(|w| w == marker_line)
        {
            break 'outer;
        }
        assert!(
            Instant::now() < deadline,
            "typing round-trip deadline; output={:?}",
            String::from_utf8_lossy(&output)
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = ridge_client::kernel_client::destroy_domain_pty(&kernel.endpoint, pane.0);
}
