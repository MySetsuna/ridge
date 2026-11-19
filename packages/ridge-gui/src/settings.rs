//! Versioned settings store (CHG-148).
//!
//! Guarantees (goal §五 data-migration rules, adapted to local settings):
//! schema-versioned JSON with forward-preserving unknown fields; atomic
//! updates via same-directory temp file + rename; a `.bak` backup written
//! before every overwrite; parse failure rolls back to the backup while the
//! corrupt original is preserved as `.corrupt-<ts>` — data is never dropped
//! to fake a clean load.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    Dark,
    Light,
}

impl ThemeChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeChoice::Dark => "dark",
            ThemeChoice::Light => "light",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "dark" => Some(ThemeChoice::Dark),
            "light" => Some(ThemeChoice::Light),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: ThemeChoice,
    /// action -> key label (e.g. "split_horizontal" -> "Ctrl+Shift+E").
    pub keymap: BTreeMap<String, String>,
    /// Unknown fields from newer/older schemas ride along untouched.
    pub extra: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        let mut keymap = BTreeMap::new();
        keymap.insert("split_horizontal".to_string(), "Ctrl+Shift+E".to_string());
        keymap.insert("split_vertical".to_string(), "Ctrl+Shift+O".to_string());
        keymap.insert("close_pane".to_string(), "Ctrl+Shift+W".to_string());
        keymap.insert("toggle_git".to_string(), "Ctrl+Shift+G".to_string());
        Self {
            theme: ThemeChoice::Dark,
            keymap,
            extra: Map::new(),
        }
    }
}

impl Settings {
    fn to_value(&self) -> Value {
        let mut root = self.extra.clone();
        root.insert("schema_version".into(), json!(SCHEMA_VERSION));
        root.insert("theme".into(), json!(self.theme.as_str()));
        root.insert(
            "keymap".into(),
            Value::Object(
                self.keymap
                    .iter()
                    .map(|(k, v)| (k.clone(), json!(v)))
                    .collect(),
            ),
        );
        Value::Object(root)
    }

    fn from_value(value: Value) -> Result<Self, String> {
        let Value::Object(mut root) = value else {
            return Err("settings root must be an object".into());
        };
        let version = root
            .remove("schema_version")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if version > u64::from(SCHEMA_VERSION) {
            // Forward-compatible: read what we understand, keep the rest.
        }
        let theme = root
            .remove("theme")
            .and_then(|v| v.as_str().and_then(ThemeChoice::parse))
            .unwrap_or(ThemeChoice::Dark);
        let keymap = match root.remove("keymap") {
            Some(Value::Object(entries)) => entries
                .into_iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
                .collect(),
            _ => BTreeMap::new(),
        };
        Ok(Self {
            theme,
            keymap,
            extra: root,
        })
    }

    /// Terminal palette derived from the selected theme.
    pub fn terminal_theme(&self) -> ridge_term::render::backend::Theme {
        match self.theme {
            ThemeChoice::Dark => ridge_term::render::backend::Theme::default_dark(),
            ThemeChoice::Light => {
                let mut theme = ridge_term::render::backend::Theme::default_dark();
                theme.bg = [0xf2, 0xf2, 0xf2, 0xff];
                theme.fg = [0x1a, 0x1a, 0x1a, 0xff];
                theme.cursor_color = [0x33, 0x33, 0x33, 0xff];
                theme.cursor_text_color = [0xf2, 0xf2, 0xf2, 0xff];
                theme.tui_bg = [0xe8, 0xe8, 0xe8, 0xff];
                theme
            }
        }
    }
}

/// Parse a "Ctrl+Shift+E"-style hotkey label into egui modifiers + key.
pub fn parse_hotkey(label: &str) -> Option<(eframe::egui::Modifiers, eframe::egui::Key)> {
    let mut modifiers = eframe::egui::Modifiers::NONE;
    let mut key = None;
    for part in label.split('+') {
        match part.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers.ctrl = true,
            "shift" => modifiers.shift = true,
            "alt" => modifiers.alt = true,
            "cmd" | "meta" => modifiers.command = true,
            other => {
                key = match other {
                    "e" => Some(eframe::egui::Key::E),
                    "o" => Some(eframe::egui::Key::O),
                    "w" => Some(eframe::egui::Key::W),
                    "g" => Some(eframe::egui::Key::G),
                    "t" => Some(eframe::egui::Key::T),
                    "f" => Some(eframe::egui::Key::F),
                    _ => None,
                };
            }
        }
    }
    key.map(|key| (modifiers, key))
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn backup_path(&self) -> PathBuf {
        let mut backup = self.path.clone().into_os_string();
        backup.push(".bak");
        PathBuf::from(backup)
    }

    /// Load settings; on corruption roll back to `.bak`; never destroy data.
    pub fn load(&self) -> Settings {
        if let Ok(raw) = std::fs::read_to_string(&self.path) {
            if let Ok(value) = serde_json::from_str::<Value>(&raw) {
                if let Ok(settings) = Settings::from_value(value) {
                    return settings;
                }
            }
            // Preserve the corrupt original before any recovery write.
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut corrupt = self.path.clone().into_os_string();
            corrupt.push(format!(".corrupt-{stamp}"));
            let _ = std::fs::rename(&self.path, PathBuf::from(corrupt));
        }
        if let Ok(raw) = std::fs::read_to_string(self.backup_path()) {
            if let Ok(value) = serde_json::from_str::<Value>(&raw) {
                if let Ok(settings) = Settings::from_value(value) {
                    return settings;
                }
            }
        }
        Settings::default()
    }

    /// Atomic save: back up the current file, write a same-directory temp
    /// file, then rename over the target.
    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("settings dir: {error}"))?;
        }
        if Path::new(&self.path).exists() {
            std::fs::copy(&self.path, self.backup_path())
                .map_err(|error| format!("settings backup: {error}"))?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let payload = serde_json::to_string_pretty(&settings.to_value())
            .map_err(|error| format!("settings serialize: {error}"))?;
        std::fs::write(&tmp, payload).map_err(|error| format!("settings write: {error}"))?;
        std::fs::rename(&tmp, &self.path).map_err(|error| format!("settings commit: {error}"))
    }
}
