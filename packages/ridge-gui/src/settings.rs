//! Versioned settings store (CHG-148, schema v2 in CHG-173).
//!
//! Guarantees (goal §五 data-migration rules, adapted to local settings):
//! schema-versioned JSON with forward-preserving unknown fields; atomic
//! updates via same-directory temp file + rename; a `.bak` backup written
//! before every overwrite; parse failure rolls back to the backup while the
//! corrupt original is preserved as `.corrupt-<ts>` — data is never dropped
//! to fake a clean load.
//!
//! Schema v2 (CHG-173) adds the theme catalog (custom themes), the font
//! sizes, the scrollback budget and the default spawn cwd. v1 files load
//! with defaults for the new fields.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

pub use crate::theme_model::{CustomTheme, ThemeChoice, ThemeKind};

pub const SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: ThemeChoice,
    /// User-authored themes (settings theme catalog).
    pub custom_themes: Vec<CustomTheme>,
    /// Interface language (`"zh"` / `"en"`, CHG-176).
    pub lang: String,
    /// Sidebar width in px (CHG-187, the old `ridge-sidebar-width`).
    pub sidebar_width: u16,
    /// Sidebar collapsed state (CHG-187).
    pub sidebar_collapsed: bool,
    /// Terminal font size in CSS px (8..=32).
    pub term_font_size: u16,
    /// Editor font size in CSS px (8..=32).
    pub editor_font_size: u16,
    /// Scrollback budget per pane, in lines (applies to newly opened panes).
    pub scrollback_lines: u32,
    /// Default spawn cwd; empty = the desktop working directory.
    pub default_cwd: String,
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
        keymap.insert("toggle_search".to_string(), "Ctrl+Shift+F".to_string());
        Self {
            theme: ThemeChoice::Dark,
            custom_themes: Vec::new(),
            lang: "zh".to_string(),
            sidebar_width: 288,
            sidebar_collapsed: false,
            term_font_size: 14,
            editor_font_size: 13,
            scrollback_lines: 1000,
            default_cwd: String::new(),
            keymap,
            extra: Map::new(),
        }
    }
}

fn custom_theme_to_value(theme: &CustomTheme) -> Value {
    json!({
        "id": theme.id,
        "label": theme.label,
        "type": theme.kind.as_str(),
        "colors": Value::Object(
            theme.colors.iter().map(|(k, v)| (k.clone(), json!(v))).collect()
        ),
    })
}

fn custom_theme_from_value(value: &Value) -> Option<CustomTheme> {
    let id = value.get("id")?.as_str()?.to_string();
    let label = value.get("label").and_then(Value::as_str).unwrap_or("").to_string();
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .and_then(ThemeKind::parse)
        .unwrap_or(ThemeKind::Dark);
    let mut colors = BTreeMap::new();
    if let Some(entries) = value.get("colors").and_then(Value::as_object) {
        for (key, value) in entries {
            if let Some(text) = value.as_str() {
                colors.insert(key.clone(), text.to_string());
            }
        }
    }
    Some(CustomTheme {
        id,
        label,
        kind,
        colors,
    })
}

impl Settings {
    fn to_value(&self) -> Value {
        let mut root = self.extra.clone();
        root.insert("schema_version".into(), json!(SCHEMA_VERSION));
        root.insert("theme".into(), json!(self.theme.as_str()));
        root.insert(
            "custom_themes".into(),
            Value::Array(
                self.custom_themes
                    .iter()
                    .map(custom_theme_to_value)
                    .collect(),
            ),
        );
        root.insert("lang".into(), json!(self.lang));
        root.insert("sidebar_width".into(), json!(self.sidebar_width));
        root.insert("sidebar_collapsed".into(), json!(self.sidebar_collapsed));
        root.insert("term_font_size".into(), json!(self.term_font_size));
        root.insert("editor_font_size".into(), json!(self.editor_font_size));
        root.insert("scrollback_lines".into(), json!(self.scrollback_lines));
        root.insert("default_cwd".into(), json!(self.default_cwd));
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
            .and_then(|v| v.as_str().map(ThemeChoice::parse))
            .unwrap_or(ThemeChoice::Dark);
        let custom_themes = match root.remove("custom_themes") {
            Some(Value::Array(entries)) => entries
                .iter()
                .filter_map(custom_theme_from_value)
                .collect(),
            _ => Vec::new(),
        };
        let lang = root
            .remove("lang")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "zh".to_string());
        let sidebar_width = root
            .remove("sidebar_width")
            .and_then(|v| v.as_u64())
            .map(|n| n.clamp(160, 2000) as u16)
            .unwrap_or(288);
        let sidebar_collapsed = root
            .remove("sidebar_collapsed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let clamp_size = |value: Option<Value>, fallback: u16| {
            value
                .and_then(|v| v.as_u64())
                .map(|n| n.clamp(8, 32) as u16)
                .unwrap_or(fallback)
        };
        let term_font_size = clamp_size(root.remove("term_font_size"), 14);
        let editor_font_size = clamp_size(root.remove("editor_font_size"), 13);
        let scrollback_lines = root
            .remove("scrollback_lines")
            .and_then(|v| v.as_u64())
            .map(|n| n.clamp(100, 100_000) as u32)
            .unwrap_or(1000);
        let default_cwd = root
            .remove("default_cwd")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        let keymap = match root.remove("keymap") {
            Some(Value::Object(entries)) => entries
                .into_iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
                .collect(),
            _ => BTreeMap::new(),
        };
        Ok(Self {
            theme,
            custom_themes,
            lang,
            sidebar_width,
            sidebar_collapsed,
            term_font_size,
            editor_font_size,
            scrollback_lines,
            default_cwd,
            keymap,
            extra: root,
        })
    }

    /// Terminal palette for the selected theme (custom themes map through
    /// the xterm-style override seam).
    pub fn terminal_theme(&self) -> ridge_term::render::backend::Theme {
        crate::theme_model::terminal_theme_for(&self.theme, &self.custom_themes)
    }

    /// egui visuals for the selected theme.
    pub fn visuals(&self) -> eframe::egui::Visuals {
        crate::theme_model::visuals_for(&self.theme, &self.custom_themes)
    }

    /// Terminal cell metrics (CSS px) for the configured font size. The
    /// 8×16 grid at 14 px is the reference the render core was tuned to;
    /// other sizes scale proportionally.
    pub fn cell_metrics(&self) -> (f32, f32) {
        let size = self.term_font_size.clamp(8, 32) as f32;
        (8.0 * size / 14.0, 16.0 * size / 14.0)
    }

    /// The cwd new panes spawn in: the configured default when it is
    /// absolute and inside the kernel FS root, else the desktop working
    /// directory (the sandbox rejects anything outside the root).
    pub fn spawn_cwd(&self, current_dir: &str, fs_root: &str) -> String {
        let default = self.default_cwd.trim();
        if default.is_empty() {
            return current_dir.to_string();
        }
        let path = Path::new(default);
        if path.is_absolute() && inside_root(default, fs_root) {
            default.to_string()
        } else {
            current_dir.to_string()
        }
    }
}

/// Prefix check tolerant of Windows case-insensitive paths and trailing
/// separators (`C:\code` is inside `c:\Code\`).
fn inside_root(path: &str, root: &str) -> bool {
    let normalize = |text: &str| {
        let text = text.replace('/', "\\").trim_end_matches('\\').to_string();
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text
        }
    };
    let path = normalize(path);
    let root = normalize(root);
    path == root || path.starts_with(&format!("{root}\\"))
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
