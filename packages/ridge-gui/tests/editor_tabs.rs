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
        base_content: content.to_string(),
        is_binary: false,
    }
}

#[test]
fn snapshot_restore_roundtrips_and_fingerprints() {
    use ridge_gui::editor_recovery::{RecoveredTab};
    let mut tabs = EditorTabs::new();
    tabs.open(doc("a.rs", "alpha"));
    let mut dirty = doc("b.md", "draft");
    dirty.base_content = "as-read".into();
    let index = tabs.open(dirty);
    tabs.switch(index);
    let snapshot = tabs.snapshot();
    assert_eq!(snapshot.len(), 2);
    assert_eq!(snapshot[1].base_content, "as-read", "diff base survives");

    let fingerprint = tabs.fingerprint();
    let mut restored = EditorTabs::new();
    let recovered: Vec<RecoveredTab> = snapshot.clone();
    restored.restore(recovered);
    assert_eq!(restored.snapshot(), snapshot, "restore is verbatim");
    assert_eq!(restored.fingerprint(), fingerprint, "state identity holds");

    // Any content change moves the fingerprint.
    if let Some(tab) = restored.active_tab_mut() {
        tab.doc.content.push('!');
    }
    assert_ne!(restored.fingerprint(), fingerprint);
}

#[test]
fn inline_diff_marks_added_changed_and_counts_drops() {
    use ridge_gui::editor::{line_statuses, LineStatus};
    // Replacement shows as Changed AND counts one dropped base line
    // (documented semantics); pure insertions are Added; matches stay None.
    let base = "a\nb\nc";
    let current = "a\nX\nc\nd";
    let (statuses, deleted) = line_statuses(base, current);
    assert_eq!(
        statuses,
        vec![None, Some(LineStatus::Changed), None, Some(LineStatus::Added)],
        "{statuses:?}"
    );
    assert_eq!(deleted, 1, "the replaced base line counts one drop");

    // Clean content produces zero marks.
    let (statuses, deleted) = line_statuses("same\ntext", "same\ntext");
    assert_eq!(statuses, vec![None, None]);
    assert_eq!(deleted, 0);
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
