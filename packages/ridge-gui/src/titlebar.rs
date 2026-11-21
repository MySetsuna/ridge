//! Window chrome (CHG-172): the headless window's custom titlebar —
//! drag region, window controls — and the context-menu action sets the
//! pane/explorer/tab surfaces share. The menu item sets are pure so the
//! tauri-era interaction contract stays testable.

use eframe::egui;

/// Window-control action from the custom titlebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    ToggleMaximize,
    Close,
}

/// Pane header context menu (the tauri-era pane chrome menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneMenuAction {
    SplitRight,
    SplitDown,
    ClosePane,
}

/// Explorer row context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplorerMenuAction {
    Open,
    CopyPath,
}

/// Workspace tab context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMenuAction {
    Close,
    CloseOthers,
}

/// Pane header context menu: `(i18n key, action)`.
pub fn pane_menu_items() -> &'static [(&'static str, PaneMenuAction)] {
    &[
        ("menu.split_right", PaneMenuAction::SplitRight),
        ("menu.split_down", PaneMenuAction::SplitDown),
        ("menu.close_pane", PaneMenuAction::ClosePane),
    ]
}

/// Explorer row context menu: `(i18n key, action)`.
pub fn explorer_menu_items(is_dir: bool) -> &'static [(&'static str, ExplorerMenuAction)] {
    if is_dir {
        &[("menu.copy_path", ExplorerMenuAction::CopyPath)]
    } else {
        &[
            ("menu.open", ExplorerMenuAction::Open),
            ("menu.copy_path", ExplorerMenuAction::CopyPath),
        ]
    }
}

/// Workspace tab context menu: `(i18n key, action)`.
pub fn tab_menu_items() -> &'static [(&'static str, TabMenuAction)] {
    &[
        ("menu.close", TabMenuAction::Close),
        ("menu.close_others", TabMenuAction::CloseOthers),
    ]
}

/// Draw the custom titlebar row: drag region plus window controls on the
/// right. Returns the window actions the user clicked.
pub fn draw(ui: &mut egui::Ui, title: &str) -> Vec<WindowAction> {
    let mut actions = Vec::new();
    let full = ui.max_rect();
    // The bar background drags the frameless window; widgets drawn on top
    // consume their own clicks first.
    let drag = ui.interact(
        full,
        ui.id().with("titlebar-drag"),
        egui::Sense::click_and_drag(),
    );
    if drag.dragged() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("  {title}")).strong().size(13.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("✕").clicked() {
                actions.push(WindowAction::Close);
            }
            if ui.button("▢").clicked() {
                actions.push(WindowAction::ToggleMaximize);
            }
            if ui.button("—").clicked() {
                actions.push(WindowAction::Minimize);
            }
        });
    });
    actions
}

/// Apply window actions to the viewport.
pub fn apply_window_action(ctx: &egui::Context, action: WindowAction) {
    let command = match action {
        WindowAction::Minimize => egui::ViewportCommand::Minimized(true),
        WindowAction::ToggleMaximize => egui::ViewportCommand::Maximized(
            !ctx.input(|input| input.viewport().maximized.unwrap_or(false)),
        ),
        WindowAction::Close => egui::ViewportCommand::Close,
    };
    ctx.send_viewport_cmd(command);
}
