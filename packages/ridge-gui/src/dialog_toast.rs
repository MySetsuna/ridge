//! Dialogs and toasts (CHG-180): the tauri-era RidgeDialog + WindToast —
//! alert/confirm modal state machine and the toast queue (info/success/
//! error, bottom-right stack, auto-expiry). The state transitions are
//! pure and testable; the draw layer is a thin shell over them.

use eframe::egui;

use crate::i18n::t;

/// A pending modal request (the old alertDialog / confirmDialog seam).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogRequest {
    pub message: String,
    /// `true` = confirm (OK/Cancel), `false` = alert (OK only).
    pub confirm: bool,
}

/// The dialog state machine: one request at a time, one settled answer.
#[derive(Default)]
pub struct DialogState {
    pub pending: Option<DialogRequest>,
    /// The last settled answer (true = OK/confirm, false = cancel).
    pub result: Option<bool>,
}

impl DialogState {
    pub fn alert(&mut self, message: impl Into<String>) {
        self.result = None;
        self.pending = Some(DialogRequest {
            message: message.into(),
            confirm: false,
        });
    }

    pub fn confirm(&mut self, message: impl Into<String>) {
        self.result = None;
        self.pending = Some(DialogRequest {
            message: message.into(),
            confirm: true,
        });
    }

    pub fn open(&self) -> bool {
        self.pending.is_some()
    }

    /// Settle the request; the answer is readable until consumed.
    pub fn settle(&mut self, answer: bool) {
        self.pending = None;
        self.result = Some(answer);
    }

    /// Draw the modal. Returns true when the answer settled this frame.
    pub fn draw(&mut self, ctx: &egui::Context) -> bool {
        let Some(request) = self.pending.clone() else {
            return false;
        };
        let mut answer = None;
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            answer = Some(false);
        }
        crate::ui_kit::dim_backdrop(ctx, egui::Id::new("ridge-dialog-backdrop"));
        egui::Window::new(t("dialog.title"))
            .id(egui::Id::new("ridge-dialog"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(&request.message);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if crate::ui_kit::primary_button(ui, t("dialog.ok")).clicked() {
                        answer = Some(true);
                    }
                    if request.confirm && ui.button(t("dialog.cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(answer) => {
                self.settle(answer);
                true
            }
            None => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// One toast card.
#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub expires_at_ms: u64,
}

/// Auto-dismiss window for a toast.
pub const TOAST_MS: u64 = 3000;

/// Is a toast still alive at `now_ms`?
pub fn alive(toast: &Toast, now_ms: u64) -> bool {
    now_ms < toast.expires_at_ms
}

/// The toast queue (the old toastStore singleton).
#[derive(Default)]
pub struct Toasts {
    pub items: Vec<Toast>,
}

impl Toasts {
    pub fn push(&mut self, kind: ToastKind, message: impl Into<String>, now_ms: u64) {
        self.items.push(Toast {
            message: message.into(),
            kind,
            expires_at_ms: now_ms + TOAST_MS,
        });
    }

    /// Drop expired toasts.
    pub fn tick(&mut self, now_ms: u64) {
        self.items.retain(|toast| alive(toast, now_ms));
    }

    /// Draw the bottom-right stack (above the modals, like the old z).
    pub fn draw(&mut self, ctx: &egui::Context, now_ms: u64) {
        self.tick(now_ms);
        if self.items.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::new("wind-toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for toast in &self.items {
                    let color = match toast.kind {
                        ToastKind::Info => ui.visuals().widgets.noninteractive.fg_stroke.color,
                        ToastKind::Success => egui::Color32::from_rgb(0x36, 0xc2, 0x6e),
                        ToastKind::Error => egui::Color32::LIGHT_RED,
                    };
                    let icon = match toast.kind {
                        ToastKind::Info => crate::ui_kit::Icon::Plus,
                        ToastKind::Success => crate::ui_kit::Icon::Check,
                        ToastKind::Error => crate::ui_kit::Icon::Close,
                    };
                    egui::Frame::new()
                        .fill(ui.visuals().panel_fill)
                        .stroke(egui::Stroke::new(1.0, color))
                        .corner_radius(crate::ui_kit::RADIUS)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(14.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                crate::ui_kit::paint_icon(ui.painter(), rect, icon, color);
                                ui.label(egui::RichText::new(&toast.message).size(crate::ui_kit::TEXT_SM));
                            });
                        });
                }
            });
    }
}

/// Wall-clock milliseconds for toast lifetimes.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}
