//! Cooperative transport evidence (CHG-163, acceptance `transport-coop`).
//!
//! The cooperative pump state machine runs the full Host story against a
//! REAL kernel through the same REST contract the browser adapter speaks:
//! handshake, two pane spawns, ordered commands with CommandId accounting,
//! output polling across both panes, and idempotent destroy — the same
//! semantics the thread HostLink guarantees. Deterministic:
//! `-- --test-threads=1`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::transport::{CoopLink, HttpKernelTransport};

fn pump_until(
    link: &mut CoopLink<HttpKernelTransport>,
    deadline: Instant,
    mut want: impl FnMut(&mut Vec<HostEvent>) -> bool,
) -> Vec<HostEvent> {
    let mut seen = Vec::new();
    loop {
        link.pump();
        seen.extend(link.drain_events());
        if want(&mut seen) {
            return seen;
        }
        assert!(
            Instant::now() < deadline,
            "pump deadline; events={seen:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn coop_link_drives_the_full_host_story() {
    let root = std::env::temp_dir().join(format!("ridge-coop-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut link = CoopLink::new(HttpKernelTransport {
        endpoint: kernel.endpoint.clone(),
    });

    // Handshake: the first pump connects and reports the runtime epoch.
    let deadline = Instant::now() + Duration::from_secs(30);
    let events = pump_until(&mut link, deadline, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::Connected { .. }))
    });
    assert!(matches!(events[0], HostEvent::Connected { .. }));

    // Two spawns, one workspace per terminal (creation identity).
    let workspace_a = WorkspaceId::new();
    let pane_a = PaneId::new();
    let workspace_b = WorkspaceId::new();
    let pane_b = PaneId::new();
    let key_a = PaneKey::new(workspace_a, pane_a);
    let key_b = PaneKey::new(workspace_b, pane_b);
    for (id, workspace, pane) in [
        (CommandId(1), workspace_a, pane_a),
        (CommandId(2), workspace_b, pane_b),
    ] {
        link.send(HostCommand::SpawnTerminal {
            id,
            workspace,
            pane,
            entry: "dashboard".into(),
            cwd: root.display().to_string(),
        })
        .expect("queue spawn");
    }
    let mut finished: HashSet<u64> = HashSet::new();
    let mut ready = 0usize;
    let deadline = Instant::now() + Duration::from_secs(30);
    let events = pump_until(&mut link, deadline, |events| {
        for event in events.iter() {
            match event {
                HostEvent::PaneReady { .. } => ready += 1,
                HostEvent::CommandFinished { id, ok, .. } => {
                    assert!(*ok, "spawn must succeed");
                    finished.insert(id.0);
                }
                _ => {}
            }
        }
        ready >= 2 && finished.len() >= 2
    });
    assert!(finished.contains(&1) && finished.contains(&2), "{events:?}");

    // Ordered stdins: each pane receives exactly its own marker.
    // Markers match whole lines in the ANSI-stripped stream: color codes and
    // prompt soft wraps cannot hide the result, and the echoed arithmetic
    // input never contains the result text.
    let win_a: &[u8] = b"\n1212\n";
    let win_b: &[u8] = b"\n1313\n";
    link.send(HostCommand::WriteStdin {
        id: CommandId(3),
        pane: key_a,
        // Cross-shell probe (cmd `set /a` + pwsh/sh `$(())`): the kernel
        // resolves its host shell; both idioms print exactly 1212.
        bytes: b"set /a 1200+12\r\necho $((1200+12))\r\n".to_vec(),
    })
    .expect("stdin a");
    link.send(HostCommand::WriteStdin {
        id: CommandId(4),
        pane: key_b,
        bytes: b"set /a 1300+13\r\necho $((1300+13))\r\n".to_vec(),
    })
    .expect("stdin b");
    let mut output_a: Vec<u8> = Vec::new();
    let mut output_b: Vec<u8> = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    let events = pump_until(&mut link, deadline, |events| {
        for event in events.iter() {
            if let HostEvent::Output { pane, bytes } = event {
                if *pane == key_a {
                    output_a.extend_from_slice(bytes);
                } else if *pane == key_b {
                    output_b.extend_from_slice(bytes);
                }
            }
        }
        strip_ansi(&output_a).windows(win_a.len()).any(|w| w == win_a)
            && strip_ansi(&output_b).windows(win_b.len()).any(|w| w == win_b)
    });
    // Ownership: each marker lives only in its own pane's stream.
    assert!(
        !strip_ansi(&output_a).windows(win_b.len()).any(|w| w == win_b),
        "A clean"
    );
    assert!(
        !strip_ansi(&output_b).windows(win_a.len()).any(|w| w == win_a),
        "B clean"
    );
    let _ = events;

    // Destroy A: PaneClosed arrives, B stays alive and streaming.
    link.send(HostCommand::DestroyPane {
        id: CommandId(5),
        pane: key_a,
    })
    .expect("destroy a");
    let deadline = Instant::now() + Duration::from_secs(30);
    pump_until(&mut link, deadline, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::PaneClosed { pane } if *pane == key_a))
    });
    link.send(HostCommand::WriteStdin {
        id: CommandId(6),
        pane: key_b,
        bytes: b"set /a 1400+13\r\necho $((1400+13))\r\n".to_vec(),
    })
    .expect("stdin b2");
    let win_b2: &[u8] = b"\n1413\n";
    let deadline = Instant::now() + Duration::from_secs(30);
    pump_until(&mut link, deadline, |events| {
        for event in events.iter() {
            if let HostEvent::Output { pane, bytes } = event {
                if *pane == key_b {
                    output_b.extend_from_slice(bytes);
                }
            }
        }
        strip_ansi(&output_b).windows(win_b2.len()).any(|w| w == win_b2)
    });

    // Idempotent cleanup: a second destroy of A is explicit, not a panic.
    let result = ridge_client::kernel_client::destroy_domain_pty(&kernel.endpoint, pane_a.0);
    let _ = result;
    let alive_b = ridge_client::kernel_client::list_domain_ptys(&kernel.endpoint)
        .expect("pty list")
        .iter()
        .any(|info| info.pty_id == pane_b.0);
    assert!(alive_b, "pane B survives pane A's destroy");
    let _ = ridge_client::kernel_client::destroy_domain_pty(&kernel.endpoint, pane_b.0);
}

/// ANSI/OSC-stripped bytes with bare `\n` line ends (marker anchor).
fn strip_ansi(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            0x1b => {
                i += 1;
                if i < input.len() && input[i] == b'[' {
                    i += 1;
                    while i < input.len() && !matches!(input[i], 0x40..=0x7e) {
                        i += 1;
                    }
                    i += 1;
                } else if i < input.len() && input[i] == b']' {
                    while i < input.len() && input[i] != 0x07 {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'\r' | 0x07 => i += 1,
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    out
}
