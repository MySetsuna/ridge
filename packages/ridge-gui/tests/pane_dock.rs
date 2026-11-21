//! Pane dock evidence (CHG-177, acceptance `pane_dock`): the dock
//! drag-and-drop layout algebra — drop-zone quadrant mapping, zone band
//! geometry and `Layout::move_pane` (edge re-split vs center swap, stable
//! slot ids, refusal of self/unknown drops) — plus the pane pill's pure
//! label and menu models. Pure model — deterministic
//! (`-- --test-threads=1`).

use ridge_core::commands::git::GitDiffSummary;
use ridge_gui::pane_pills::{pill_label, pill_static_items, PillAction};
use ridge_gui::workspace::{zone_band, zone_for, Axis, DropZone, Layout, Rect};

fn rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    }
}

fn rect_map(layout: &Layout) -> Vec<(usize, Rect)> {
    layout.rects(rect())
}

#[test]
fn zone_for_maps_the_quadrant_bands() {
    // The outer 25% bands are edges; the middle cross is Center.
    assert_eq!(zone_for(rect(), 5.0, 50.0), DropZone::Left);
    assert_eq!(zone_for(rect(), 24.0, 50.0), DropZone::Left);
    assert_eq!(zone_for(rect(), 25.0, 50.0), DropZone::Center);
    assert_eq!(zone_for(rect(), 95.0, 50.0), DropZone::Right);
    assert_eq!(zone_for(rect(), 75.0, 50.0), DropZone::Right);
    assert_eq!(zone_for(rect(), 50.0, 5.0), DropZone::Top);
    assert_eq!(zone_for(rect(), 50.0, 95.0), DropZone::Bottom);
    assert_eq!(zone_for(rect(), 50.0, 50.0), DropZone::Center);
}

#[test]
fn zone_band_covers_the_zone() {
    let left = zone_band(rect(), DropZone::Left);
    assert_eq!((left.x, left.w), (0.0, 25.0));
    let right = zone_band(rect(), DropZone::Right);
    assert_eq!((right.x, right.w), (75.0, 25.0));
    let top = zone_band(rect(), DropZone::Top);
    assert_eq!((top.y, top.h), (0.0, 25.0));
    let bottom = zone_band(rect(), DropZone::Bottom);
    assert_eq!((bottom.y, bottom.h), (75.0, 25.0));
    assert_eq!(zone_band(rect(), DropZone::Center), rect());
}

#[test]
fn move_pane_re_splits_the_target_on_edges() {
    // [0 | 1]: move 1 to the LEFT of 0 → [1 | 0].
    let mut layout = Layout::single();
    layout.split(0, Axis::Horizontal);
    assert!(layout.move_pane(1, 0, DropZone::Left));
    let rects = rect_map(&layout);
    assert_eq!(rects.len(), 2, "slot count preserved");
    let by_slot = |slot: usize| {
        rects
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, r)| *r)
            .expect("slot present")
    };
    assert!(by_slot(1).x < by_slot(0).x, "mover lands left of target");
    // Move 1 to the BOTTOM of 0 → stacked vertically (1 below 0).
    assert!(layout.move_pane(1, 0, DropZone::Bottom));
    let rects = rect_map(&layout);
    let by_slot = |slot: usize| {
        rects
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, r)| *r)
            .expect("slot present")
    };
    assert!(by_slot(1).y > by_slot(0).y, "mover lands below target");
}

#[test]
fn move_pane_center_swaps_the_two_leaves() {
    let mut layout = Layout::single();
    layout.split(0, Axis::Horizontal);
    assert!(layout.move_pane(0, 1, DropZone::Center));
    let rects = rect_map(&layout);
    let x_of = |slot: usize| {
        rects
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, r)| r.x)
            .expect("slot present")
    };
    assert!(x_of(1) < x_of(0), "slots swapped sides");
}

#[test]
fn move_pane_preserves_untouched_panes() {
    // Three panes: [0 | (1 / 2)]. Move 0 to the bottom of 2 — pane 1
    // must survive with its slot id.
    let mut layout = Layout::single();
    layout.split(0, Axis::Horizontal);
    layout.split(1, Axis::Vertical);
    assert!(layout.move_pane(0, 2, DropZone::Bottom));
    let slots: Vec<usize> = rect_map(&layout).into_iter().map(|(slot, _)| slot).collect();
    let mut sorted = slots.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, vec![0, 1, 2], "all slots survive with stable ids");
}

#[test]
fn move_pane_refuses_self_and_unknown_slots() {
    let mut layout = Layout::single();
    layout.split(0, Axis::Horizontal);
    assert!(!layout.move_pane(0, 0, DropZone::Left), "self drop refused");
    assert!(!layout.move_pane(0, 9, DropZone::Left), "unknown target refused");
    assert!(!layout.move_pane(9, 0, DropZone::Left), "unknown source refused");
    assert_eq!(rect_map(&layout).len(), 2, "layout unchanged after refusals");
}

#[test]
fn pill_label_and_menu_model() {
    let summary = GitDiffSummary {
        added: 2,
        removed: 1,
    };
    assert_eq!(pill_label("main", Some(&summary)), "⑂ main +2/-1");
    assert_eq!(pill_label("dev", None), "⑂ dev");
    let items: Vec<(&str, PillAction)> = pill_static_items().iter().cloned().collect();
    assert_eq!(
        items,
        vec![
            ("pill.open_scm", PillAction::OpenScm),
            ("common.refresh", PillAction::Refresh),
        ]
    );
}
