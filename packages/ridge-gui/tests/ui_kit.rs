//! UI-kit evidence (CHG-184, acceptance `ui_kit`): the design tokens
//! match the tauri-era Tailwind truth, `apply_style` lands the rhythm on
//! both egui themes (pointer cursor, 150ms transitions, the text ladder,
//! rounded widgets), and every painted icon plus the widget helpers
//! render without fault. Deterministic: `-- --test-threads=1`.

use eframe::egui;
use ridge_gui::ui_kit::{
    apply_style, card_frame, dim_backdrop, empty_state, hover_row, icon_button, keycap,
    paint_chevron, paint_dot, paint_ellipsis, paint_icon, pill, primary_button, section_label, Icon,
    GAP_LG, GAP_MD, GAP_SM, GAP_XS, RADIUS, RADIUS_SM, ROW_H, TEXT_LG, TEXT_MD, TEXT_SM, TEXT_XS,
    TRANSITION_S,
};

#[test]
fn tokens_match_the_old_tailwind_truth() {
    // rounded-lg / rounded-md / rounded-full.
    assert_eq!(RADIUS, 8.0);
    assert_eq!(RADIUS_SM, 4.0);
    // gap-1 / gap-1.5 / gap-2 / gap-3.
    assert_eq!((GAP_XS, GAP_SM, GAP_MD, GAP_LG), (4.0, 6.0, 8.0, 12.0));
    // The 10/11/12/13px ladder (11px dominant chrome).
    assert_eq!((TEXT_XS, TEXT_SM, TEXT_MD, TEXT_LG), (10.0, 11.0, 12.0, 13.0));
    // transition-all duration-150.
    assert_eq!(TRANSITION_S, 0.15);
}

#[test]
fn apply_style_lands_the_rhythm_on_both_themes() {
    let ctx = egui::Context::default();
    apply_style(&ctx);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let style = ctx.style_of(theme);
        assert_eq!(
            style.visuals.interact_cursor,
            Some(egui::CursorIcon::PointingHand),
            "interactive chrome shows the pointer under {theme:?}"
        );
        assert_eq!(style.animation_time, TRANSITION_S);
        assert_eq!(style.spacing.button_padding, egui::vec2(12.0, 4.0));
        assert_eq!(
            style.text_styles[&egui::TextStyle::Small].size,
            TEXT_SM,
            "the 11px chrome text ladder"
        );
        assert_eq!(
            style.text_styles[&egui::TextStyle::Body].size,
            TEXT_MD
        );
    }
}

#[test]
fn every_icon_and_helper_renders() {
    assert_eq!(Icon::ALL.len(), 19, "icon inventory pinned");
    assert_eq!(ROW_H, 20.0, "list-row rhythm");
    let ctx = egui::Context::default();
    apply_style(&ctx);
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            for icon in Icon::ALL {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                paint_icon(ui.painter(), rect, icon, egui::Color32::WHITE);
            }
            let _ = icon_button(ui, Icon::Settings, "tooltip");
            let _ = primary_button(ui, "primary");
            let _ = pill(ui, "pill", egui::Color32::LIGHT_GREEN);
            section_label(ui, "SECTION");
            empty_state(ui, "nothing here");
            let (rect, response) = hover_row(ui);
            assert_eq!(rect.height(), ROW_H, "hover_row keeps the rhythm");
            assert!(!response.clicked(), "no click in a render pass");
            // CHG-192 vector glyph kit renders without fault.
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            paint_dot(ui.painter(), rect.center(), 3.0, egui::Color32::WHITE);
            paint_chevron(ui.painter(), rect, true, egui::Color32::WHITE);
            paint_chevron(ui.painter(), rect, false, egui::Color32::WHITE);
            paint_ellipsis(ui.painter(), rect, egui::Color32::WHITE);
            let _ = keycap(ui, "esc");
            let _ = card_frame(ui).show(ui, |ui| {
                ui.label("card");
            });
        });
        dim_backdrop(ctx, egui::Id::new("test-backdrop"));
    });
    output.textures_delta.clear();
    assert!(
        !output.shapes.is_empty(),
        "the render pass actually paints shapes"
    );
}
