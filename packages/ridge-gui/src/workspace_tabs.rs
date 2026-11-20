//! Workspace tab bar (CHG-169): the tauri-era top strip — click to switch,
//! double-click to rename inline, × closes (guarded past the last
//! workspace), ＋ adds, and saved/unread badges mark workspace state.

use eframe::egui;
use crate::workspace_manager::{WorkspaceAction, WorkspaceManager};

#[derive(Default)]
pub struct TabsUiState {
    rename_edit: Option<(usize, String)>,
}

pub fn draw(
    ui: &mut egui::Ui,
    manager: &WorkspaceManager,
    state: &mut TabsUiState,
) -> Vec<WorkspaceAction> {
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        for (index, entry) in manager.entries.iter().enumerate() {
            let state = &mut *state;
            let selected = index == manager.active;
            let frame = egui::Frame::new()
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .stroke(if selected {
                    egui::Stroke::new(1.0, ui.visuals().selection.bg_fill)
                } else {
                    egui::Stroke::NONE
                })
                .fill(if selected {
                    ui.visuals().selection.bg_fill.gamma_multiply(0.35)
                } else {
                    egui::Color32::TRANSPARENT
                });
            frame.show(ui, |ui| {
                if state.rename_edit.as_ref().map(|(edit, _)| *edit) == Some(index) {
                    let mut text = state.rename_edit.take().map(|(_, text)| text).unwrap();
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .font(egui::TextStyle::Small)
                            .desired_width(80.0),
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
                let mut label = egui::RichText::new(&entry.name).size(12.0);
                if selected {
                    label = label.strong();
                }
                if entry.unread {
                    label = label.color(ui.visuals().selection.bg_fill);
                }
                let response = ui.add(egui::Label::new(label).selectable(false));
                if response.clicked() {
                    actions.push(WorkspaceAction::Switch(index));
                }
                if response.double_clicked() {
                    state.rename_edit = Some((index, entry.name.clone()));
                }
                if entry.saved {
                    ui.small("✓").on_hover_text("saved locally");
                }
                if entry.unread {
                    ui.label(egui::RichText::new("●").size(8.0).color(ui.visuals().selection.bg_fill));
                }
                if manager.entries.len() > 1 {
                    if ui.small_button("×").clicked() {
                        actions.push(WorkspaceAction::Close(index));
                    }
                }
            });
        }
        if ui.button("＋").clicked() {
            actions.push(WorkspaceAction::New);
        }
    });
    actions
}
