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

/// Icon variant → lucide source name (CHG-203).
pub fn lucide_name(icon: Icon) -> &'static str {
    match icon {
        Icon::Close => "x",
        Icon::Plus => "plus",
        Icon::Minus => "minus",
        Icon::Settings => "settings",
        Icon::Search => "search",
        Icon::Folder => "folder",
        Icon::GitBranch => "git-branch",
        Icon::Terminal => "terminal",
        Icon::SplitRight => "columns-2",
        Icon::SplitDown => "rows-2",
        Icon::Diff => "file-diff",
        Icon::Doc => "file-text",
        Icon::Commune => "users",
        Icon::Hosts => "server",
        Icon::Edit => "pencil",
        Icon::Trash => "trash-2",
        Icon::Check => "check",
        Icon::Refresh => "refresh-cw",
        Icon::Workspace => "layout-grid",
    }
}

/// Paint one icon inside `rect` — the lucide community geometry
/// (CHG-203): regular24-grid vectors, one stroke language.
pub fn paint_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, color: egui::Color32) {
    let path = crate::lucide_icons::path_for(lucide_name(icon));
    if !path.is_empty() {
        paint_svg_path(painter, rect.shrink(rect.width() * 0.04), path, color, 1.6);
        return;
    }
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

// ── SVG path rendering (CHG-203: lucide community geometry) ──────────

/// Flatten one SVG path (24-grid) into polyline subpaths: all commands
/// (M/L/H/V/C/S/Q/T/A/Z, absolute + relative), curves and arcs sampled.
pub fn parse_svg_path(d: &str) -> Vec<Vec<(f32, f32)>> {
    let bytes: Vec<char> = d.chars().collect();
    let mut index = 0usize;
    let mut subpaths: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    let mut cursor = (0.0f32, 0.0f32);
    let mut start = (0.0f32, 0.0f32);
    let mut last_cubic: Option<(f32, f32)> = None;
    let mut last_quad: Option<(f32, f32)> = None;
    let mut command = 'M';
    let read_num = |index: &mut usize| -> f32 {
        while *index < bytes.len() && (bytes[*index].is_whitespace() || bytes[*index] == ',') {
            *index += 1;
        }
        let begin = *index;
        if *index < bytes.len() && (bytes[*index] == '-' || bytes[*index] == '+') {
            *index += 1;
        }
        // One decimal point per number: "1.704.706" is two SVG numbers
        // (the spec allows the missing separator).
        let mut seen_dot = false;
        while *index < bytes.len()
            && (bytes[*index].is_ascii_digit() || (bytes[*index] == '.' && !seen_dot))
        {
            if bytes[*index] == '.' {
                seen_dot = true;
            }
            *index += 1;
        }
        bytes[begin..*index].iter().collect::<String>().parse().unwrap_or(0.0)
    };
    while index < bytes.len() {
        let ch = bytes[index];
        if ch == '|' {
            // Subpath separator: gen-lucide joins separate <path>
            // elements, and each starts its current point at the origin
            // (so "m6 6 12 12" after "|" lands on the 24-grid).
            if !current.is_empty() {
                subpaths.push(std::mem::take(&mut current));
            }
            cursor = (0.0, 0.0);
            start = (0.0, 0.0);
            last_cubic = None;
            last_quad = None;
            index += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            command = ch;
            index += 1;
        }
        let relative = command.is_ascii_lowercase();
        let cmd = command.to_ascii_uppercase();
        match cmd {
            'M' => {
                let x = read_num(&mut index);
                let y = read_num(&mut index);
                cursor = if relative {
                    (cursor.0 + x, cursor.1 + y)
                } else {
                    (x, y)
                };
                start = cursor;
                if !current.is_empty() {
                    subpaths.push(std::mem::take(&mut current));
                }
                current.push(cursor);
                command = if relative { 'l' } else { 'L' };
            }
            'L' => {
                let x = read_num(&mut index);
                let y = read_num(&mut index);
                cursor = if relative {
                    (cursor.0 + x, cursor.1 + y)
                } else {
                    (x, y)
                };
                current.push(cursor);
            }
            'H' => {
                let x = read_num(&mut index);
                cursor.0 = if relative { cursor.0 + x } else { x };
                current.push(cursor);
            }
            'V' => {
                let y = read_num(&mut index);
                cursor.1 = if relative { cursor.1 + y } else { y };
                current.push(cursor);
            }
            'C' => {
                let mut pts = [(0.0f32, 0.0f32); 3];
                for slot in &mut pts {
                    let x = read_num(&mut index);
                    let y = read_num(&mut index);
                    *slot = if relative {
                        (cursor.0 + x, cursor.1 + y)
                    } else {
                        (x, y)
                    };
                }
                push_cubic(&mut current, cursor, pts[0], pts[1], pts[2]);
                last_cubic = Some(pts[1]);
                last_quad = None;
                cursor = pts[2];
            }
            'S' => {
                let mut pts = [(0.0f32, 0.0f32); 2];
                for slot in &mut pts {
                    let x = read_num(&mut index);
                    let y = read_num(&mut index);
                    *slot = if relative {
                        (cursor.0 + x, cursor.1 + y)
                    } else {
                        (x, y)
                    };
                }
                let control = last_cubic
                    .map(|(x, y)| (2.0 * cursor.0 - x, 2.0 * cursor.1 - y))
                    .unwrap_or(cursor);
                push_cubic(&mut current, cursor, control, pts[0], pts[1]);
                last_cubic = Some(pts[0]);
                last_quad = None;
                cursor = pts[1];
            }
            'Q' => {
                let mut pts = [(0.0f32, 0.0f32); 2];
                for slot in &mut pts {
                    let x = read_num(&mut index);
                    let y = read_num(&mut index);
                    *slot = if relative {
                        (cursor.0 + x, cursor.1 + y)
                    } else {
                        (x, y)
                    };
                }
                push_quad(&mut current, cursor, pts[0], pts[1]);
                last_quad = Some(pts[0]);
                last_cubic = None;
                cursor = pts[1];
            }
            'T' => {
                let x = read_num(&mut index);
                let y = read_num(&mut index);
                let end = if relative {
                    (cursor.0 + x, cursor.1 + y)
                } else {
                    (x, y)
                };
                let control = last_quad
                    .map(|(qx, qy)| (2.0 * cursor.0 - qx, 2.0 * cursor.1 - qy))
                    .unwrap_or(cursor);
                push_quad(&mut current, cursor, control, end);
                last_quad = Some(control);
                last_cubic = None;
                cursor = end;
            }
            'A' => {
                let rx = read_num(&mut index);
                let ry = read_num(&mut index);
                let rotation = read_num(&mut index).to_radians();
                let large = read_num(&mut index) != 0.0;
                let sweep = read_num(&mut index) != 0.0;
                let x = read_num(&mut index);
                let y = read_num(&mut index);
                let end = if relative {
                    (cursor.0 + x, cursor.1 + y)
                } else {
                    (x, y)
                };
                push_arc(&mut current, cursor, end, rx, ry, rotation, large, sweep);
                last_cubic = None;
                last_quad = None;
                cursor = end;
            }
            'Z' => {
                if let Some(first) = current.first().copied() {
                    current.push(first);
                }
                cursor = start;
                subpaths.push(std::mem::take(&mut current));
            }
            _ => {}
        }
    }
    if !current.is_empty() {
        subpaths.push(current);
    }
    subpaths
}

fn push_cubic(out: &mut Vec<(f32, f32)>, p0: (f32, f32), c1: (f32, f32), c2: (f32, f32), p1: (f32, f32)) {
    for step in 1..=16 {
        let t = step as f32 / 16.0;
        let u = 1.0 - t;
        let x = u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p1.0;
        let y = u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p1.1;
        out.push((x, y));
    }
}

fn push_quad(out: &mut Vec<(f32, f32)>, p0: (f32, f32), c: (f32, f32), p1: (f32, f32)) {
    for step in 1..=12 {
        let t = step as f32 / 12.0;
        let u = 1.0 - t;
        let x = u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0;
        let y = u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1;
        out.push((x, y));
    }
}

/// Endpoint-parameterized SVG arc → sampled polyline (the spec's
/// center-parameterization).
fn push_arc(
    out: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    p1: (f32, f32),
    mut rx: f32,
    mut ry: f32,
    phi: f32,
    large: bool,
    sweep: bool,
) {
    if rx == 0.0 || ry == 0.0 {
        out.push(p1);
        return;
    }
    let (sin_phi, cos_phi) = (phi.sin(), phi.cos());
    let dx2 = (p0.0 - p1.0) / 2.0;
    let dy2 = (p0.1 - p1.1) / 2.0;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;
    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let numerator = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coef = sign * (numerator / denominator.max(1e-9)).sqrt();
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (p0.0 + p1.0) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (p0.1 + p1.1) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        (ux * vy - uy * vx).atan2(ux * vx + uy * vy)
    };
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    }
    if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    for step in 1..=16 {
        let t = step as f32 / 16.0;
        let theta = theta1 + delta * t;
        let (sin_t, cos_t) = theta.sin_cos();
        out.push((
            cx + rx * cos_t * cos_phi - ry * sin_t * sin_phi,
            cy + rx * cos_t * sin_phi + ry * sin_t * cos_phi,
        ));
    }
}

/// Paint an SVG path (24-grid) scaled into `rect` with a uniform stroke.
pub fn paint_svg_path(
    painter: &egui::Painter,
    rect: egui::Rect,
    path: &str,
    color: egui::Color32,
    stroke_w: f32,
) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let stroke = egui::Stroke::new(stroke_w, color);
    for sub in parse_svg_path(path) {
        let points: Vec<egui::Pos2> = sub
            .iter()
            .map(|(x, y)| egui::pos2(rect.min.x + x * scale, rect.min.y + y * scale))
            .collect();
        if points.len() < 2 {
            continue;
        }
        painter.add(egui::Shape::line(points.clone(), stroke));
        for point in [points[0], points[points.len() - 1]] {
            painter.circle_filled(point, stroke_w * 0.5, color);
        }
    }
}
