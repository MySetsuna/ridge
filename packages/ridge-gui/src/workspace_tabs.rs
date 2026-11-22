//! Workspace tab bar (CHG-169/172): the tauri-era top strip — click to
//! switch, double-click to rename inline, × closes (guarded past the last
//! workspace), ＋ adds, saved/unread badges mark workspace state, and the
//! right-click menu closes one or the others.

use eframe::egui;
use crate::titlebar::{tab_menu_items, TabMenuAction};
use crate::workspace_manager::{WorkspaceAction, WorkspaceManager};

#[derive(Default)]
pub struct TabsUiState {
    rename_edit: Option<(usize, String)>,
    /// Drag-reorder source tab (CHG-189).
    drag_tab: Option<usize>,
}

pub fn draw(
    ui: &mut egui::Ui,
    manager: &WorkspaceManager,
    state: &mut TabsUiState,
) -> Vec<WorkspaceAction> {
    let mut actions = Vec::new();
    let mut drop_target: Option<usize> = None;
    ui.horizontal(|ui| {
        for (index, entry) in manager.entries.iter().enumerate() {
            let state = &mut *state;
            let selected = index == manager.active;
            let frame = egui::Frame::new()
                .corner_radius(crate::ui_kit::RADIUS)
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
            let shown = frame.show(ui, |ui| {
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
                let response = ui.add(
                    egui::Label::new(label)
                        .selectable(false)
                        .sense(egui::Sense::click_and_drag()),
                );
                if response.clicked() {
                    actions.push(WorkspaceAction::Switch(index));
                }
                if response.double_clicked() {
                    state.rename_edit = Some((index, entry.name.clone()));
                }
                // Drag-reorder (CHG-189): drop a tab on a sibling.
                if response.drag_started() {
                    state.drag_tab = Some(index);
                }
                if response.dragged() {
                    drop_target = Some(index);
                }
                if response.drag_stopped() {
                    if let (Some(from), Some(to)) = (state.drag_tab.take(), drop_target) {
                        if from != to {
                            actions.push(WorkspaceAction::Reorder(from, to));
                        }
                    }
                    drop_target = None;
                }
                // The tauri-era tab context menu (CHG-172/189).
                response.context_menu(|ui| {
                    for (label, action) in tab_menu_items() {
                        if ui.button(crate::i18n::t(label)).clicked() {
                            match action {
                                TabMenuAction::Close => {
                                    actions.push(WorkspaceAction::Close(entry.uid))
                                }
                                TabMenuAction::CloseOthers => {
                                    for other in &manager.entries {
                                        if other.uid != entry.uid {
                                            actions.push(WorkspaceAction::Close(other.uid));
                                        }
                                    }
                                }
                            }
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(crate::i18n::t("menu.save")).clicked() {
                        actions.push(WorkspaceAction::Save(index));
                        ui.close();
                    }
                });
                if entry.saved {
                    let (mark_rect, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    crate::ui_kit::paint_icon(
                        ui.painter(),
                        mark_rect,
                        crate::ui_kit::Icon::Check,
                        ui.visuals().selection.bg_fill,
                    );
                }
                if entry.unread {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    crate::ui_kit::paint_dot(
                        ui.painter(),
                        dot_rect.center(),
                        3.0,
                        ui.visuals().selection.bg_fill,
                    );
                }
                if manager.entries.len() > 1 {
                    if crate::ui_kit::icon_button_sized(
                        ui,
                        crate::ui_kit::Icon::Close,
                        crate::i18n::t("menu.close"),
                        16.0,
                    )
                    .clicked()
                    {
                        actions.push(WorkspaceAction::Close(entry.uid));
                    }
                }
            });
            // Hover language (CHG-184): bright stroke on rest tabs.
            if !selected {
                let hover = ui.interact(
                    shown.response.rect,
                    ui.id().with(("tab-hover", index)),
                    egui::Sense::hover(),
                );
                if hover.hovered() {
                    ui.painter().rect_stroke(
                        shown.response.rect,
                        crate::ui_kit::RADIUS,
                        egui::Stroke::new(
                            1.0,
                            ui.visuals().widgets.hovered.bg_stroke.color,
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        if crate::ui_kit::icon_button(ui, crate::ui_kit::Icon::Plus, crate::i18n::t("app.workspaces"))
            .clicked()
        {
            actions.push(WorkspaceAction::New);
        }
    });
    actions
}
