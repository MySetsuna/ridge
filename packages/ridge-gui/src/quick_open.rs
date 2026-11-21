//! Quick open (CHG-170): the tauri-era Cmd+P fuzzy file finder —
//! subsequence matching, case-insensitive, ranked by compactness then
//! first-match position; the modal keyboard loop lives with the app.

use eframe::egui;

/// Rank candidates for `query`: matching indices best-first. An empty
/// query lists everything in original order. Matching is a case-
/// insensitive subsequence; ties break on match span, then first hit.
pub fn fuzzy_filter(query: &str, candidates: &[String]) -> Vec<usize> {
    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if query.is_empty() {
        return (0..candidates.len()).collect();
    }
    let mut scored: Vec<(usize, usize, usize)> = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let chars: Vec<char> = candidate.chars().flat_map(char::to_lowercase).collect();
        let mut hit = Vec::with_capacity(query.len());
        let mut cursor = 0usize;
        let mut matched = true;
        for wanted in &query {
            match chars[cursor..].iter().position(|ch| ch == wanted) {
                Some(offset) => {
                    cursor += offset;
                    hit.push(cursor);
                    cursor += 1;
                }
                None => {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            let span = hit.last().copied().unwrap_or(0) - hit.first().copied().unwrap_or(0);
            scored.push((span, hit.first().copied().unwrap_or(0), index));
        }
    }
    scored.sort();
    scored.into_iter().map(|(_, _, index)| index).collect()
}

/// The modal's state.
#[derive(Default)]
pub struct QuickOpenState {
    pub query: String,
    pub cursor: usize,
    pub candidates: Vec<String>,
}

impl QuickOpenState {
    pub fn open_with(&mut self, candidates: Vec<String>) {
        self.candidates = candidates;
        self.query.clear();
        self.cursor = 0;
    }

    /// Keyboard loop: returns the chosen candidate on Enter.
    pub fn handle_keys(&mut self, ui: &mut egui::Ui, matches: &[usize]) -> Option<String> {
        let mut chosen = None;
        for event in ui.input(|input| input.events.clone()) {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                match key {
                    egui::Key::ArrowDown if modifiers.is_none() => {
                        self.cursor = self.cursor.saturating_add(1);
                    }
                    egui::Key::ArrowUp if modifiers.is_none() => {
                        self.cursor = self.cursor.saturating_sub(1);
                    }
                    egui::Key::Enter => {
                        if let Some(index) = matches.get(self.cursor.min(matches.len().saturating_sub(1)))
                        {
                            chosen = self.candidates.get(*index).cloned();
                        }
                    }
                    _ => {}
                }
            }
        }
        chosen
    }
}

/// Draw the quick-open modal; returns the chosen file path.
pub fn draw(ui: &mut egui::Ui, state: &mut QuickOpenState) -> Option<String> {
    let mut chosen = None;
    let matches = fuzzy_filter(&state.query, &state.candidates);
    egui::Window::new(crate::i18n::t("quick.title"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
        .show(ui.ctx(), |ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .desired_width(360.0)
                    .hint_text(crate::i18n::t("quick.hint")),
            );
            response.request_focus();
            if let Some(path) = state.handle_keys(ui, &matches) {
                chosen = Some(path);
            }
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for (rank, index) in matches.iter().take(60).enumerate() {
                    let selected = rank == state.cursor.min(matches.len().saturating_sub(1));
                    // CHG-185: hover rows + accent selection strip.
                    let (rect, response) = crate::ui_kit::hover_row(ui);
                    if selected {
                        ui.painter().rect_filled(
                            rect,
                            crate::ui_kit::RADIUS_SM,
                            ui.visuals().selection.bg_fill.gamma_multiply(0.35),
                        );
                    }
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.horizontal(|ui| {
                            let mut text =
                                egui::RichText::new(&state.candidates[*index])
                                    .size(crate::ui_kit::TEXT_SM);
                            if selected {
                                text = text.strong();
                            }
                            ui.add(egui::Label::new(text).selectable(false));
                        });
                    });
                    if response.clicked() {
                        chosen = Some(state.candidates[*index].clone());
                    }
                }
            });
            // Key hints (glyph-only, language-neutral).
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("↑ ↓")
                        .size(crate::ui_kit::TEXT_XS)
                        .weak(),
                );
                ui.label(
                    egui::RichText::new("⏎")
                        .size(crate::ui_kit::TEXT_XS)
                        .weak(),
                );
                ui.label(
                    egui::RichText::new("esc")
                        .size(crate::ui_kit::TEXT_XS)
                        .weak(),
                );
            });
        });
    chosen
}
