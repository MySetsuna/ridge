//! Input-protocol evidence (CHG-183, acceptance `input_protocol`): the
//! PTY mouse-reporting seam (mode-gated `encode_mouse` routing with exact
//! SGR bytes), the `?1004` focus sequences, the per-frame gesture
//! ordering model and geometric pane traversal. Pure model —
//! deterministic (`-- --test-threads=1`).

use ridge_gui::input::{
    focus_bytes, mouse_claimed, mouse_route, report_gestures, MouseGesture, MouseOutcome,
    PointerSnapshot,
};
use ridge_gui::workspace::{neighbor, NavDir, Rect};
use ridge_term::term::modes::Modes;

fn claimed_modes() -> Modes {
    let mut modes = Modes::default();
    modes.mouse_normal = true;
    modes.mouse_sgr = true;
    modes
}

fn gesture(button: u8, action: u8) -> MouseGesture {
    MouseGesture {
        button,
        action,
        x: 0.0,
        y: 0.0,
        shift: false,
        ctrl: false,
        alt: false,
    }
}

#[test]
fn unclaimed_modes_keep_local_semantics() {
    let modes = Modes::default();
    assert!(!mouse_claimed(&modes));
    assert_eq!(
        mouse_route(&gesture(0, 0), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Local
    );
}

#[test]
fn claimed_modes_encode_exact_sgr_bytes() {
    let modes = claimed_modes();
    assert!(mouse_claimed(&modes));
    // Cell (0,0) → 1-based coordinates in SGR; M press, m release.
    assert_eq!(
        mouse_route(&gesture(0, 0), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<0;1;1M".to_vec())
    );
    assert_eq!(
        mouse_route(&gesture(0, 1), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<0;1;1m".to_vec())
    );
    // Motion needs ?1002 (drag) / ?1003 (hover): ?1000 alone never
    // reports motion — exact VT semantics.
    assert_eq!(
        mouse_route(&gesture(0, 2), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(Vec::new()),
        "?1000 alone suppresses motion"
    );
    let mut drag = claimed_modes();
    drag.mouse_button_event = true;
    assert_eq!(
        mouse_route(&gesture(0, 2), &drag, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<32;1;1M".to_vec())
    );
    let mut any = claimed_modes();
    any.mouse_any_event = true;
    assert_eq!(
        mouse_route(&gesture(3, 2), &any, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<35;1;1M".to_vec())
    );
    // Wheel = btn 64/65 press events.
    assert_eq!(
        mouse_route(&gesture(64, 0), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<64;1;1M".to_vec())
    );
    // Cell coordinates clamp to the grid and map by cell size.
    let mut at = gesture(0, 0);
    at.x = 8.0 * 5.0 + 2.0;
    at.y = 16.0 * 3.0 + 1.0;
    assert_eq!(
        mouse_route(&at, &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<0;6;4M".to_vec())
    );
}

#[test]
fn x10_suppresses_releases_but_stays_claimed() {
    let mut modes = Modes::default();
    modes.mouse_x10 = true;
    modes.mouse_sgr = true;
    assert!(mouse_claimed(&modes));
    // The encoder suppresses x10 releases — claimed outcome, empty bytes.
    assert_eq!(
        mouse_route(&gesture(0, 1), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(Vec::new())
    );
    assert_eq!(
        mouse_route(&gesture(0, 0), &modes, 8.0, 16.0, 24, 80),
        MouseOutcome::Bytes(b"\x1b[<0;1;1M".to_vec())
    );
}

#[test]
fn focus_sequences_follow_the_1004_contract() {
    let mut modes = Modes::default();
    assert_eq!(focus_bytes(&modes, true), None);
    modes.mouse_focus = true;
    assert_eq!(focus_bytes(&modes, true), Some(b"\x1b[I".to_vec()));
    assert_eq!(focus_bytes(&modes, false), Some(b"\x1b[O".to_vec()));
}

#[test]
fn gesture_model_orders_wheel_press_motion_release() {
    let snapshot = PointerSnapshot {
        pos: Some((2.0, 2.0)),
        delta: (3.0, 0.0),
        pressed: [true, false, false],
        released: [true, false, false],
        held: Some(0),
        wheel: 1.0,
        cancelled: false,
        shift: false,
        ctrl: false,
        alt: false,
    };
    let gestures = report_gestures(&snapshot);
    let shape: Vec<(u8, u8)> = gestures.iter().map(|g| (g.button, g.action)).collect();
    assert_eq!(
        shape,
        vec![(64, 0), (0, 0), (0, 2), (0, 1)],
        "wheel, press, motion, release — natural VT order"
    );
    // Outside the pane: no reportable gestures at all.
    let outside = PointerSnapshot {
        pos: None,
        ..snapshot.clone()
    };
    assert!(report_gestures(&outside).is_empty());
}

#[test]
fn neighbor_traversal_is_geometric() {
    // 2×2 grid: 0 1 / 2 3.
    let rects = vec![
        (0, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }),
        (1, Rect { x: 100.0, y: 0.0, w: 100.0, h: 100.0 }),
        (2, Rect { x: 0.0, y: 100.0, w: 100.0, h: 100.0 }),
        (3, Rect { x: 100.0, y: 100.0, w: 100.0, h: 100.0 }),
    ];
    assert_eq!(neighbor(&rects, 0, NavDir::Right), Some(1));
    assert_eq!(neighbor(&rects, 0, NavDir::Down), Some(2));
    assert_eq!(neighbor(&rects, 3, NavDir::Left), Some(2));
    assert_eq!(neighbor(&rects, 3, NavDir::Up), Some(1));
    assert_eq!(neighbor(&rects, 0, NavDir::Left), None);
    assert_eq!(neighbor(&rects, 0, NavDir::Up), None);
    // Unknown source: no neighbor.
    assert_eq!(neighbor(&rects, 9, NavDir::Right), None);
}

#[test]
fn cancelled_pointer_force_releases_the_held_button() {
    let held = PointerSnapshot {
        pos: Some((2.0, 2.0)),
        delta: (0.0, 0.0),
        pressed: [false, false, false],
        released: [false, false, false],
        held: Some(1),
        wheel: 0.0,
        cancelled: true,
        shift: false,
        ctrl: false,
        alt: false,
    };
    let gestures = report_gestures(&held);
    assert_eq!(
        gestures,
        vec![MouseGesture { button: 1, action: 1, x: 2.0, y: 2.0, shift: false, ctrl: false, alt: false }],
        "exactly one release for the held button"
    );
    // A cancel without a held button produces nothing.
    let idle = PointerSnapshot { held: None, ..held };
    assert!(report_gestures(&idle).is_empty());
}
