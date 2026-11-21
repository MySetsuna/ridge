//! Settings store evidence (CHG-148, acceptance `settings-store`).
//!
//! Schema-versioned round-trip with unknown-field preservation, atomic
//! updates (no temp litter, rename commit), `.bak` backups before every
//! overwrite, and corruption rollback that never drops user data.
//! Deterministic: `-- --test-threads=1`.

use std::path::PathBuf;

use ridge_gui::settings::{parse_hotkey, Settings, SettingsStore, ThemeChoice};

fn store_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ridge-settings-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("store dir");
    dir
}

#[test]
fn settings_store_round_trips_and_survives_corruption() {
    let dir = store_dir("core");
    let store = SettingsStore::new(dir.join("settings.json"));

    // Round-trip incl. unknown fields from a future schema.
    let mut settings = Settings::default();
    settings.theme = ThemeChoice::Light;
    settings
        .keymap
        .insert("search".to_string(), "Ctrl+F".to_string());
    settings
        .extra
        .insert("future_field".to_string(), serde_json::json!({"kept": true}));
    store.save(&settings).expect("save");
    let loaded = store.load();
    assert_eq!(loaded.theme, ThemeChoice::Light);
    assert_eq!(loaded.keymap.get("search").map(String::as_str), Some("Ctrl+F"));
    assert_eq!(
        loaded.extra.get("future_field"),
        Some(&serde_json::json!({"kept": true})),
        "unknown fields must ride along"
    );
    assert!(!dir.join("settings.json.tmp").exists(), "no temp litter");

    // Second save writes a .bak containing the first payload.
    let mut second = loaded.clone();
    second.theme = ThemeChoice::Dark;
    store.save(&second).expect("save 2");
    let backup = std::fs::read_to_string(dir.join("settings.json.bak")).expect("backup exists");
    assert!(
        backup.contains("\"light\""),
        "backup must hold the previous theme: {backup}"
    );

    // Corruption: the bad original is preserved, the backup is loaded.
    std::fs::write(dir.join("settings.json"), b"{ not json").expect("corrupt");
    let recovered = store.load();
    assert_eq!(recovered.theme, ThemeChoice::Light, "rollback to .bak");
    let corrupt_preserved = std::fs::read_dir(&dir)
        .expect("dir")
        .filter_map(|entry| entry.ok())
        .any(|entry| entry.file_name().to_string_lossy().contains(".corrupt-"));
    assert!(corrupt_preserved, "corrupt original must be preserved");

    // Both corrupt: defaults come back and both originals still exist.
    std::fs::write(dir.join("settings.json"), b"[[[").expect("corrupt again");
    std::fs::write(dir.join("settings.json.bak"), b"also bad").expect("corrupt bak");
    let defaults = store.load();
    assert_eq!(defaults.theme, ThemeChoice::Dark);
    assert!(
        dir.join("settings.json.bak").exists(),
        "the corrupt backup is preserved, never dropped"
    );

    // Theme mapping feeds the terminal palette.
    let light = Settings {
        theme: ThemeChoice::Light,
        ..Settings::default()
    };
    assert_eq!(light.terminal_theme().bg, [0xf2, 0xf2, 0xf2, 0xff]);

    // Hotkey labels parse into modifiers + key.
    let (modifiers, key) = parse_hotkey("Ctrl+Shift+E").expect("hotkey parses");
    assert!(modifiers.ctrl && modifiers.shift);
    assert_eq!(key, eframe::egui::Key::E);
}

#[test]
fn schema_v2_loads_v1_and_round_trips_the_theme_catalog() {
    let dir = store_dir("v2");
    let store = SettingsStore::new(dir.join("settings.json"));

    // A v1 file (no v2 fields) loads with the new defaults intact.
    std::fs::write(
        dir.join("settings.json"),
        r#"{"schema_version":1,"theme":"light","keymap":{"search":"Ctrl+F"}}"#,
    )
    .expect("v1 file");
    let v1 = store.load();
    assert_eq!(v1.theme, ThemeChoice::Light);
    assert_eq!(v1.term_font_size, 14);
    assert_eq!(v1.editor_font_size, 13);
    assert_eq!(v1.scrollback_lines, 1000);
    assert_eq!(v1.default_cwd, "");
    assert!(v1.custom_themes.is_empty(), "v1 has no theme catalog");

    // v2 round-trip: custom theme catalog, font sizes, scrollback, cwd and
    // unknown fields all survive.
    let mut settings = v1.clone();
    settings.theme = ThemeChoice::Custom("custom-1".to_string());
    settings.custom_themes = vec![ridge_gui::settings::CustomTheme {
        id: "custom-1".to_string(),
        label: "Solar".to_string(),
        kind: ridge_gui::settings::ThemeKind::Light,
        colors: std::collections::BTreeMap::from([("bg".to_string(), "#123456".to_string())]),
    }];
    settings.term_font_size = 18;
    settings.editor_font_size = 15;
    settings.scrollback_lines = 5000;
    settings.default_cwd = r"C:\code\wind\packages".to_string();
    settings
        .extra
        .insert("future_field".to_string(), serde_json::json!(7));
    store.save(&settings).expect("save v2");
    let loaded = store.load();
    assert_eq!(loaded, settings, "schema v2 round-trips whole settings");
    assert_eq!(loaded.theme.custom_id(), Some("custom-1"));
    assert_eq!(loaded.custom_themes[0].colors["bg"], "#123456");
    assert_eq!(
        loaded.extra.get("future_field"),
        Some(&serde_json::json!(7)),
        "unknown fields keep riding along"
    );

    // Out-of-range sizes clamp instead of poisoning the settings.
    std::fs::write(
        dir.join("settings.json"),
        r#"{"schema_version":2,"term_font_size":99,"editor_font_size":2,"scrollback_lines":5}"#,
    )
    .expect("out-of-range file");
    let clamped = store.load();
    assert_eq!(clamped.term_font_size, 32);
    assert_eq!(clamped.editor_font_size, 8);
    assert_eq!(clamped.scrollback_lines, 100);
}
