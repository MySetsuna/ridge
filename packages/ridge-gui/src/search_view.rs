//! Global search panel (CHG-175): the tauri-era SearchSidebar — query and
//! replace boxes, case / regex / whole-word toggles, include / exclude
//! globs with invalid-glob decoration (the old red-ring field), text and
//! filename modes, results grouped by file with line previews, per-file
//! replace checkboxes and a ReplaceStats echo. Clicking a hit returns its
//! file for the caller to open in the editor.

use std::collections::BTreeSet;

use eframe::egui;

use ridge_core::fs::search::{InvalidGlob, ReplaceStats, SearchResult};

use crate::search_service::{split_globs, SearchOutcome, SearchQuery, SearchService};

/// One file's hits in a grouped result list.
#[derive(Clone, Debug)]
pub struct FileGroup {
    pub file: String,
    pub hits: Vec<SearchResult>,
}

/// Results grouped by file (groups sorted by file path; hits in line
/// order within a group) — stable regardless of engine return order.
pub fn group_results(results: &[SearchResult]) -> Vec<FileGroup> {
    let mut groups: Vec<FileGroup> = Vec::new();
    for hit in results {
        match groups.iter_mut().find(|group| group.file == hit.file) {
            Some(group) => group.hits.push(hit.clone()),
            None => groups.push(FileGroup {
                file: hit.file.clone(),
                hits: vec![hit.clone()],
            }),
        }
    }
    for group in &mut groups {
        group.hits.sort_by_key(|hit| (hit.line, hit.column));
    }
    groups.sort_by(|a, b| a.file.cmp(&b.file));
    groups
}

#[derive(Default)]
pub struct SearchViewState {
    pub query: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub whole_word: bool,
    pub include: String,
    pub exclude: String,
    pub filename_mode: bool,
    pub results: Vec<SearchResult>,
    pub bad_globs: Vec<InvalidGlob>,
    pub filenames: Vec<String>,
    pub replace_stats: Option<ReplaceStats>,
    pub checked: BTreeSet<String>,
    pub status: Option<String>,
    pub busy: bool,
}

impl SearchViewState {
    /// The current option set as a service query.
    pub fn query(&self) -> SearchQuery {
        SearchQuery {
            query: self.query.clone(),
            case_sensitive: self.case_sensitive,
            use_regex: self.use_regex,
            whole_word: self.whole_word,
            max_results: Some(500),
            include_globs: split_globs(&self.include),
            exclude_globs: split_globs(&self.exclude),
        }
    }

    /// Fold one service outcome back into the view state.
    pub fn ingest(&mut self, outcome: SearchOutcome) {
        self.busy = false;
        match outcome {
            SearchOutcome::Text { results, bad_globs } => {
                self.status = Some(crate::i18n::t_fmt(
                    "search.matches_fmt",
                    &[("count", &results.len().to_string())],
                ));
                self.results = results;
                self.bad_globs = bad_globs;
            }
            SearchOutcome::Filenames(filenames) => {
                self.status = Some(crate::i18n::t_fmt(
                    "search.files_fmt",
                    &[("count", &filenames.len().to_string())],
                ));
                self.filenames = filenames;
            }
            SearchOutcome::Replaced(stats) => {
                self.status = Some(crate::i18n::t_fmt(
                    "search.replaced_fmt",
                    &[
                        ("replacements", &stats.replacements.to_string()),
                        ("files", &stats.files_modified.to_string()),
                    ],
                ));
                self.replace_stats = Some(stats);
            }
            SearchOutcome::Failed(error) => {
                self.status = Some(error);
            }
        }
    }

    fn has_bad_glob(&self, field: &str) -> bool {
        self.bad_globs.iter().any(|glob| glob.field == field)
    }
}

/// Draw the panel body. Returns the file paths the user clicked (the
/// caller opens them in the editor).
pub fn draw(
    ui: &mut egui::Ui,
    state: &mut SearchViewState,
    service: &mut SearchService,
    root: &str,
) -> Vec<String> {
    let mut opened = Vec::new();
    let mut submit = false;
    let mut run_replace = false;
    ui.heading(crate::i18n::t("search.title"));
    // Mode: text vs filename (the old searchType tabs).
    ui.horizontal(|ui| {
        if ui
            .selectable_label(!state.filename_mode, crate::i18n::t("search.mode_text"))
            .clicked()
        {
            state.filename_mode = false;
        }
        if ui
            .selectable_label(state.filename_mode, crate::i18n::t("search.mode_filename"))
            .clicked()
        {
            state.filename_mode = true;
        }
    });
    // Query box + the three VS Code toggles.
    ui.horizontal(|ui| {
        ui.label(crate::i18n::t("search.find"));
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.query)
                .desired_width(220.0)
                .hint_text(crate::i18n::t("search.find_hint")),
        );
        if response.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter))
        {
            submit = true;
        }
        if ui.button(crate::i18n::t("search.run")).clicked() {
            submit = true;
        }
    });
    ui.horizontal(|ui| {
        if ui
            .selectable_label(state.case_sensitive, "Aa")
            .on_hover_text(crate::i18n::t("search.match_case"))
            .clicked()
        {
            state.case_sensitive = !state.case_sensitive;
        }
        if ui
            .selectable_label(state.use_regex, ".*")
            .on_hover_text(crate::i18n::t("search.use_regex"))
            .clicked()
        {
            state.use_regex = !state.use_regex;
        }
        if ui
            .selectable_label(state.whole_word, "ab")
            .on_hover_text(crate::i18n::t("search.whole_word"))
            .clicked()
        {
            state.whole_word = !state.whole_word;
        }
    });
    if !state.filename_mode {
        // Replace box + action (the old replace mode).
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t("search.replace"));
            ui.add(
                egui::TextEdit::singleline(&mut state.replace)
                    .desired_width(200.0)
                    .hint_text(crate::i18n::t("search.replace_hint")),
            );
            let can_replace = !state.checked.is_empty() && !state.query.is_empty();
            if ui
                .add_enabled(
                    can_replace,
                    egui::Button::new(crate::i18n::t("search.replace_checked")),
                )
                .clicked()
            {
                run_replace = true;
            }
        });
        // Globs with invalid-pattern decoration.
        for (label, field) in [
            ("search.include", "include"),
            ("search.exclude", "exclude"),
        ] {
            ui.horizontal(|ui| {
                let text = if field == "include" {
                    &mut state.include
                } else {
                    &mut state.exclude
                };
                ui.label(crate::i18n::t(label));
                let response = ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(200.0)
                        .hint_text("*.rs, src/**"),
                );
                if state.has_bad_glob(field) {
                    response.request_focus();
                }
            });
        }
        for glob in &state.bad_globs {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                crate::i18n::t_fmt(
                    "search.invalid_glob_fmt",
                    &[
                        ("field", &glob.field),
                        ("pattern", &glob.pattern),
                        ("error", &glob.error),
                    ],
                ),
            );
        }
    }
    if state.busy {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            ui.label(crate::i18n::t("search.searching"));
        });
    }
    if let Some(status) = &state.status {
        ui.label(status.clone());
    }
    if let Some(stats) = &state.replace_stats {
        ui.label(crate::i18n::t_fmt(
            "search.replace_stats_fmt",
            &[
                ("replacements", &stats.replacements.to_string()),
                ("files", &stats.files_modified.to_string()),
                ("errors", &stats.errors.len().to_string()),
            ],
        ));
    }
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        if state.filename_mode {
            for file in &state.filenames {
                let response = ui.add(
                    egui::Label::new(egui::RichText::new(file).size(11.0).monospace())
                        .sense(egui::Sense::click()),
                );
                if response.clicked() {
                    opened.push(file.clone());
                }
            }
        } else {
            if state.results.is_empty() && !state.busy {
                crate::ui_kit::empty_state(ui, crate::i18n::t("search.no_results"));
            }
            for group in group_results(&state.results) {
                ui.horizontal(|ui| {
                    let mut checked = state.checked.contains(&group.file);
                    if ui.checkbox(&mut checked, "").changed() {
                        if checked {
                            state.checked.insert(group.file.clone());
                        } else {
                            state.checked.remove(&group.file);
                        }
                    }
                    let name = std::path::Path::new(&group.file)
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| group.file.clone());
                    if ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{} ({})",
                                    name,
                                    group.hits.len()
                                ))
                                .size(11.0)
                                .strong(),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .clicked()
                    {
                        opened.push(group.file.clone());
                    }
                    ui.label(
                        egui::RichText::new(&group.file).size(9.0).weak(),
                    );
                });
                for hit in &group.hits {
                    let preview = hit.content.trim();
                    // CHG-185: hover rows for hit navigation.
                    let (rect, response) = crate::ui_kit::hover_row(ui);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{}: {}", hit.line, preview))
                                    .size(crate::ui_kit::TEXT_XS)
                                    .monospace(),
                            );
                        });
                    });
                    if response.clicked() {
                        opened.push(hit.file.clone());
                    }
                }
                ui.add_space(4.0);
            }
        }
    });
    if submit {
        state.busy = true;
        state.replace_stats = None;
        state.status = Some(crate::i18n::t("search.searching").to_string());
        if state.filename_mode {
            service.filename_search(root, &state.query);
        } else {
            service.text_search(root, &state.query());
        }
    }
    if run_replace {
        state.busy = true;
        state.status = Some(crate::i18n::t("search.replacing").to_string());
        let files: Vec<String> = state.checked.iter().cloned().collect();
        service.replace(
            root,
            &state.query,
            &state.replace,
            &files,
            state.case_sensitive,
            state.use_regex,
        );
    }
    opened
}
