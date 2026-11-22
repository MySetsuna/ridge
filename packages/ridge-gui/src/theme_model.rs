//! Theme model (CHG-173): the tauri-era custom-theme contract — the color
//! key inventory (18 core keys in semantic groups plus the 16 ANSI keys),
//! hex color algebra and the pure mappings from a theme's colors onto egui
//! [`Visuals`] and the ridge-term palette. Built-in palettes are *derived
//! from what is actually applied* (egui dark/light + `Theme::default_dark`)
//! so a preview swatch can never drift from the live chrome.

use std::collections::BTreeMap;

use eframe::egui;
use ridge_term::render::backend::Theme;

/// Base chrome for a theme. Custom themes map their colors onto this base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    Light,
}

impl ThemeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeKind::Dark => "dark",
            ThemeKind::Light => "light",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "dark" => Some(ThemeKind::Dark),
            "light" => Some(ThemeKind::Light),
            _ => None,
        }
    }
}

/// A user-authored theme (the old `ThemeEntry` minus splash-loader and
/// background-image facets, which await the texture pipeline round).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomTheme {
    pub id: String,
    pub label: String,
    pub kind: ThemeKind,
    /// Color key → `#rrggbb` / `#rrggbbaa`. Absent keys keep the base.
    pub colors: BTreeMap<String, String>,
}

/// The active theme selector: one of the two built-ins or a custom id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    Dark,
    Light,
    Custom(String),
}

impl ThemeChoice {
    pub fn as_str(&self) -> &str {
        match self {
            ThemeChoice::Dark => "dark",
            ThemeChoice::Light => "light",
            ThemeChoice::Custom(id) => id,
        }
    }
    pub fn parse(text: &str) -> Self {
        match text {
            "dark" => ThemeChoice::Dark,
            "light" => ThemeChoice::Light,
            other => ThemeChoice::Custom(other.to_string()),
        }
    }
    pub fn custom_id(&self) -> Option<&str> {
        match self {
            ThemeChoice::Custom(id) => Some(id),
            _ => None,
        }
    }
}

/// The 18 core UI color keys, in editor display order by semantic group.
/// The six groups partition the set exactly (see `core_color_keys`).
pub const CORE_COLOR_GROUPS: &[(&str, &[&str])] = &[
    (
        "Surface",
        &["bg", "bg-raised", "surface", "surface-2", "glass"],
    ),
    (
        "Lines",
        &["border", "border-bright", "scrollbar", "scrollbar-hover"],
    ),
    ("Text", &["fg", "fg-muted"]),
    ("Accent", &["accent", "accent-glow"]),
    ("Terminal", &["term-bg", "tui-bg"]),
    ("Titlebar", &["title-proc", "title-sep", "title-cwd"]),
];

/// The 16 ANSI terminal color keys (advanced section).
pub const ANSI_COLOR_KEYS: &[&str] = &[
    "ansi-black",
    "ansi-red",
    "ansi-green",
    "ansi-yellow",
    "ansi-blue",
    "ansi-magenta",
    "ansi-cyan",
    "ansi-white",
    "ansi-brightBlack",
    "ansi-brightRed",
    "ansi-brightGreen",
    "ansi-brightYellow",
    "ansi-brightBlue",
    "ansi-brightMagenta",
    "ansi-brightCyan",
    "ansi-brightWhite",
];

/// Keys that carry alpha (the editor shows a slider beside the swatch).
pub const ALPHA_COLOR_KEYS: &[&str] = &[
    "glass",
    "border",
    "border-bright",
    "accent-glow",
    "scrollbar",
    "scrollbar-hover",
];

pub fn core_color_keys() -> Vec<&'static str> {
    CORE_COLOR_GROUPS
        .iter()
        .flat_map(|(_, keys)| keys.iter().copied())
        .collect()
}

/// Human-readable label for a color key (falls back to the key).
pub fn color_label(key: &str) -> &str {
    match key {
        "bg" => "Window bg",
        "bg-raised" => "Panel",
        "surface" => "Surface",
        "surface-2" => "Surface deep",
        "glass" => "Glass",
        "border" => "Border",
        "border-bright" => "Border bright",
        "scrollbar" => "Scrollbar",
        "scrollbar-hover" => "Scrollbar hover",
        "fg" => "Text",
        "fg-muted" => "Muted text",
        "accent" => "Accent",
        "accent-glow" => "Accent glow",
        "term-bg" => "Terminal bg",
        "tui-bg" => "TUI bg",
        "title-proc" => "Title proc",
        "title-sep" => "Title separator",
        "title-cwd" => "Title cwd",
        "ansi-black" => "ANSI black",
        "ansi-red" => "ANSI red",
        "ansi-green" => "ANSI green",
        "ansi-yellow" => "ANSI yellow",
        "ansi-blue" => "ANSI blue",
        "ansi-magenta" => "ANSI magenta",
        "ansi-cyan" => "ANSI cyan",
        "ansi-white" => "ANSI white",
        "ansi-brightBlack" => "ANSI bright black",
        "ansi-brightRed" => "ANSI bright red",
        "ansi-brightGreen" => "ANSI bright green",
        "ansi-brightYellow" => "ANSI bright yellow",
        "ansi-brightBlue" => "ANSI bright blue",
        "ansi-brightMagenta" => "ANSI bright magenta",
        "ansi-brightCyan" => "ANSI bright cyan",
        "ansi-brightWhite" => "ANSI bright white",
        other => other,
    }
}

// ── Hex color algebra (the old cssColor hex8/hex8WithAlpha seam) ──────────

/// Parse `#rgb`, `#rrggbb` or `#rrggbbaa` (leading `#` optional) as
/// straight RGBA bytes. Alpha defaults to opaque.
pub fn parse_hex8(value: &str) -> Option<[u8; 4]> {
    let text = value.trim().trim_start_matches('#');
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let pair = |i: usize| Some(digit(text.as_bytes()[i])? * 16 + digit(text.as_bytes()[i + 1])?);
    match text.len() {
        3 => Some([
            digit(text.as_bytes()[0])? * 17,
            digit(text.as_bytes()[1])? * 17,
            digit(text.as_bytes()[2])? * 17,
            0xff,
        ]),
        6 => Some([pair(0)?, pair(2)?, pair(4)?, 0xff]),
        8 => Some([pair(0)?, pair(2)?, pair(4)?, pair(6)?]),
        _ => None,
    }
}

/// Format bytes as `#rrggbb` (opaque) or `#rrggbbaa` (translucent).
pub fn format_hex8(color: [u8; 4]) -> String {
    if color[3] == 0xff {
        format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
    } else {
        format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            color[0], color[1], color[2], color[3]
        )
    }
}

/// Normalized 6-digit hex (`#rrggbb`) of a value; `#000000` on garbage.
pub fn hex6(value: &str) -> String {
    match parse_hex8(value) {
        Some(color) => format!(
            "#{:02x}{:02x}{:02x}",
            color[0], color[1], color[2]
        ),
        None => "#000000".to_string(),
    }
}

/// Alpha of a value in 0..=1 (1.0 when absent or opaque).
pub fn alpha_of(value: &str) -> f32 {
    match parse_hex8(value) {
        Some(color) => color[3] as f32 / 255.0,
        None => 1.0,
    }
}

/// Recombine a `#rrggbb` part with an alpha fraction (`hex8WithAlpha`).
pub fn with_alpha(hex: &str, alpha: f32) -> String {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    match parse_hex8(hex) {
        Some(color) => format_hex8([color[0], color[1], color[2], a]),
        None => hex.to_string(),
    }
}

fn color32(value: &str) -> Option<egui::Color32> {
    parse_hex8(value).map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
}

// ── Built-in palettes: derived from what is actually applied ─────────────

/// Pull our chrome keys out of an [`egui::Visuals`] so the built-in
/// previews show the real applied colors.
fn chrome_colors(visuals: &egui::Visuals) -> BTreeMap<String, String> {
    let hex = |c: egui::Color32| {
        let [r, g, b, a] = c.to_array();
        format_hex8([r, g, b, a])
    };
    let mut map = BTreeMap::new();
    map.insert("bg".into(), hex(visuals.window_fill));
    map.insert("bg-raised".into(), hex(visuals.panel_fill));
    map.insert("surface".into(), hex(visuals.widgets.noninteractive.bg_fill));
    map.insert("surface-2".into(), hex(visuals.widgets.inactive.bg_fill));
    map.insert("glass".into(), hex(visuals.faint_bg_color));
    map.insert("border".into(), hex(visuals.window_stroke.color));
    map.insert("border-bright".into(), hex(visuals.widgets.hovered.bg_stroke.color));
    map.insert("fg".into(), hex(visuals.override_text_color.unwrap_or(visuals.widgets.noninteractive.fg_stroke.color)));
    map.insert(
        "fg-muted".into(),
        hex(visuals
            .weak_text_color
            .unwrap_or(visuals.widgets.noninteractive.fg_stroke.color)),
    );
    map.insert("accent".into(), hex(visuals.selection.bg_fill));
    map.insert("accent-glow".into(), hex(visuals.selection.stroke.color));
    map.insert("scrollbar".into(), hex(visuals.extreme_bg_color));
    map.insert("scrollbar-hover".into(), hex(visuals.widgets.hovered.weak_bg_fill));
    map
}

/// Pull our terminal keys out of a ridge-term [`Theme`].
fn terminal_colors(theme: &Theme) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("term-bg".into(), format_hex8(theme.bg));
    map.insert("tui-bg".into(), format_hex8(theme.tui_bg));
    for (index, key) in ANSI_COLOR_KEYS.iter().enumerate() {
        map.insert((*key).to_string(), format_hex8(theme.palette[index]));
    }
    map
}

/// The Dark built-in: egui dark chrome + the ridge-term dark palette,
/// with title colors echoing accent/text (pending pane-header wiring).
pub fn default_dark_colors() -> BTreeMap<String, String> {
    let mut map = chrome_colors(&egui::Visuals::dark());
    map.extend(terminal_colors(&Theme::default_dark()));
    map.insert("title-proc".into(), "#36c26e".into());
    map.insert("title-sep".into(), map["border-bright"].clone());
    map.insert("title-cwd".into(), map["fg"].clone());
    map
}

/// The Light built-in: egui light chrome + the light terminal palette.
pub fn default_light_colors() -> BTreeMap<String, String> {
    let mut map = chrome_colors(&egui::Visuals::light());
    map.extend(terminal_colors(&light_terminal()));
    map.insert("title-proc".into(), "#1f7a3f".into());
    map.insert("title-sep".into(), map["border-bright"].clone());
    map.insert("title-cwd".into(), map["fg"].clone());
    map
}

/// The Dark built-in terminal palette: neutral like the chrome (CHG-201)
/// — the old green-black clashed with the UI surfaces.
pub fn dark_terminal() -> Theme {
    let mut theme = Theme::default_dark();
    theme.bg = [0x0d, 0x11, 0x17, 0xff];
    theme.fg = [0xd6, 0xd8, 0xdc, 0xff];
    theme.cursor_text_color = [0x0d, 0x11, 0x17, 0xff];
    theme.tui_bg = [0x0d, 0x11, 0x17, 0xff];
    theme
}

/// The Light terminal palette (was `Settings::terminal_theme`'s Light arm).
pub fn light_terminal() -> Theme {
    let mut theme = Theme::default_dark();
    theme.bg = [0xf2, 0xf2, 0xf2, 0xff];
    theme.fg = [0x1a, 0x1a, 0x1a, 0xff];
    theme.cursor_color = [0x33, 0x33, 0x33, 0xff];
    theme.cursor_text_color = [0xf2, 0xf2, 0xf2, 0xff];
    theme.tui_bg = [0xe8, 0xe8, 0xe8, 0xff];
    theme
}

/// Resolve a theme selection to its base kind and complete color map.
/// A dangling custom id falls back to the Dark built-in — never a blank
/// window.
pub fn resolve(
    choice: &ThemeChoice,
    customs: &[CustomTheme],
) -> (ThemeKind, BTreeMap<String, String>) {
    match choice {
        ThemeChoice::Dark => (ThemeKind::Dark, default_dark_colors()),
        ThemeChoice::Light => (ThemeKind::Light, default_light_colors()),
        ThemeChoice::Custom(id) => match customs.iter().find(|t| &t.id == id) {
            Some(theme) => (theme.kind, theme.colors.clone()),
            None => (ThemeKind::Dark, default_dark_colors()),
        },
    }
}

// ── Application: colors → egui Visuals + ridge-term Theme ────────────────

/// Build the egui visuals for a theme selection. Built-ins are exactly the
/// stock visuals (no drift); customs map their keys onto their base.
pub fn visuals_for(choice: &ThemeChoice, customs: &[CustomTheme]) -> egui::Visuals {
    if let ThemeChoice::Dark = choice {
        return egui::Visuals::dark();
    }
    if let ThemeChoice::Light = choice {
        return egui::Visuals::light();
    }
    let (kind, colors) = resolve(choice, customs);
    let mut visuals = match kind {
        ThemeKind::Dark => egui::Visuals::dark(),
        ThemeKind::Light => egui::Visuals::light(),
    };
    let get = |key: &str| colors.get(key).and_then(|v| color32(v));
    if let Some(c) = get("bg") {
        visuals.window_fill = c;
        visuals.extreme_bg_color = c;
    }
    if let Some(c) = get("bg-raised") {
        visuals.panel_fill = c;
    }
    if let Some(c) = get("surface") {
        visuals.widgets.noninteractive.bg_fill = c;
        visuals.widgets.inactive.bg_fill = c;
    }
    if let Some(c) = get("surface-2") {
        visuals.widgets.inactive.weak_bg_fill = c;
        visuals.code_bg_color = c;
    }
    if let Some(c) = get("glass") {
        visuals.faint_bg_color = c;
    }
    if let Some(c) = get("border") {
        visuals.window_stroke.color = c;
        visuals.widgets.noninteractive.bg_stroke.color = c;
        visuals.widgets.inactive.bg_stroke.color = c;
    }
    if let Some(c) = get("border-bright") {
        visuals.widgets.hovered.bg_stroke.color = c;
        visuals.widgets.active.bg_stroke.color = c;
    }
    if let Some(c) = get("fg") {
        visuals.override_text_color = Some(c);
        visuals.widgets.hovered.fg_stroke.color = c;
        visuals.widgets.active.fg_stroke.color = c;
    }
    if let Some(c) = get("fg-muted") {
        visuals.weak_text_color = Some(c);
        visuals.widgets.noninteractive.fg_stroke.color = c;
        visuals.widgets.inactive.fg_stroke.color = c;
    }
    if let Some(c) = get("accent") {
        visuals.selection.bg_fill = c;
        visuals.hyperlink_color = c;
        visuals.widgets.active.bg_fill = c;
        visuals.text_cursor.stroke.color = c;
    }
    if let Some(c) = get("accent-glow") {
        visuals.selection.stroke.color = c;
    }
    if let Some(c) = get("scrollbar") {
        visuals.extreme_bg_color = c;
    }
    if let Some(c) = get("scrollbar-hover") {
        visuals.widgets.hovered.weak_bg_fill = c;
    }
    visuals
}

/// Build the ridge-term palette for a theme selection. `term-bg`, `tui-bg`,
/// `fg`, `accent` (cursor) and the 16 ANSI keys feed the xterm-style
/// override seam (`Theme::apply_partial`).
pub fn terminal_theme_for(choice: &ThemeChoice, customs: &[CustomTheme]) -> Theme {
    match choice {
        ThemeChoice::Dark => dark_terminal(),
        ThemeChoice::Light => light_terminal(),
        ThemeChoice::Custom(_) => {
            let (kind, colors) = resolve(choice, customs);
            let mut theme = match kind {
                ThemeKind::Dark => dark_terminal(),
                ThemeKind::Light => light_terminal(),
            };
            let mut overrides = BTreeMap::new();
            for (ours, theirs) in [
                ("term-bg", "background"),
                ("fg", "foreground"),
                ("accent", "cursor"),
                ("tui-bg", "tuiBackground"),
            ] {
                if let Some(value) = colors.get(ours) {
                    overrides.insert(theirs.to_string(), value.clone());
                }
            }
            for key in ANSI_COLOR_KEYS {
                if let Some(value) = colors.get(*key) {
                    overrides.insert(key.trim_start_matches("ansi-").to_string(), value.clone());
                }
            }
            theme.apply_partial(|name| overrides.get(name).cloned());
            theme
        }
    }
}

// ── Theme cards (the settings grid model) ────────────────────────────────

/// The four-swatch preview strip of one theme card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePreview {
    pub bg: egui::Color32,
    pub surface: egui::Color32,
    pub accent: egui::Color32,
    pub fg: egui::Color32,
}

/// Extract the preview swatches from a color map.
pub fn preview_of(colors: &BTreeMap<String, String>) -> ThemePreview {
    let get = |key: &str, fallback: egui::Color32| {
        colors.get(key).and_then(|v| color32(v)).unwrap_or(fallback)
    };
    ThemePreview {
        bg: get("bg", egui::Color32::from_gray(0x14)),
        surface: get("surface", egui::Color32::from_gray(0x22)),
        accent: get("accent", egui::Color32::from_rgb(0x36, 0xc2, 0x6e)),
        fg: get("fg", egui::Color32::from_gray(0xd0)),
    }
}

/// One card in the settings theme grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeCard {
    pub id: String,
    pub label: String,
    pub custom: bool,
    pub selected: bool,
    pub preview: ThemePreview,
}

/// Built-ins first (Dark, Light), then customs in saved order.
pub fn theme_cards(choice: &ThemeChoice, customs: &[CustomTheme]) -> Vec<ThemeCard> {
    let preview = preview_of;
    let selected = |id: &str| choice.as_str() == id;
    let mut cards = vec![
        ThemeCard {
            id: "dark".into(),
            label: "Dark".into(),
            custom: false,
            selected: selected("dark"),
            preview: preview(&default_dark_colors()),
        },
        ThemeCard {
            id: "light".into(),
            label: "Light".into(),
            custom: false,
            selected: selected("light"),
            preview: preview(&default_light_colors()),
        },
    ];
    for theme in customs {
        cards.push(ThemeCard {
            id: theme.id.clone(),
            label: theme.label.clone(),
            custom: true,
            selected: selected(&theme.id),
            preview: preview(&theme.colors),
        });
    }
    cards
}

// ── The custom-theme editor form ─────────────────────────────────────────

/// Editor form state. `colors` holds only keys the user's theme sets;
/// "based on" seeding fills it from a base palette.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeForm {
    pub label: String,
    pub kind: ThemeKind,
    pub colors: BTreeMap<String, String>,
}

impl Default for ThemeKind {
    fn default() -> Self {
        ThemeKind::Dark
    }
}

/// Seed a fresh form from a base palette (label kept from `label`).
pub fn seed_form(label: &str, kind: ThemeKind, base: &BTreeMap<String, String>) -> ThemeForm {
    ThemeForm {
        label: label.to_string(),
        kind,
        colors: base.clone(),
    }
}

pub fn form_valid(form: &ThemeForm) -> bool {
    !form.label.trim().is_empty()
}

/// Assemble the stored theme. The caller supplies the stable id (kept on
/// edit, fresh on create).
pub fn form_to_theme(form: &ThemeForm, id: &str) -> CustomTheme {
    CustomTheme {
        id: id.to_string(),
        label: form.label.trim().to_string(),
        kind: form.kind,
        colors: form.colors.clone(),
    }
}

/// Live preview of the form: the same four swatches a card shows. A form
/// with no colors yet previews its base.
pub fn form_preview(form: &ThemeForm) -> ThemePreview {
    if form.colors.is_empty() {
        return preview_of(&match form.kind {
            ThemeKind::Dark => default_dark_colors(),
            ThemeKind::Light => default_light_colors(),
        });
    }
    preview_of(&form.colors)
}
