//! Selection round-trip evidence (CHG-145, acceptance `selection-roundtrip`).
//!
//! Mouse coordinates map to grid cells, the normalized ridge-term `Range`
//! extracts exact grid text (the clipboard payload), and the scrollback
//! history view shows earlier semantic rows after wheel paging. Pure VT-core
//! semantics — deterministic (`-- --test-threads=1`).

use ridge_gui::selection::{selected_text, SelectionState};
use ridge_term::term::Terminal;

#[test]
fn drag_select_extracts_grid_text_and_scrollback_shows_history() {
    let mut terminal = Terminal::new(6, 20, 100);
    // Three known rows; feed bytes that also exercise wrapping semantics.
    terminal.feed(b"alpha line\r\nbeta line\r\ngamma line\r\n");

    // ── drag: from (row 1, col 0) to (row 2, col 5) ───────────────────
    let mut selection = SelectionState::new();
    let cell_w = 8.0;
    let cell_h = 16.0;
    let start = SelectionState::cell_at(1.0, 20.0, cell_w, cell_h, 6, 20);
    let end = SelectionState::cell_at(45.0, 40.0, cell_w, cell_h, 6, 20);
    assert_eq!((start.row, start.col), (1, 0));
    assert_eq!((end.row, end.col), (2, 5));
    selection.begin(start);
    selection.drag(end);
    let range = selection.finish().expect("drag yields a range");
    assert!(!range.is_empty());
    let text = selected_text(&terminal, range);
    assert_eq!(text, "beta line\ngamma");

    // Degenerate click clears instead of selecting.
    let mut click = SelectionState::new();
    click.begin(start);
    click.drag(start);
    assert!(click.finish().is_none());

    // ── scrollback history view ───────────────────────────────────────
    // Overflow the 6-row grid so earlier lines genuinely leave the live
    // viewport; paging up must surface them again as history.
    for index in 1..=10 {
        terminal.feed(format!("line{index:02}\r\n").as_bytes());
    }
    let live_shows_line01 = (0..terminal.rows()).any(|row| {
        terminal
            .viewport_row(row)
            .map(|r| {
                let text: String = r.cells.iter().map(|cell| cell.ch).collect();
                text.contains("line01")
            })
            .unwrap_or(false)
    });
    assert!(!live_shows_line01, "line01 must have scrolled out of view");
    terminal.scroll_up_view(10);
    let history_shows_line01 = (0..terminal.rows()).any(|row| {
        terminal
            .viewport_row(row)
            .map(|r| {
                let text: String = r.cells.iter().map(|cell| cell.ch).collect();
                text.contains("line01")
            })
            .unwrap_or(false)
    });
    assert!(
        history_shows_line01,
        "history view must surface earlier scrollback rows"
    );
    terminal.scroll_to_bottom();
}
