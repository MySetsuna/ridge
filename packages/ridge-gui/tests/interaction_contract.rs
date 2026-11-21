//! Interaction-contract evidence (CHG-189, acceptance
//! `interaction_contracts`): the menu-label/shortcut composition (the
//! real keymap binding on menu items — the old shell printed display-only
//! hints), and the per-target menu sets. Pure model — deterministic
//! (`-- --test-threads=1`).

use ridge_gui::app::{menu_item_label, menu_shortcut};
use ridge_gui::explorer::{row_menu_items, RowAction};
use ridge_gui::git_panel::{mutate_request, GitAction};
use ridge_gui::i18n::{set_locale, Locale};

#[test]
fn menu_labels_carry_real_keymap_shortcuts() {
    // The label composes with the true binding.
    assert_eq!(menu_item_label("split right", Some("Ctrl+Shift+E")), "split right    Ctrl+Shift+E");
    assert_eq!(menu_item_label("copy", None), "copy");
    // Bound menu keys map to their keymap actions; others carry none.
    assert_eq!(menu_shortcut("menu.split_right"), Some("split_horizontal"));
    assert_eq!(menu_shortcut("menu.split_down"), Some("split_vertical"));
    assert_eq!(menu_shortcut("menu.close_pane"), Some("close_pane"));
    assert_eq!(menu_shortcut("menu.copy"), None);
}

#[test]
fn explorer_row_menus_match_the_tauri_sets() {
    let dir: Vec<(&str, RowAction)> = row_menu_items(true).iter().copied().collect();
    assert_eq!(
        dir,
        vec![
            ("menu.new_file", RowAction::NewFile),
            ("menu.new_folder", RowAction::NewFolder),
            ("menu.rename", RowAction::Rename),
            ("menu.delete", RowAction::Delete),
            ("menu.copy_path", RowAction::CopyPath),
            ("menu.cut", RowAction::Cut),
            ("menu.copy", RowAction::CopyFile),
            ("menu.paste", RowAction::Paste),
            ("menu.search_in_folder", RowAction::SearchInFolder),
        ]
    );
    let file: Vec<(&str, RowAction)> = row_menu_items(false).iter().copied().collect();
    assert_eq!(file.first().unwrap(), &("menu.open", RowAction::Open));
    assert!(!file.iter().any(|(_, a)| *a == RowAction::Paste), "no paste on files");
    // Every label resolves in both locales.
    for (key, _) in row_menu_items(true).iter().chain(row_menu_items(false)) {
        for locale in [Locale::Zh, Locale::En] {
            set_locale(locale);
            assert_ne!(ridge_gui::i18n::t(key), *key, "{key} under {locale:?}");
        }
    }
}

#[test]
fn git_sync_menu_ops_map_to_the_typed_mutate_surface() {
    // The graph context menu's sync strip rides the same finite enum.
    let fetch = mutate_request(&GitAction::Fetch, "C:\\repo").expect("fetch request");
    assert_eq!(fetch["operation"], "fetch");
    assert_eq!(fetch["repo_root"], "C:\\repo");
    for (action, op) in [
        (GitAction::Pull, "pull"),
        (GitAction::Push, "push"),
        (GitAction::Sync, "sync"),
    ] {
        let request = mutate_request(&action, "C:\\repo").expect("request");
        assert_eq!(request["operation"], op);
    }
    // Detached checkout reuses the checkout op with the hash as ref.
    let detached = mutate_request(&GitAction::CheckoutDetached("abc1234".into()), "C:\\repo")
        .expect("detached request");
    assert_eq!(detached["operation"], "checkout");
    assert_eq!(detached["branch"], "abc1234");
}
