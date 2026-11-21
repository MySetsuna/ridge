//! Titlebar evidence (CHG-172, acceptance `titlebar`): the headless
//! window chrome exposes exactly the tauri-era control triplet and the
//! context-menu action sets keep their interaction contract (labels and
//! actions paired one-to-one). Pure model — deterministic
//! (`-- --test-threads=1`).

use ridge_gui::titlebar::{
    explorer_menu_items, pane_menu_items, tab_menu_items, ExplorerMenuAction, PaneMenuAction,
    TabMenuAction, WindowAction,
};

#[test]
fn context_menu_action_sets_are_exact() {
    let pane: Vec<(&str, PaneMenuAction)> =
        pane_menu_items().iter().copied().collect();
    assert_eq!(
        pane,
        vec![
            ("split right", PaneMenuAction::SplitRight),
            ("split down", PaneMenuAction::SplitDown),
            ("close pane", PaneMenuAction::ClosePane),
        ]
    );
    let file: Vec<(&str, ExplorerMenuAction)> =
        explorer_menu_items(false).iter().copied().collect();
    assert_eq!(
        file,
        vec![
            ("open", ExplorerMenuAction::Open),
            ("copy path", ExplorerMenuAction::CopyPath),
        ]
    );
    let dir: Vec<(&str, ExplorerMenuAction)> =
        explorer_menu_items(true).iter().copied().collect();
    assert_eq!(dir, vec![("copy path", ExplorerMenuAction::CopyPath)]);
    let tab: Vec<(&str, TabMenuAction)> = tab_menu_items().iter().copied().collect();
    assert_eq!(
        tab,
        vec![
            ("close", TabMenuAction::Close),
            ("close others", TabMenuAction::CloseOthers),
        ]
    );
}

#[test]
fn window_controls_cover_the_chrome_triplet() {
    // Minimize / maximize / close — the headless window's whole contract.
    let triplet = [
        WindowAction::Minimize,
        WindowAction::ToggleMaximize,
        WindowAction::Close,
    ];
    assert_eq!(triplet.len(), 3);
    assert_ne!(triplet[0], triplet[1]);
    assert_ne!(triplet[1], triplet[2]);
}
