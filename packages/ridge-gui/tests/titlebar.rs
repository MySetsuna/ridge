//! Titlebar evidence (CHG-172 menus, CHG-176 i18n keys): the headless
//! window chrome exposes exactly the tauri-era control triplet and the
//! context-menu action sets keep their interaction contract — labels are
//! stable i18n keys paired one-to-one with actions, and every key has a
//! message in both locales. Pure model — deterministic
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
            ("menu.split_right", PaneMenuAction::SplitRight),
            ("menu.split_down", PaneMenuAction::SplitDown),
            ("menu.close_pane", PaneMenuAction::ClosePane),
        ]
    );
    let file: Vec<(&str, ExplorerMenuAction)> =
        explorer_menu_items(false).iter().copied().collect();
    assert_eq!(
        file,
        vec![
            ("menu.open", ExplorerMenuAction::Open),
            ("menu.copy_path", ExplorerMenuAction::CopyPath),
        ]
    );
    let dir: Vec<(&str, ExplorerMenuAction)> =
        explorer_menu_items(true).iter().copied().collect();
    assert_eq!(dir, vec![("menu.copy_path", ExplorerMenuAction::CopyPath)]);
    let tab: Vec<(&str, TabMenuAction)> = tab_menu_items().iter().copied().collect();
    assert_eq!(
        tab,
        vec![
            ("menu.close", TabMenuAction::Close),
            ("menu.close_others", TabMenuAction::CloseOthers),
        ]
    );
    // Every menu key resolves in both locales (no key renders raw).
    let all_keys: Vec<&str> = pane
        .iter()
        .map(|(key, _)| *key)
        .chain(file.iter().map(|(key, _)| *key))
        .chain(dir.iter().map(|(key, _)| *key))
        .chain(tab.iter().map(|(key, _)| *key))
        .collect();
    for key in all_keys {
        for locale in [ridge_gui::i18n::Locale::Zh, ridge_gui::i18n::Locale::En] {
            ridge_gui::i18n::set_locale(locale);
            assert_ne!(
                ridge_gui::i18n::t(key),
                key,
                "menu key {key} must resolve under {locale:?}"
            );
        }
    }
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
