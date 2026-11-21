//! Settings center (CHG-173): the tauri-era SettingsPanel modal — left
//! section nav (appearance / font / terminal), right form. The theme grid
//! (preview-swatch cards, in-use badge, custom edit/delete, new-theme card)
//! drives the CustomThemeModal; the font sliders and the default cwd field
//! edit the versioned settings live. Returns `true` whenever it mutated
//! settings so the app can persist and re-apply. Sections whose backing
//! rounds haven't landed (shell override, IME, remote, agents, debug) are
//! deliberately absent — no dead controls.

use eframe::egui;

use crate::custom_theme_modal::CustomThemeModal;
use crate::settings::{Settings, ThemeChoice};
use crate::theme_model::{theme_cards, ThemeCard};

const SECTIONS: &[(Section, &str)] = &[
    (Section::Appearance, "settings.sec_appearance"),
    (Section::Language, "settings.sec_language"),
    (Section::Font, "settings.sec_font"),
    (Section::Terminal, "settings.sec_terminal"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Language,
    Font,
    Terminal,
}

pub struct SettingsPanel {
    pub open: bool,
    section: Section,
    modal: CustomThemeModal,
    confirm_delete: Option<String>,
}

impl Default for SettingsPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsPanel {
    pub fn new() -> Self {
        Self {
            open: false,
            section: Section::Appearance,
            modal: CustomThemeModal::new(),
            confirm_delete: None,
        }
    }

    /// Draw the center. Returns `true` when settings mutated this frame.
    pub fn draw(&mut self, ctx: &egui::Context, settings: &mut Settings) -> bool {
        let mut changed = false;
        // ESC closes the center, but only when the theme editor isn't the
        // frontmost surface.
        if self.open
            && !self.modal.open
            && ctx.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.open = false;
        }
        if self.open {
            let mut open = self.open;
            egui::Window::new(crate::i18n::t("settings.title"))
                .id(egui::Id::new("settings-center"))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_size([860.0, 560.0])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.columns(2, |columns| {
                        self.draw_nav(&mut columns[0]);
                        egui::ScrollArea::vertical().show(&mut columns[1], |ui| {
                            changed |= self.draw_form(ui, settings);
                        });
                    });
                });
            self.open = open;
        }
        if self.modal.open {
            changed |= self.modal.draw(ctx, settings);
        }
        changed
    }

    fn draw_nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(crate::i18n::t("settings.title")).strong().size(13.0));
        ui.add_space(8.0);
        for (section, label) in SECTIONS {
            let selected = self.section == *section;
            // CHG-185: hover rows + accent left-bar activation.
            let (rect, response) = crate::ui_kit::hover_row(ui);
            if selected {
                let bar = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.min.y),
                    egui::pos2(rect.min.x + 3.0, rect.max.y),
                );
                ui.painter().rect_filled(bar, 0.0, ui.visuals().selection.bg_fill);
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(crate::ui_kit::GAP_MD);
                    ui.label(
                        egui::RichText::new(crate::i18n::t(label))
                            .size(crate::ui_kit::TEXT_SM)
                            .color(if selected {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().widgets.noninteractive.fg_stroke.color
                            }),
                    );
                });
            });
            if response.clicked() {
                self.section = *section;
            }
        }
    }

    fn draw_form(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;
        let title = SECTIONS
            .iter()
            .find(|(section, _)| *section == self.section)
            .map(|(_, label)| crate::i18n::t(label))
            .unwrap_or_else(|| crate::i18n::t("settings.title"));
        ui.label(egui::RichText::new(title).strong().size(13.0));
        ui.add_space(8.0);
        match self.section {
            Section::Appearance => changed |= self.draw_appearance(ui, settings),
            Section::Language => changed |= self.draw_language(ui, settings),
            Section::Font => changed |= self.draw_font(ui, settings),
            Section::Terminal => changed |= self.draw_terminal(ui, settings),
        }
        changed
    }

    // ── Language: the tauri-era LangSwitch ───────────────────────────────

    fn draw_language(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;
        ui.label(crate::i18n::t("settings.lang_title"));
        ui.small(crate::i18n::t("settings.lang_desc"));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (label, locale) in [
                ("settings.lang_zh", crate::i18n::Locale::Zh),
                ("settings.lang_en", crate::i18n::Locale::En),
            ] {
                let selected = crate::i18n::locale() == locale;
                if ui.selectable_label(selected, crate::i18n::t(label)).clicked() {
                    crate::i18n::set_locale(locale);
                    settings.lang = locale.as_str().to_string();
                    changed = true;
                }
            }
        });
        changed
    }

    // ── Appearance: the theme card grid ──────────────────────────────────

    fn draw_appearance(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;
        ui.label(crate::i18n::t("settings.theme_title"));
        ui.small(crate::i18n::t("settings.theme_desc"));
        ui.add_space(6.0);
        let cards = theme_cards(&settings.theme, &settings.custom_themes);
        let mut edit_request: Option<String> = None;
        let mut delete_request: Option<String> = None;
        for pair in cards.chunks(2) {
            ui.horizontal(|ui| {
                for card in pair {
                    if self.draw_card(ui, card, &mut edit_request, &mut delete_request) {
                        settings.theme = ThemeChoice::parse(&card.id);
                        changed = true;
                    }
                }
            });
            ui.add_space(6.0);
        }
        // The "new theme" card (the old dashed ＋ card).
        let new_card = ui.add(
            egui::Label::new(
                egui::RichText::new(format!("＋ {}", crate::i18n::t("settings.new_theme")))
                    .size(12.0)
                    .color(ui.visuals().hyperlink_color),
            )
            .sense(egui::Sense::click()),
        );
        if new_card.clicked() {
            self.modal.open_new(settings);
        }
        if let Some(id) = delete_request {
            self.confirm_delete = Some(id);
        }
        if let Some(id) = edit_request {
            self.confirm_delete = None;
            self.modal.open_edit(settings, &id);
        }
        // Inline delete confirmation (the old confirm() dialog seam).
        if let Some(id) = self.confirm_delete.clone() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t_fmt(
                    "settings.delete_confirm_fmt",
                    &[("name", &id)],
                ));
                if ui.button(crate::i18n::t("common.delete")).clicked() {
                    settings.custom_themes.retain(|t| t.id != id);
                    if settings.theme.custom_id() == Some(id.as_str()) {
                        settings.theme = ThemeChoice::Dark;
                    }
                    self.confirm_delete = None;
                    changed = true;
                }
                if ui.button(crate::i18n::t("common.cancel")).clicked() {
                    self.confirm_delete = None;
                }
            });
        }
        changed
    }

    /// One theme card. Returns `true` when the card was clicked (apply).
    /// CHG-184: hover reveals the custom-edit affordances and a bright
    /// stroke — the old group-hover language.
    fn draw_card(
        &self,
        ui: &mut egui::Ui,
        card: &ThemeCard,
        edit_request: &mut Option<String>,
        delete_request: &mut Option<String>,
    ) -> bool {
        let mut applied = false;
        let stroke = if card.selected {
            egui::Stroke::new(1.5, ui.visuals().selection.bg_fill)
        } else {
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color)
        };
        let shown = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .stroke(stroke)
            .corner_radius(crate::ui_kit::RADIUS)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(150.0);
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(140.0, 56.0), egui::Sense::click());
                if response.clicked() {
                    applied = true;
                }
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 3.0, card.preview.bg);
                let surface = egui::Rect::from_min_max(
                    rect.min,
                    egui::pos2(rect.min.x + rect.width() * 0.62, rect.max.y),
                );
                painter.rect_filled(surface, 0.0, card.preview.surface);
                let right = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x + rect.width() * 0.66, rect.min.y + 10.0),
                    egui::pos2(rect.max.x - 6.0, rect.min.y + 16.0),
                );
                painter.rect_filled(right, 3.0, card.preview.accent);
                let muted = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x + rect.width() * 0.66, rect.min.y + 22.0),
                    egui::pos2(rect.max.x - 22.0, rect.min.y + 28.0),
                );
                painter.rect_filled(muted, 3.0, card.preview.fg);
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&card.label).size(crate::ui_kit::TEXT_SM));
                    if card.selected {
                        ui.label(
                            egui::RichText::new(crate::i18n::t("settings.in_use"))
                                .size(crate::ui_kit::TEXT_XS)
                                .strong()
                                .color(ui.visuals().selection.bg_fill),
                        );
                    }
                });
            });
        let hover = ui
            .interact(
                shown.response.rect,
                ui.id().with(("theme-card-hover", card.id.clone())),
                egui::Sense::hover(),
            )
            .hovered();
        if hover && !card.selected {
            ui.painter().rect_stroke(
                shown.response.rect,
                crate::ui_kit::RADIUS,
                egui::Stroke::new(1.0, ui.visuals().widgets.hovered.bg_stroke.color),
                egui::StrokeKind::Inside,
            );
        }
        if card.custom && hover {
            // Hover-reveal edit/delete (the old group-hover corner).
            let rect = shown.response.rect;
            let corner = egui::Rect::from_min_max(
                egui::pos2(rect.max.x - 46.0, rect.min.y + 4.0),
                egui::pos2(rect.max.x - 4.0, rect.min.y + 26.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                ui.horizontal(|ui| {
                    if crate::ui_kit::icon_button_sized(
                        ui,
                        crate::ui_kit::Icon::Edit,
                        crate::i18n::t("theme.edit_title"),
                        18.0,
                    )
                    .clicked()
                    {
                        *edit_request = Some(card.id.clone());
                    }
                    if crate::ui_kit::icon_button_sized(
                        ui,
                        crate::ui_kit::Icon::Trash,
                        crate::i18n::t("theme.delete"),
                        18.0,
                    )
                    .clicked()
                    {
                        *delete_request = Some(card.id.clone());
                    }
                });
            });
        }
        applied
    }

    // ── Font ─────────────────────────────────────────────────────────────

    fn draw_font(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;
        ui.label(crate::i18n::t("settings.term_font_size"));
        ui.small(crate::i18n::t("settings.term_font_size_desc"));
        ui.horizontal(|ui| {
            let mut size = settings.term_font_size as f32;
            if ui
                .add(egui::Slider::new(&mut size, 8.0..=32.0).show_value(false))
                .changed()
            {
                settings.term_font_size = size.round() as u16;
                changed = true;
            }
            ui.label(format!("{} px", settings.term_font_size));
        });
        ui.add_space(12.0);
        ui.label(crate::i18n::t("settings.editor_font_size"));
        ui.horizontal(|ui| {
            let mut size = settings.editor_font_size as f32;
            if ui
                .add(egui::Slider::new(&mut size, 8.0..=32.0).show_value(false))
                .changed()
            {
                settings.editor_font_size = size.round() as u16;
                changed = true;
            }
            ui.label(format!("{} px", settings.editor_font_size));
        });
        ui.add_space(12.0);
        ui.label(crate::i18n::t("settings.scrollback"));
        ui.small(crate::i18n::t("settings.scrollback_desc"));
        ui.horizontal(|ui| {
            let mut lines = settings.scrollback_lines as f32;
            if ui
                .add(
                    egui::Slider::new(&mut lines, 100.0..=10_000.0)
                        .step_by(100.0)
                        .show_value(false),
                )
                .changed()
            {
                settings.scrollback_lines = lines.round() as u32;
                changed = true;
            }
            ui.label(format!(
                "{} {}",
                settings.scrollback_lines,
                crate::i18n::t("settings.lines")
            ));
        });
        changed
    }

    // ── Terminal ─────────────────────────────────────────────────────────

    fn draw_terminal(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;
        ui.label(crate::i18n::t("settings.default_cwd"));
        ui.small(crate::i18n::t("settings.default_cwd_desc"));
        ui.small(crate::i18n::t("settings.default_cwd_note"));
        if ui
            .add(
                egui::TextEdit::singleline(&mut settings.default_cwd)
                    .desired_width(320.0)
                    .hint_text("C:\\code\\wind"),
            )
            .changed()
        {
            changed = true;
        }
        changed
    }
}
