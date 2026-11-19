//! Multi-tab editor evidence (CHG-155, acceptance `editor-tabs`).
//!
//! Tab lifecycle is exact: opening N files keeps content and dirty state
//! across switches, re-opening the same path dedupes and focuses, closing
//! drops that tab's state with proper focus fallback, and the active path
//! feeds the Diff panel. Pure model — deterministic
//! (`-- --test-threads=1`).

use ridge_gui::editor::EditorDoc;
use ridge_gui::editor_tabs::EditorTabs;

fn doc(path: &str, content: &str) -> EditorDoc {
    EditorDoc {
        path: path.to_string(),
        content: content.to_string(),
        base_sha: String::new(),
        is_binary: false,
    }
}

#[test]
fn tabs_lifecycle_keeps_state_and_dedupes() {
    let mut tabs = EditorTabs::new();
    assert!(tabs.is_empty());

    // Open three files: active tracks the newest.
    tabs.open(doc("a.rs", "alpha"));
    tabs.open(doc("b.rs", "beta"));
    tabs.open(doc("c.rs", "gamma"));
    assert_eq!(tabs.len(), 3);
    assert_eq!(tabs.active_path(), Some("c.rs"));
    assert_eq!(tabs.active_index(), 2);

    // Edit + dirty the first tab, switch around: state survives.
    tabs.switch(0);
    if let Some(tab) = tabs.active_tab_mut() {
        tab.doc.content = "alpha edited".to_string();
        tab.dirty = true;
    }
    tabs.switch(2);
    tabs.switch(0);
    let tab = tabs.active_tab().expect("tab a");
    assert_eq!(tab.doc.content, "alpha edited");
    assert!(tab.dirty);
    assert_eq!(tabs.dirty_count(), 1);

    // Re-opening the same path dedupes and focuses the existing tab.
    let index = tabs.open(doc("b.rs", "beta"));
    assert_eq!(tabs.len(), 3, "dedupe: no fourth tab");
    assert_eq!(index, 1);
    assert_eq!(tabs.active_path(), Some("b.rs"));
    assert_eq!(
        tabs.active_tab().expect("tab b").doc.content,
        "beta",
        "dedupe keeps the existing tab's content"
    );

    // The active path feeds the Diff panel.
    assert_eq!(tabs.active_path(), Some("b.rs"));

    // Close the middle tab: focus falls forward to the nearest survivor.
    assert!(tabs.close(1));
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs.active_path(), Some("c.rs"));

    // Close before the active index: active shifts back by one.
    tabs.switch(1); // c.rs
    assert!(tabs.close(0)); // removes a.rs (before active)
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs.active_path(), Some("c.rs"));
    assert_eq!(tabs.dirty_count(), 0, "closed dirty tab's state is dropped");

    // Last close returns to empty without panicking; extra close is false.
    assert!(tabs.close(0));
    assert!(tabs.is_empty());
    assert!(!tabs.close(0));
    assert_eq!(tabs.active_index(), 0);
}
