//! Workspace layout evidence (CHG-146, acceptance `workspace-layout`).
//!
//! Pure split-tree math plus a two-real-pane lifecycle through the kernel:
//! spawn A and B via the product command path, route typed markers in a
//! rapid A→B→A order and prove each pane sees only its own stream (input
//! ownership), then destroy A and prove B survives. Deterministic:
//! `-- --test-threads=1`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_gui::workspace::{Axis, Layout, Rect, SPLITTER};

#[test]
fn split_math_and_dual_pane_ownership() {
    // ── split-tree math ───────────────────────────────────────────────
    let mut layout = Layout::single();
    let area = Rect {
        x: 0.0,
        y: 0.0,
        w: 1004.0,
        h: 600.0,
    };
    let rects = layout.rects(area);
    assert_eq!(rects.len(), 1);
    let slot_b = layout.split(0, Axis::Horizontal).expect("split");
    let rects = layout.rects(area);
    assert_eq!(rects.len(), 2);
    // Zero-gap adjacency (CHG-201): widths sum exactly to the area.
    let total_w: f32 = rects.iter().map(|(_, r)| r.w).sum::<f32>();
    assert!((total_w - area.w).abs() < 1.5, "width must be conserved");
    let mut sorted = rects.clone();
    sorted.sort_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap());
    for pair in sorted.windows(2) {
        assert!(
            (pair[0].1.x + pair[0].1.w - pair[1].1.x).abs() < 1.5,
            "panes share their edge — no gap"
        );
    }
    // Drag the splitter between them toward the left.
    let (path, first_rect) = layout
        .splitter_at(area, first_rect_edge(&rects), 300.0)
        .expect("splitter hit");
    layout.drag_splitter(&path, area, first_rect.x + 100.0, 300.0);
    let rects_after = layout.rects(area);
    let first_after = rects_after.iter().find(|(slot, _)| *slot == 0).unwrap().1;
    assert!(
        first_after.w < first_rect.w,
        "drag must shrink the first leaf"
    );
    // Close B: the split collapses back to a single leaf A.
    assert!(layout.close(slot_b));
    let rects = layout.rects(area);
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].0, 0);

    // ── dual real panes + rapid A→B→A input ownership ─────────────────
    let root = std::env::temp_dir().join(format!("ridge-workspace-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let link = HostLink::connect(kernel.endpoint.clone()).expect("host link");
    let workspace_a = WorkspaceId::new();
    let workspace_b = WorkspaceId::new();
    let pane_a = PaneId::new();
    let pane_b = PaneId::new();
    let key_a = PaneKey::new(workspace_a, pane_a);
    let key_b = PaneKey::new(workspace_b, pane_b);

    let deadline = Instant::now() + Duration::from_secs(30);
    let mut spawned = 0usize;
    let mut sent = 0usize;
    let mut output: HashMap<PaneKey, Vec<u8>> = HashMap::new();
    let result_5111: &[u8] = if cfg!(windows) { b"\r\n5111\r\n" } else { b"\n5111\n" };
    let result_6111: &[u8] = if cfg!(windows) { b"\r\n6111\r\n" } else { b"\n6111\n" };
    let result_6222: &[u8] = if cfg!(windows) { b"\r\n6222\r\n" } else { b"\n6222\n" };
    // Rapid A→B→A: three ordered stdin batches in switching order.
    let mut phase = 0usize;
    'outer: loop {
        for event in link.drain_events(128) {
            match event {
                HostEvent::Connected { .. } => {
                    link.send(HostCommand::SpawnTerminal {
                        id: CommandId(1),
                        workspace: workspace_a,
                        pane: pane_a,
                        entry: "dashboard".into(),
                        cwd: root.display().to_string(),
                    })
                    .expect("spawn a");
                    link.send(HostCommand::SpawnTerminal {
                        id: CommandId(2),
                        workspace: workspace_b,
                        pane: pane_b,
                        entry: "dashboard".into(),
                        cwd: root.display().to_string(),
                    })
                    .expect("spawn b");
                }
                HostEvent::PaneReady { pane, .. } => {
                    eprintln!("[ws] pane ready {pane}");
                    spawned += 1;
                    if spawned == 2 && sent == 0 {
                        // A types 4000+1111, then B 4000+2222, then A again.
                        link.send(HostCommand::WriteStdin {
                            id: CommandId(3),
                            pane: key_a,
                            bytes: b"set /a 4000+1111\r\n".to_vec(),
                        })
                        .expect("a1");
                        link.send(HostCommand::WriteStdin {
                            id: CommandId(4),
                            pane: key_b,
                            bytes: b"set /a 4000+2222\r\n".to_vec(),
                        })
                        .expect("b");
                        link.send(HostCommand::WriteStdin {
                            id: CommandId(5),
                            pane: key_a,
                            bytes: b"set /a 5000+1111\r\n".to_vec(),
                        })
                        .expect("a2");
                        sent = 3;
                        phase = 1;
                    }
                }
                HostEvent::Output { pane, bytes } => {
                    eprintln!("[ws] output {pane} x{}", bytes.len());
                    output.entry(pane).or_default().extend_from_slice(&bytes);
                }
                HostEvent::CommandFinished { id, ok, error } => {
                    eprintln!("[ws] finished {id:?} ok={ok} err={error:?}");
                    assert!(ok, "command failed: {error:?}");
                }
                _ => {}
            }
        }
        if phase == 1 {
            let a = output.get(&key_a).map(|b| b.as_slice()).unwrap_or(&[]);
            let b = output.get(&key_b).map(|b| b.as_slice()).unwrap_or(&[]);
            let a_ok = a.windows(result_5111.len()).any(|w| w == result_5111)
                && a.windows(result_6111.len()).any(|w| w == result_6111);
            let b_ok = b.windows(result_6222.len()).any(|w| w == result_6222);
            // Ownership: B's stream must never contain A's results and vice
            // versa (each WriteStdin named its exact workspace-bound pane).
            let a_clean = !a.windows(result_6222.len()).any(|w| w == result_6222);
            let b_clean = !b.windows(result_5111.len()).any(|w| w == result_5111)
                && !b.windows(result_6111.len()).any(|w| w == result_6111);
            if a_ok && b_ok && a_clean && b_clean {
                break 'outer;
            }
        }
        assert!(
            Instant::now() < deadline,
            "workspace typing deadline; out={:?}",
            output
                .iter()
                .map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v).into_owned()))
                .collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    // Destroy A; B stays alive and usable.
    link.send(HostCommand::DestroyPane {
        id: CommandId(6),
        pane: key_a,
    })
    .expect("destroy a");
    let mut a_closed = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        for event in link.drain_events(128) {
            if let HostEvent::PaneClosed { pane } = event {
                assert_eq!(pane, key_a);
                a_closed = true;
            }
        }
        if a_closed {
            break;
        }
        assert!(Instant::now() < deadline, "destroy round-trip deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
    let alive = ridge_client::kernel_client::list_domain_ptys(&kernel.endpoint)
        .expect("pty list")
        .iter()
        .any(|info| info.pty_id == pane_b.0);
    assert!(alive, "pane B must survive pane A's destruction");
    let _ = ridge_client::kernel_client::destroy_domain_pty(&kernel.endpoint, pane_b.0);
}

fn super_spliter() -> f32 {
    SPLITTER
}

fn first_rect_edge(rects: &[(usize, Rect)]) -> f32 {
    // The splitter sits at the first leaf's trailing edge.
    let first = rects.iter().min_by_key(|(slot, _)| *slot).unwrap().1;
    first.x + first.w + 1.0
}
