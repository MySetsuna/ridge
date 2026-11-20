//! Workspace manager evidence (CHG-169, acceptance `workspace-manager`):
//! the multi-workspace model keeps each workspace's pane tree isolated,
//! the tab operations (add/switch/rename/close-guard/reorder) are exact,
//! and closing a workspace hands back its stash so the app can end the
//! Host sessions. Pure model — deterministic (`-- --test-threads=1`).

use ridge_gui::workspace_manager::{PaneSlot, WorkspaceManager, WorkspaceStash};

fn stash_with_marker(marker: usize) -> WorkspaceStash {
    let mut panes = std::collections::HashMap::new();
    panes.insert(0, PaneSlot::fresh());
    WorkspaceStash {
        layout: ridge_gui::workspace::Layout::single(),
        panes,
        focused: marker,
    }
}

#[test]
fn workspaces_stay_isolated_across_switches() {
    let mut manager = WorkspaceManager::single();
    // Put a recognizable focus marker into the active workspace's live
    // state and exchange it at every switch.
    let mut live = stash_with_marker(0);
    live.focused = 42;
    let two = manager.add("two".into());
    let incoming = manager.switch(two, live);
    assert_eq!(incoming.focused, 0, "new workspace starts clean");
    // The stash of workspace 1 kept its marker.
    assert_eq!(
        manager.entries[0].stash.as_ref().map(|stash| stash.focused),
        Some(42),
        "workspace 1 state parked untouched"
    );
    // Switch back: the marker returns.
    let back = manager.switch(0, stash_with_marker(7));
    assert_eq!(back.focused, 42, "workspace 1 restores exactly");
    assert_eq!(
        manager.entries[1].stash.as_ref().map(|stash| stash.focused),
        Some(7),
        "workspace 2 parked its own state"
    );
}

#[test]
fn tab_operations_are_exact() {
    let mut manager = WorkspaceManager::single();
    let two = manager.add("two".into());
    let three = manager.add("three".into());
    assert_eq!(manager.entries.len(), 3);
    manager.rename(two, "renamed".into());
    assert_eq!(manager.entries[two].name, "renamed");
    manager.rename(two, "   ".into());
    assert_eq!(manager.entries[two].name, "renamed", "blank names refuse");

    manager.reorder(three, 0);
    assert_eq!(manager.entries[0].name, "three");
    assert_eq!(manager.active, 1, "active follows its entry");

    // The last workspace never closes.
    assert!(manager.close(2).is_some(), "closes down to one");
    assert!(manager.close(1).is_some(), "closes down to one");
    assert!(manager.close(0).is_none(), "last workspace stays");
    assert_eq!(manager.entries.len(), 1);
}

#[test]
fn close_hands_back_the_stash_for_session_cleanup() {
    let mut manager = WorkspaceManager::single();
    let two = manager.add("two".into());
    // Park a marker stash in workspace 2 (inactive), then close it.
    let mut live = stash_with_marker(0);
    live.focused = 9;
    manager.switch(two, live);
    let back = manager.switch(0, stash_with_marker(0));
    assert_eq!(back.focused, 9, "workspace 1 restores exactly");
    let doomed = manager
        .close(two)
        .expect("closes")
        .expect("stash comes back");
    assert_eq!(doomed.focused, 0, "the app destroys exactly these panes");
    assert_eq!(manager.entries.len(), 1);
}
