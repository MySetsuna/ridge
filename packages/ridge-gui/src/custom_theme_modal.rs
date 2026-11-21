//! Custom theme editor (CHG-173): the tauri-era CustomThemeModal — name,
//! dark/light base, "based on" seeding, the 18 core color keys in semantic
//! groups, the collapsible ANSI section, alpha sliders on the rgba keys and
//! a live preview (window title strip + terminal block with the full ANSI
//! swatch grid). Saving upserts into the settings catalog and activates the
//! theme. Editing keeps every key materialized (missing keys seeded from
//! the base), so a hex field can never lose its value mid-keystroke.

use std::collections::BTreeMap;

use eframe::egui;

use crate::settings::{Settings, ThemeChoice, ThemeKind};
use crate::theme_model::{
    alpha_of, color_label, form_to_theme, form_valid, hex6, parse_hex8, seed_form, with_alpha,
    ANSI_COLOR_KEYS, CORE_COLOR_GROUPS,
};

/// Cataloged color name with the English map as fallback.
fn color_name(key: &str) -> String {
    let catalog_key = format!("color.{key}");
    let translated = crate::i18n::t(&catalog_key);
    if translated == catalog_key {
        color_label(key).to_string()
    } else {
        translated.to_string()
    }
}

pub struct CustomThemeModal {
    pub open: bool,
    /// `Some(id)` = edit existing, `None` = create new.
    editing: Option<String>,
    form: crate::theme_model::ThemeForm,
    /// Per-key hex text buffers so half-typed values survive a frame.
    drafts: BTreeMap<String, String>,
    show_ansi: bool,
    error: Option<String>,
}

impl Default for CustomThemeModal {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomThemeModal {
    pub fn new() -> Self {
        Self {
            open: false,
            editing: None,
            form: Default::default(),
            drafts: BTreeMap::new(),
            show_ansi: false,
            error: None,
        }
    }

    /// Open the editor to create a theme seeded from the active one.
    pub fn open_new(&mut self, settings: &Settings) {
        let (kind, base) = crate::theme_model::resolve(&settings.theme, &settings.custom_themes);
        self.editing = None;
        self.form = seed_form("", kind, &base);
        self.drafts.clear();
        self.error = None;
        self.open = true;
    }

    /// Open the editor on an existing custom theme.
    pub fn open_edit(&mut self, settings: &Settings, id: &str) {
        let Some(theme) = settings.custom_themes.iter().find(|t| t.id == id) else {
            return;
        };
        let mut base = match theme.kind {
            ThemeKind::Dark => crate::theme_model::default_dark_colors(),
            ThemeKind::Light => crate::theme_model::default_light_colors(),
        };
        for (key, value) in &theme.colors {
            base.insert(key.clone(), value.clone());
        }
        self.editing = Some(id.to_string());
        self.form = seed_form(&theme.label, theme.kind, &base);
        self.drafts.clear();
        self.error = None;
        self.open = true;
    }

    /// Draw the modal. Returns `true` when the theme catalog changed
    /// (save or delete) so the caller can persist and re-apply.
    pub fn draw(&mut self, ctx: &egui::Context, settings: &mut Settings) -> bool {
        if self.open && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return false;
        }
        let mut changed = false;
        let mut save = false;
        let mut cancel = false;
        let mut delete = false;
        let title = if self.editing.is_some() {
            crate::i18n::t("theme.edit_title")
        } else {
            crate::i18n::t("theme.new_title")
        };
        let mut open = self.open;
        crate::ui_kit::dim_backdrop(ctx, egui::Id::new("custom-theme-backdrop"));
        egui::Window::new(title)
            .id(egui::Id::new("custom-theme-modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([760.0, 560.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let can_save = form_valid(&self.form);
                ui.horizontal(|ui| {
                    if can_save
                        && crate::ui_kit::primary_button(ui, crate::i18n::t("common.save")).clicked()
                    {
                        save = true;
                    }
                    if ui.button(crate::i18n::t("common.cancel")).clicked() {
                        cancel = true;
                    }
                    if self.editing.is_some()
                        && ui.button(crate::i18n::t("theme.delete")).clicked()
                    {
                        delete = true;
                    }
                });
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::LIGHT_RED, error.clone());
                }
                ui.separator();
                ui.columns(2, |columns| {
                    self.draw_form(&mut columns[0]);
                    self.draw_preview(&mut columns[1]);
                });
            });
        self.open = open;
        if save {
            changed = self.commit(settings);
        }
        if delete {
            self.remove(settings);
            changed = true;
        }
        if cancel {
            self.open = false;
        }
        changed
    }

    /// Upsert the form into the catalog and activate it.
    fn commit(&mut self, settings: &mut Settings) -> bool {
        if !form_valid(&self.form) {
            self.error = Some(crate::i18n::t("theme.name_required").to_string());
            return false;
        }
        let id = match &self.editing {
            Some(id) => id.clone(),
            None => {
                let mut index = settings.custom_themes.len() + 1;
                let mut id = format!("custom-{index}");
                while settings.custom_themes.iter().any(|t| t.id == id) {
                    index += 1;
                    id = format!("custom-{index}");
                }
                id
            }
        };
        let theme = form_to_theme(&self.form, &id);
        if let Some(slot) = settings.custom_themes.iter_mut().find(|t| t.id == id) {
            *slot = theme;
        } else {
            settings.custom_themes.push(theme);
        }
        settings.theme = ThemeChoice::Custom(id);
        self.error = None;
        self.open = false;
        true
    }

    /// Delete the edited theme; fall back to Dark when it was active.
    fn remove(&mut self, settings: &mut Settings) {
        if let Some(id) = self.editing.clone() {
            settings.custom_themes.retain(|t| t.id != id);
            if settings.theme.custom_id() == Some(id.as_str()) {
                settings.theme = ThemeChoice::Dark;
            }
        }
        self.open = false;
    }

    fn draw_form(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(crate::i18n::t("theme.name"));
            ui.add(
                egui::TextEdit::singleline(&mut self.form.label)
                    .desired_width(220.0)
                    .hint_text(crate::i18n::t("theme.name_hint")),
            );
            ui.add_space(6.0);
            ui.label(crate::i18n::t("theme.base"));
            ui.horizontal(|ui| {
                for (label, kind) in [
                    (crate::i18n::t("theme.dark"), ThemeKind::Dark),
                    (crate::i18n::t("theme.light"), ThemeKind::Light),
                ] {
                    let selected = self.form.kind == kind;
                    if ui.selectable_label(selected, label).clicked() {
                        self.form.kind = kind;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(crate::i18n::t("theme.based_on"));
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::t("theme.dark")).clicked() {
                    self.reseed(ThemeKind::Dark, &crate::theme_model::default_dark_colors());
                }
                if ui.button(crate::i18n::t("theme.light")).clicked() {
                    self.reseed(ThemeKind::Light, &crate::theme_model::default_light_colors());
                }
            });
            ui.add_space(10.0);
            for (group, keys) in CORE_COLOR_GROUPS {
                ui.label(
                    egui::RichText::new(crate::i18n::t(&format!(
                        "grp.{}",
                        group.to_ascii_lowercase()
                    )))
                    .strong()
                    .size(12.0),
                );
                for key in *keys {
                    self.color_row(ui, key);
                }
                ui.add_space(8.0);
            }
            if ui
                .selectable_label(
                    self.show_ansi,
                    format!(
                        "{} {}",
                        if self.show_ansi { "▾" } else { "▸" },
                        crate::i18n::t("theme.ansi")
                    ),
                )
                .clicked()
            {
                self.show_ansi = !self.show_ansi;
            }
            if self.show_ansi {
                for key in ANSI_COLOR_KEYS {
                    self.color_row(ui, key);
                }
            }
        });
    }

    fn reseed(&mut self, kind: ThemeKind, base: &BTreeMap<String, String>) {
        let label = self.form.label.clone();
        self.form = seed_form(&label, kind, base);
        self.drafts.clear();
    }

    fn color_row(&mut self, ui: &mut egui::Ui, key: &str) {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(color_name(key)).selectable(false));
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    // Color picker button (rgba for the alpha keys).
                    let mut rgba = self.rgba_of(key);
                    if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                        let value = crate::theme_model::format_hex8([
                            (rgba[0] * 255.0).round() as u8,
                            (rgba[1] * 255.0).round() as u8,
                            (rgba[2] * 255.0).round() as u8,
                            (rgba[3] * 255.0).round() as u8,
                        ]);
                        self.set_color(key, &value);
                        self.drafts.insert(key.to_string(), value);
                    }
                    if crate::theme_model::ALPHA_COLOR_KEYS.contains(&key) {
                        let mut alpha = alpha_of(self.value(key).as_str());
                        if ui
                            .add(egui::Slider::new(&mut alpha, 0.0..=1.0).show_value(false))
                            .changed()
                        {
                            let value = with_alpha(&hex6(&self.value(key)), alpha);
                            self.set_color(key, &value);
                            self.drafts.insert(key.to_string(), value);
                        }
                    }
                    // Hex field with draft buffering (half-typed values
                    // must not clobber the stored color).
                    let fallback = self.value(key);
                    let draft = self.drafts.entry(key.to_string()).or_insert(fallback);
                    let response = ui.add(
                        egui::TextEdit::singleline(draft)
                            .desired_width(86.0)
                            .font(egui::TextStyle::Small),
                    );
                    if response.changed() {
                        if let Some(parsed) = parse_hex8(draft) {
                            self.form.colors.insert(
                                key.to_string(),
                                crate::theme_model::format_hex8(parsed),
                            );
                        }
                    }
                },
            );
        });
    }

    fn value(&self, key: &str) -> String {
        self.form
            .colors
            .get(key)
            .cloned()
            .unwrap_or_else(|| "#000000".to_string())
    }

    fn rgba_of(&self, key: &str) -> [f32; 4] {
        parse_hex8(&self.value(key))
            .map(|c| {
                [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ]
            })
            .unwrap_or([0.0, 0.0, 0.0, 1.0])
    }

    fn set_color(&mut self, key: &str, value: &str) {
        self.form.colors.insert(key.to_string(), value.to_string());
    }

    fn draw_preview(&self, ui: &mut egui::Ui) {
        let color = |key: &str, fallback: egui::Color32| {
            parse_hex8(&self.form.colors.get(key).cloned().unwrap_or_default())
                .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
                .unwrap_or(fallback)
        };
        let bg = color("bg", egui::Color32::from_gray(0x16));
        let term_bg = color("term-bg", egui::Color32::from_gray(0x0a));
        let fg = color("fg", egui::Color32::from_gray(0xd0));
        ui.label(egui::RichText::new(crate::i18n::t("theme.preview")).strong().size(12.0));
        ui.add_space(4.0);
        let frame = egui::Frame::new()
            .fill(bg)
            .stroke(egui::Stroke::new(1.0, color("border", egui::Color32::from_gray(0x40))))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(10));
        frame.show(ui, |ui| {
            // Window title strip: the title-proc / title-sep / title-cwd
            // colors land here (the pane-header wiring is a later round).
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("ridge")
                        .color(color("title-proc", fg))
                        .size(11.0),
                );
                ui.label(
                    egui::RichText::new("·")
                        .color(color("title-sep", fg))
                        .size(11.0),
                );
                ui.label(
                    egui::RichText::new("C:\\code\\wind")
                        .color(color("title-cwd", fg))
                        .size(11.0),
                );
            });
            ui.add_space(4.0);
            let term_frame = egui::Frame::new()
                .fill(term_bg)
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(8));
            term_frame.show(ui, |ui| {
                ui.label(
                    egui::RichText::new("$ echo hello")
                        .color(fg)
                        .monospace()
                        .size(11.0),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("█")
                            .color(color("accent", egui::Color32::from_rgb(0x36, 0xc2, 0x6e)))
                            .size(11.0),
                    );
                });
                ui.add_space(6.0);
                // The full ANSI palette as a 4×4 swatch grid.
                let swatch = |ui: &mut egui::Ui, key: &str| {
                    let fallback = egui::Color32::from_gray(0x20);
                    let fill = self
                        .form
                        .colors
                        .get(key)
                        .and_then(|v| parse_hex8(v))
                        .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
                        .unwrap_or(fallback);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(22.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, fill);
                };
                for row in ANSI_COLOR_KEYS.chunks(4) {
                    ui.horizontal(|ui| {
                        for key in row {
                            swatch(ui, key);
                            ui.add_space(3.0);
                        }
                    });
                    ui.add_space(3.0);
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (key, fallback) in [
                    ("bg", egui::Color32::from_gray(0x16)),
                    ("surface", egui::Color32::from_gray(0x22)),
                    ("accent", egui::Color32::from_rgb(0x36, 0xc2, 0x6e)),
                    ("fg", egui::Color32::from_gray(0xd0)),
                ] {
                    let fill = self
                        .form
                        .colors
                        .get(key)
                        .and_then(|v| parse_hex8(v))
                        .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
                        .unwrap_or(fallback);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 18.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, fill);
                    ui.add_space(4.0);
                }
            });
        });
    }
}
