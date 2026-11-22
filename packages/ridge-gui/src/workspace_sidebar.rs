//! Workspace sidebar (CHG-169): the tauri-era left panel — the workspace
//! list with switch, inline rename, close (guarded), save action and an
//! explicit empty state.

use eframe::egui;
use crate::workspace_manager::{WorkspaceAction, WorkspaceManager};

#[derive(Default)]
pub struct SidebarUiState {
    rename_edit: Option<(usize, String)>,
}

pub fn draw(
    ui: &mut egui::Ui,
    manager: &WorkspaceManager,
    state: &mut SidebarUiState,
) -> Vec<WorkspaceAction> {
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(crate::i18n::t("ws.title")).size(11.0).weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("＋").clicked() {
                actions.push(WorkspaceAction::New);
            }
        });
    });
    ui.separator();
    if manager.entries.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(crate::i18n::t("ws.empty"));
        });
        return actions;
    }
    for (index, entry) in manager.entries.iter().enumerate() {
        let state = &mut *state;
        let selected = index == manager.active;
        ui.horizontal(|ui| {
            if state.rename_edit.as_ref().map(|(edit, _)| *edit) == Some(index) {
                let mut text = state.rename_edit.take().map(|(_, text)| text).unwrap();
                let response = ui.add(
                    egui::TextEdit::singleline(&mut text).desired_width(120.0),
                );
                if response.lost_focus() {
                    actions.push(WorkspaceAction::Rename(index, text));
                    state.rename_edit = None;
                } else {
                    state.rename_edit = Some((index, text));
                    response.request_focus();
                }
                return;
            }
            let mut label = egui::RichText::new(&entry.name).size(13.0);
            if selected {
                label = label.strong();
            }
            let response = ui.add(
                egui::Label::new(label)
                    .selectable(false)
                    .sense(egui::Sense::click()),
            );
            if response.clicked() {
                actions.push(WorkspaceAction::Switch(index));
            }
            if response.double_clicked() {
                state.rename_edit = Some((index, entry.name.clone()));
            }
            if ui
                .small_button(crate::i18n::t("common.save"))
                .on_hover_text(crate::i18n::t("ws.save_tooltip"))
                .clicked()
            {
                actions.push(WorkspaceAction::Save(index));
            }
            if manager.entries.len() > 1
                && crate::ui_kit::icon_button_sized(
                    ui,
                    crate::ui_kit::Icon::Close,
                    crate::i18n::t("menu.close"),
                    16.0,
                )
                .clicked()
            {
                actions.push(WorkspaceAction::Close(entry.uid));
            }
        });
    }
    actions
}
