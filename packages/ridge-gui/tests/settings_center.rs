//! Settings center evidence (CHG-173, acceptance `settings_center`): the
//! custom-theme contract's pure halves — color key inventory partition,
//! hex algebra, the theme→terminal palette and theme→egui visuals
//! mappings, the theme-card grid model, editor form assembly, font cell
//! metrics and the default-cwd sandbox guard. Pure model — deterministic
//! (`-- --test-threads=1`).

use std::collections::BTreeMap;

use ridge_gui::settings::{CustomTheme, Settings, ThemeChoice, ThemeKind};
use ridge_gui::theme_model::{
    alpha_of, core_color_keys, form_preview, form_to_theme, form_valid, hex6, parse_hex8, seed_form,
    terminal_theme_for, theme_cards, visuals_for, with_alpha, ANSI_COLOR_KEYS, CORE_COLOR_GROUPS,
};

#[test]
fn core_groups_partition_the_core_keys() {
    let flat = core_color_keys();
    assert_eq!(flat.len(), 18, "18 core color keys");
    let mut sorted = flat.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 18, "no duplicate keys across groups");
    // Every group contributes labeled keys (the editor's section display).
    for (title, keys) in CORE_COLOR_GROUPS {
        assert!(!title.is_empty());
        assert!(!keys.is_empty());
        for key in *keys {
            assert!(flat.contains(key), "{key} must sit in exactly one group");
        }
    }
    // The ANSI section is exactly 16 keys.
    assert_eq!(ANSI_COLOR_KEYS.len(), 16);
}

#[test]
fn hex_algebra_round_trips() {
    assert_eq!(parse_hex8("#ff8000"), Some([0xff, 0x80, 0x00, 0xff]));
    assert_eq!(parse_hex8("ff8000cc"), Some([0xff, 0x80, 0x00, 0xcc]));
    assert_eq!(parse_hex8("#f80"), Some([0xff, 0x88, 0x00, 0xff]));
    assert_eq!(parse_hex8("nope"), None);
    assert_eq!(ridge_gui::theme_model::format_hex8([0xff, 0x80, 0x00, 0xff]), "#ff8000");
    assert_eq!(
        ridge_gui::theme_model::format_hex8([0xff, 0x80, 0x00, 0xcc]),
        "#ff8000cc"
    );
    assert_eq!(hex6("#ff8000cc"), "#ff8000");
    assert_eq!(hex6("garbage"), "#000000");
    assert!((alpha_of("#ff800080") - 128.0 / 255.0).abs() < 1e-6);
    assert!((alpha_of("#ff8000") - 1.0).abs() < 1e-6);
    assert_eq!(with_alpha("#ff8000", 0.5), "#ff800080");
    assert_eq!(with_alpha("#ff8000", 1.0), "#ff8000");
}

fn custom(colors: &[(&str, &str)]) -> CustomTheme {
    CustomTheme {
        id: "custom-1".into(),
        label: "Test".into(),
        kind: ThemeKind::Dark,
        colors: colors
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<String, String>>(),
    }
}

#[test]
fn custom_theme_maps_onto_the_terminal_palette() {
    let theme = custom(&[
        ("term-bg", "#102030"),
        ("fg", "#e0e0e0"),
        ("accent", "#ff0000"),
        ("tui-bg", "#050505"),
        ("ansi-red", "#aa1111"),
    ]);
    let palette = terminal_theme_for(&ThemeChoice::Custom("custom-1".into()), &[theme]);
    assert_eq!(palette.bg, [0x10, 0x20, 0x30, 0xff], "term-bg → background");
    assert_eq!(palette.fg, [0xe0, 0xe0, 0xe0, 0xff], "fg → foreground");
    assert_eq!(palette.cursor_color, [0xff, 0x00, 0x00, 0xff], "accent → cursor");
    assert_eq!(palette.tui_bg, [0x05, 0x05, 0x05, 0xff], "tui-bg → tuiBackground");
    assert_eq!(palette.palette[1], [0xaa, 0x11, 0x11, 0xff], "ansi-red → red");
    // Keys the theme does not set keep the dark base (partial themes).
    let base = ridge_term::render::backend::Theme::default_dark();
    assert_eq!(palette.palette[2], base.palette[2], "untouched ANSI keeps base");
    // Built-ins never route through the custom pipeline.
    assert_eq!(
        terminal_theme_for(&ThemeChoice::Dark, &[]).bg,
        base.bg
    );
}

#[test]
fn custom_theme_maps_onto_egui_visuals() {
    let theme = custom(&[
        ("bg", "#111111"),
        ("bg-raised", "#222222"),
        ("border", "#33333380"),
        ("fg", "#f0f0f0"),
        ("fg-muted", "#888888"),
        ("accent", "#00ff00"),
    ]);
    let visuals = visuals_for(&ThemeChoice::Custom("custom-1".into()), &[theme]);
    assert_eq!(visuals.window_fill, eframe::egui::Color32::from_rgb(0x11, 0x11, 0x11));
    assert_eq!(visuals.panel_fill, eframe::egui::Color32::from_rgb(0x22, 0x22, 0x22));
    assert_eq!(
        visuals.window_stroke.color,
        eframe::egui::Color32::from_rgba_unmultiplied(0x33, 0x33, 0x33, 0x80)
    );
    assert_eq!(visuals.override_text_color, Some(eframe::egui::Color32::from_rgb(0xf0, 0xf0, 0xf0)));
    assert_eq!(visuals.weak_text_color, Some(eframe::egui::Color32::from_rgb(0x88, 0x88, 0x88)));
    assert_eq!(visuals.selection.bg_fill, eframe::egui::Color32::from_rgb(0x00, 0xff, 0x00));
    assert_eq!(visuals.hyperlink_color, eframe::egui::Color32::from_rgb(0x00, 0xff, 0x00));
    // Built-ins are exactly the stock visuals (no drift).
    assert_eq!(visuals_for(&ThemeChoice::Dark, &[]), eframe::egui::Visuals::dark());
    assert_eq!(visuals_for(&ThemeChoice::Light, &[]), eframe::egui::Visuals::light());
    // A dangling custom id falls back to the dark base — never a blank window.
    let dangling = visuals_for(&ThemeChoice::Custom("gone".into()), &[]);
    assert_eq!(
        dangling.window_fill,
        eframe::egui::Visuals::dark().window_fill,
        "dangling custom falls back to the dark base"
    );
}

#[test]
fn theme_cards_mark_selection_and_customs() {
    let customs = vec![
        custom(&[("bg", "#123456")]),
        CustomTheme {
            id: "custom-2".into(),
            label: "Second".into(),
            kind: ThemeKind::Light,
            colors: BTreeMap::new(),
        },
    ];
    let cards = theme_cards(&ThemeChoice::Custom("custom-1".into()), &customs);
    assert_eq!(cards.len(), 4, "dark + light + two customs");
    assert_eq!(cards[0].id, "dark");
    assert!(!cards[0].custom && !cards[0].selected);
    assert_eq!(cards[1].id, "light");
    assert!(!cards[1].selected);
    assert_eq!(cards[2].id, "custom-1");
    assert!(cards[2].custom && cards[2].selected, "active custom is selected");
    assert!(cards[3].custom && !cards[3].selected);
    // The card preview reads the theme's own colors.
    assert_eq!(cards[2].preview.bg, eframe::egui::Color32::from_rgb(0x12, 0x34, 0x56));
}

#[test]
fn form_assembly_trims_and_validates() {
    let base = ridge_gui::theme_model::default_dark_colors();
    let form = seed_form("  Solar  ", ThemeKind::Light, &base);
    assert!(form_valid(&form));
    assert_eq!(form.kind, ThemeKind::Light);
    assert_eq!(form.colors, base, "seed copies the base palette");

    let mut empty = seed_form("   ", ThemeKind::Dark, &BTreeMap::new());
    assert!(!form_valid(&empty), "blank name cannot save");
    empty.label = "ok".into();
    let theme = form_to_theme(&empty, "custom-9");
    assert_eq!(theme.label, "ok");
    assert_eq!(theme.id, "custom-9");

    // Preview: an empty form previews its base, never black.
    let blank = seed_form("", ThemeKind::Dark, &BTreeMap::new());
    let preview = form_preview(&blank);
    assert_ne!(preview.bg, eframe::egui::Color32::BLACK);
}

#[test]
fn cell_metrics_scale_from_the_14px_reference() {
    let mut settings = Settings::default();
    assert_eq!(settings.cell_metrics(), (8.0, 16.0), "14 px reference");
    settings.term_font_size = 28;
    assert_eq!(settings.cell_metrics(), (16.0, 32.0), "scales proportionally");
    settings.term_font_size = 8;
    let (w, h) = settings.cell_metrics();
    assert!(w > 0.0 && h > 0.0 && w < 8.0 && h < 16.0);
}

#[test]
fn spawn_cwd_prefers_the_default_only_inside_the_root() {
    let settings = |cwd: &str| Settings {
        default_cwd: cwd.to_string(),
        ..Settings::default()
    };
    let root = r"C:\code\wind";
    let current = r"C:\code\wind";
    // Empty default → the desktop working directory.
    assert_eq!(settings("").spawn_cwd(current, root), current);
    // Absolute and inside the root → the default wins (case/slash tolerant).
    assert_eq!(
        settings(r"c:\Code\wind\packages").spawn_cwd(current, root),
        r"c:\Code\wind\packages"
    );
    assert_eq!(
        settings("C:/code/wind/sub").spawn_cwd(current, root),
        "C:/code/wind/sub"
    );
    // Outside the root → the sandbox would reject it; fall back.
    assert_eq!(
        settings(r"C:\elsewhere").spawn_cwd(current, root),
        current,
        "outside the FS root must fall back"
    );
    // Relative paths are never trusted.
    assert_eq!(settings("sub").spawn_cwd(current, root), current);
}

#[test]
fn resolve_fs_root_prefers_the_configured_workspace() {
    use ridge_gui::app::resolve_fs_root;
    // Configured absolute + existing wins (the old default-cwd duty).
    let existing = std::env::current_dir().expect("cwd").display().to_string();
    assert_eq!(resolve_fs_root(&existing, "/fallback"), existing);
    // Garbage / relative / missing paths fall back to the working dir.
    assert_eq!(resolve_fs_root("", "/fallback"), "/fallback");
    assert_eq!(resolve_fs_root("relative/path", "/fallback"), "/fallback");
    assert_eq!(
        resolve_fs_root(r"Z:\definitely\missing\nowhere", "/fallback"),
        "/fallback"
    );
}
