//! UI kit (CHG-184): the tauri-era visual language on egui — design
//! tokens extracted from the old Tailwind surface (11px chrome text,
//! 4/6/8/12px rhythm, 8px card radii, full-round pills, surface-hover
//! fills, 150ms transitions) plus the shared widgets every surface
//! draws with: painted line icons, icon buttons, primary pills, cards,
//! section labels, empty states and the dim modal backdrop.
//! `apply_style` tunes the egui Style once per frame so the whole shell
//! moves to the same drumbeat.

use eframe::egui;

// ── Tokens (the old Tailwind truth) ───────────────────────────────────

/// rounded-lg.
pub const RADIUS: f32 = 8.0;
/// rounded-md.
pub const RADIUS_SM: f32 = 4.0;
/// rounded-full.
pub const RADIUS_PILL: f32 = 999.0;

/// gap-1 / gap-1.5 / gap-2 / gap-3.
pub const GAP_XS: f32 = 4.0;
pub const GAP_SM: f32 = 6.0;
pub const GAP_MD: f32 = 8.0;
pub const GAP_LG: f32 = 12.0;

/// The old text ladder: 10/11/12/13px, 11px dominant.
pub const TEXT_XS: f32 = 10.0;
pub const TEXT_SM: f32 = 11.0;
pub const TEXT_MD: f32 = 12.0;
pub const TEXT_LG: f32 = 13.0;

/// px-3 py-1 button padding.
pub const PAD_BTN_X: f32 = 12.0;
pub const PAD_BTN_Y: f32 = 4.0;

/// transition-all duration-150.
pub const TRANSITION_S: f32 = 0.15;

/// Tune the global styles (both themes — egui 0.37 keeps one Style per
/// Theme) to the tauri-era rhythm. Idempotent.
pub fn apply_style(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let mut style = (*ctx.style_of(theme)).clone();
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        style.animation_time = TRANSITION_S;
        style.spacing.item_spacing = egui::vec2(GAP_MD, GAP_SM);
        style.spacing.button_padding = egui::vec2(PAD_BTN_X, PAD_BTN_Y);
        style.spacing.interact_size = egui::vec2(22.0, 22.0);
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::proportional(TEXT_LG + 1.0),
        );
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(TEXT_MD));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(TEXT_SM));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(TEXT_MD));
        style.visuals.window_corner_radius = egui::CornerRadius::same(12);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS as u8);
        for widgets in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widgets.corner_radius = egui::CornerRadius::same(RADIUS as u8);
        }
        ctx.set_style_of(theme, style);
    }
}

// ── Painted line icons (the lucide seam) ──────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Close,
    Plus,
    Minus,
    Settings,
    Search,
    Folder,
    GitBranch,
    Terminal,
    SplitRight,
    SplitDown,
    Diff,
    Doc,
    Commune,
    Hosts,
    Edit,
    Trash,
    Check,
    Refresh,
    Workspace,
}

impl Icon {
    /// Every icon, for coverage tests.
    pub const ALL: [Icon; 19] = [
        Icon::Close,
        Icon::Plus,
        Icon::Minus,
        Icon::Settings,
        Icon::Search,
        Icon::Folder,
        Icon::GitBranch,
        Icon::Terminal,
        Icon::SplitRight,
        Icon::SplitDown,
        Icon::Diff,
        Icon::Doc,
        Icon::Commune,
        Icon::Hosts,
        Icon::Edit,
        Icon::Trash,
        Icon::Check,
        Icon::Refresh,
        Icon::Workspace,
    ];
}

/// Paint one icon inside `rect` (1.5px line style, the old icon feel).
pub fn paint_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.5, color);
    let min = rect.min;
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| egui::pos2(min.x + w * x, min.y + h * y);
    let line = |from: (f32, f32), to: (f32, f32)| painter.line_segment([at(from.0, from.1), at(to.0, to.1)], stroke);
    match icon {
        Icon::Close => {
            line((0.18, 0.18), (0.82, 0.82));
            line((0.82, 0.18), (0.18, 0.82));
        }
        Icon::Plus => {
            line((0.5, 0.15), (0.5, 0.85));
            line((0.15, 0.5), (0.85, 0.5));
        }
        Icon::Minus => {
            line((0.15, 0.5), (0.85, 0.5));
        }
        Icon::Settings => {
            painter.circle_stroke(at(0.5, 0.5), w * 0.22, stroke);
            for angle in [0.0_f32, 45.0, 90.0, 135.0] {
                let rad = angle.to_radians();
                let (s, c) = (rad.sin(), rad.cos());
                line((0.5 + 0.28 * c, 0.5 + 0.28 * s), (0.5 + 0.45 * c, 0.5 + 0.45 * s));
            }
        }
        Icon::Search => {
            painter.circle_stroke(at(0.42, 0.42), w * 0.26, stroke);
            line((0.62, 0.62), (0.88, 0.88));
        }
        Icon::Folder => {
            line((0.1, 0.25), (0.42, 0.25));
            line((0.42, 0.25), (0.52, 0.38));
            line((0.52, 0.38), (0.9, 0.38));
            painter.rect_stroke(
                egui::Rect::from_min_max(at(0.1, 0.3), at(0.9, 0.82)),
                RADIUS_SM,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::GitBranch => {
            painter.circle_filled(at(0.28, 0.25), w * 0.09, color);
            painter.circle_filled(at(0.28, 0.78), w * 0.09, color);
            painter.circle_filled(at(0.78, 0.35), w * 0.09, color);
            line((0.28, 0.34), (0.28, 0.69));
            line((0.28, 0.5), (0.55, 0.5));
            line((0.55, 0.5), (0.7, 0.38));
        }
        Icon::Terminal => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(0.08, 0.18), at(0.92, 0.82)),
                RADIUS_SM,
                stroke,
                egui::StrokeKind::Inside,
            );
            line((0.25, 0.38), (0.42, 0.5));
            line((0.42, 0.5), (0.25, 0.62));
            line((0.52, 0.62), (0.72, 0.62));
        }
        Icon::SplitRight => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(0.08, 0.15), at(0.92, 0.85)),
                RADIUS_SM,
                stroke,
                egui::StrokeKind::Inside,
            );
            line((0.55, 0.15), (0.55, 0.85));
        }
        Icon::SplitDown => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(0.08, 0.15), at(0.92, 0.85)),
                RADIUS_SM,
                stroke,
                egui::StrokeKind::Inside,
            );
            line((0.08, 0.55), (0.92, 0.55));
        }
        Icon::Diff => {
            line((0.2, 0.28), (0.55, 0.28));
            line((0.375, 0.12), (0.375, 0.44));
            line((0.45, 0.72), (0.8, 0.72));
        }
        Icon::Doc => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(0.18, 0.1), at(0.82, 0.9)),
                RADIUS_SM,
                stroke,
                egui::StrokeKind::Inside,
            );
            line((0.32, 0.35), (0.68, 0.35));
            line((0.32, 0.55), (0.68, 0.55));
        }
        Icon::Commune => {
            painter.circle_filled(at(0.25, 0.5), w * 0.1, color);
            painter.circle_filled(at(0.75, 0.28), w * 0.1, color);
            painter.circle_filled(at(0.75, 0.72), w * 0.1, color);
            line((0.33, 0.45), (0.67, 0.32));
            line((0.33, 0.55), (0.67, 0.68));
        }
        Icon::Hosts => {
            for (top, bottom) in [(0.15, 0.42), (0.55, 0.82)] {
                painter.rect_stroke(
                    egui::Rect::from_min_max(at(0.12, top), at(0.88, bottom)),
                    RADIUS_SM,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(at(0.26, (top + bottom) * 0.5), w * 0.05, color);
            }
        }
        Icon::Edit => {
            line((0.2, 0.8), (0.28, 0.58));
            line((0.28, 0.58), (0.68, 0.18));
            line((0.68, 0.18), (0.82, 0.32));
            line((0.82, 0.32), (0.42, 0.72));
            line((0.42, 0.72), (0.2, 0.8));
        }
        Icon::Trash => {
            line((0.18, 0.3), (0.82, 0.3));
            line((0.38, 0.3), (0.42, 0.18));
            line((0.42, 0.18), (0.58, 0.18));
            line((0.58, 0.18), (0.62, 0.3));
            painter.rect_stroke(
                egui::Rect::from_min_max(at(0.25, 0.3), at(0.75, 0.85)),
                RADIUS_SM,
                stroke,
                egui::StrokeKind::Inside,
            );
            line((0.42, 0.42), (0.42, 0.72));
            line((0.58, 0.42), (0.58, 0.72));
        }
        Icon::Check => {
            line((0.15, 0.52), (0.42, 0.78));
            line((0.42, 0.78), (0.85, 0.22));
        }
        Icon::Refresh => {
            painter.circle_stroke(at(0.5, 0.5), w * 0.32, stroke);
            line((0.5, 0.08), (0.5, 0.32));
            line((0.5, 0.08), (0.72, 0.2));
        }
        Icon::Workspace => {
            for (x, y) in [(0.15, 0.15), (0.58, 0.15), (0.15, 0.58), (0.58, 0.58)] {
                painter.rect_stroke(
                    egui::Rect::from_min_max(at(x, y), at(x + 0.27, y + 0.27)),
                    RADIUS_SM,
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
}

// ── Widget helpers ────────────────────────────────────────────────────

/// Row-height rhythm for list rows.
pub const ROW_H: f32 = 20.0;

/// Allocate a full-width list row with the surface-hover fill (the old
/// row language). The caller paints content into the rect via
/// `scope_builder` and reads the click off the response.
pub fn hover_row(ui: &mut egui::Ui) -> (egui::Rect, egui::Response) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, RADIUS_SM, ui.visuals().widgets.hovered.bg_fill);
    }
    (rect, response)
}

/// Activity-rail button (CHG-187): icon on the 52px strip, accent when
/// the section is active.
pub fn rail_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str, selected: bool) -> egui::Response {
    let size = 34.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    if response.hovered() || selected {
        let fill = if selected {
            ui.visuals().selection.bg_fill.gamma_multiply(0.25)
        } else {
            ui.visuals().widgets.hovered.bg_fill
        };
        ui.painter().rect_filled(rect, RADIUS, fill);
    }
    let tint = if selected {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().text_color()
    };
    paint_icon(ui.painter(), rect.shrink(8.0), icon, tint);
    response.on_hover_text(tooltip)
}

/// Icon button: flat at rest, surface fill on hover (the old hover
/// language), tooltip carries the i18n label.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    icon_button_sized(ui, icon, tooltip, 22.0)
}

pub fn icon_button_sized(ui: &mut egui::Ui, icon: Icon, tooltip: &str, size: f32) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, RADIUS_SM, ui.visuals().widgets.hovered.bg_fill);
    }
    let tint = if response.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    paint_icon(ui.painter(), rect.shrink(size * 0.18), icon, tint);
    response.on_hover_text(tooltip)
}

/// Primary action pill (accent fill, the old CTA look).
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let accent = ui.visuals().selection.bg_fill;
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(TEXT_MD).strong())
            .fill(accent)
            .corner_radius(RADIUS_PILL),
    )
}

/// The standard card container (rounded-lg + border + 12px padding).
pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .stroke(egui::Stroke::new(
            1.0,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::same(12))
}

/// A small status pill (rounded-full tinted chip).
pub fn pill(ui: &mut egui::Ui, text: &str, tint: egui::Color32) -> egui::Response {
    let frame = egui::Frame::new()
        .fill(tint.gamma_multiply(0.2))
        .corner_radius(RADIUS_PILL)
        .inner_margin(egui::Margin::symmetric(8, 2));
    let mut response = None;
    frame.show(ui, |ui| {
        response = Some(ui.label(egui::RichText::new(text).size(TEXT_XS).color(tint)));
    });
    response.expect("pill body")
}

/// The muted uppercase section label (the old EXPLORER strip).
pub fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(TEXT_SM).strong().weak());
}

/// Centered empty-state hint.
pub fn empty_state(ui: &mut egui::Ui, text: &str) {
    ui.add_space(GAP_LG);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(text).size(TEXT_SM).weak());
    });
    ui.add_space(GAP_LG);
}

/// Dim backdrop behind modals (the old black/55 overlay).
pub fn dim_backdrop(ctx: &egui::Context, id: egui::Id) {
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .interactable(false)
        .fixed_pos(egui::pos2(0.0, 0.0))
        .show(ctx, |ui| {
            let screen = ctx.content_rect();
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
            ui.painter().rect_filled(
                rect,
                0.0,
                egui::Color32::from_black_alpha(140),
            );
        });
}

// ── Vector glyph kit v2 (CHG-192) ─────────────────────────────────────
//
// Apple-minimal industrial polish: every chrome glyph is a painted
// vector on the 24-unit grid with rounded caps (endpoint dots emulate
// round line caps under epaint's square-cap strokes) — no text
// characters posing as icons anywhere in the chrome.

/// A filled status dot (the old "●" text glyph).
pub fn paint_dot(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: egui::Color32) {
    painter.circle_filled(center, radius, color);
}

/// A chevron (the old "▸"/"▾" tree markers): `down` folds the tip.
pub fn paint_chevron(
    painter: &egui::Painter,
    rect: egui::Rect,
    down: bool,
    color: egui::Color32,
) {
    let stroke = egui::Stroke::new(1.6, color);
    let (x, y) = (rect.center().x, rect.center().y);
    let (a, b, c) = if down {
        (
            egui::pos2(x - rect.width() * 0.22, y - rect.height() * 0.14),
            egui::pos2(x + rect.width() * 0.06, y + rect.height() * 0.18),
            egui::pos2(x + rect.width() * 0.28, y - rect.height() * 0.14),
        )
    } else {
        (
            egui::pos2(x - rect.width() * 0.1, y - rect.height() * 0.24),
            egui::pos2(x + rect.width() * 0.18, y),
            egui::pos2(x - rect.width() * 0.1, y + rect.height() * 0.24),
        )
    };
    painter.line_segment([a, b], stroke);
    painter.line_segment([b, c], stroke);
    // Round caps.
    for point in [a, b, c] {
        painter.circle_filled(point, stroke.width * 0.5, color);
    }
}

/// An ellipsis menu affordance (the old "⋯" text glyph).
pub fn paint_ellipsis(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let (x, y) = (rect.center().x, rect.center().y);
    for dx in [-rect.width() * 0.22, 0.0, rect.width() * 0.22] {
        painter.circle_filled(egui::pos2(x + dx, y), 1.6, color);
    }
}

/// A keycap chip (styled keyboard hint, not a bare text glyph).
pub fn keycap(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let frame = egui::Frame::new()
        .fill(ui.visuals().widgets.inactive.bg_fill)
        .stroke(egui::Stroke::new(
            1.0,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(6, 2));
    let mut response = None;
    frame.show(ui, |ui| {
        response = Some(ui.label(egui::RichText::new(label).size(TEXT_XS).weak()));
    });
    response.expect("keycap body")
}
