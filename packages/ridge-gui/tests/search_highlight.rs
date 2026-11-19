//! Search evidence (CHG-149, acceptance `search-highlight`).
//!
//! Real scrollback text through the VT core: exact match counts, wrapping
//! next/prev traversal, scroll targets that bring the hit into view, and
//! highlight ranges that map onto the viewport. Pure VT semantics —
//! deterministic (`-- --test-threads=1`).

use ridge_gui::search_bar::SearchBar;
use ridge_term::presentation::RenderTerminal;
use ridge_term::term::Terminal;

#[test]
fn search_counts_navigates_and_highlights() {
    let mut terminal = Terminal::new(6, 24, 100);
    // 12 lines with three "needle" hits at known absolute rows.
    for index in 0..12 {
        if index == 1 || index == 5 || index == 10 {
            terminal.feed(format!("row{index:02} needle here\r\n").as_bytes());
        } else {
            terminal.feed(format!("row{index:02} filler text\r\n").as_bytes());
        }
    }

    let mut search = SearchBar::new();
    search.query = "needle".to_string();
    let count = search.reindex(&terminal);
    assert_eq!(count, 3, "exactly three needles exist");

    // Case sensitivity is honored.
    search.case_sensitive = true;
    assert_eq!(search.reindex(&terminal), 3);
    search.query = "NEEDLE".to_string();
    assert_eq!(search.reindex(&terminal), 0, "case-sensitive miss");
    search.case_sensitive = false;
    search.query = "needle".to_string();
    search.reindex(&terminal);

    // next() walks all three and wraps around to the first again.
    let mut rows = Vec::new();
    for _ in 0..4 {
        let jump = search.next(&terminal).expect("match");
        rows.push(jump.active_index);
        assert_eq!(jump.match_count, 3);
    }
    assert_eq!(rows, vec![1, 2, 0, 1], "wrapping order of active indexes");

    // Each jump's scroll target keeps the match inside the viewport, and the
    // highlight range is a real viewport range.
    let jump = search.next(&terminal).expect("match");
    assert!(jump.highlight.is_some(), "active match maps to a range");
    let offset = jump.scroll_offset;
    assert!(offset <= terminal.scrollback_len());
    // prev() steps backwards from the same walk position.
    let before = search.prev(&terminal).expect("match");
    assert_eq!(
        before.active_index + 1,
        jump.active_index,
        "prev steps one back"
    );

    // The scroll target really reveals a hit line in the viewport.
    // (Apply the same delta the GUI would: scroll to `offset`.)
    let current = terminal.scroll_offset();
    if offset > current {
        terminal.scroll_up_view(offset - current);
    } else {
        terminal.scroll_down_view(current - offset);
    }
    let visible_hit = (0..terminal.rows()).any(|row| {
        terminal
            .viewport_row(row)
            .map(|r| {
                let text: String = r.cells.iter().map(|cell| cell.ch).collect();
                text.contains("needle")
            })
            .unwrap_or(false)
    });
    assert!(visible_hit, "the jump must surface a needle row");

    // clear() resets everything.
    search.clear();
    assert_eq!(search.match_count(), 0);
    assert_eq!(search.reindex(&terminal), 0, "empty query matches nothing");
}
