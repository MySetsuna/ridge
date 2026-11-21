//! Mobile layout evidence (CHG-178, acceptance `mobile_layout`): the
//! responsive seam's pure models — layout-mode thresholds, the bottom
//! navigation's section order and i18n key resolution in both locales,
//! and the equal-width nav-slot geometry. Pure model — deterministic
//! (`-- --test-threads=1`).

use ridge_gui::i18n::{set_locale, Locale};
use ridge_gui::mobile::{layout_mode, nav_slot, LayoutMode, MobileSection, MOBILE_WIDTH};

#[test]
fn layout_mode_thresholds() {
    assert_eq!(layout_mode(320.0), LayoutMode::Mobile);
    assert_eq!(layout_mode(MOBILE_WIDTH - 0.5), LayoutMode::Mobile);
    assert_eq!(layout_mode(MOBILE_WIDTH), LayoutMode::Desktop);
    assert_eq!(layout_mode(1280.0), LayoutMode::Desktop);
}

#[test]
fn nav_sections_stay_in_order_with_resolvable_labels() {
    let all = MobileSection::all();
    assert_eq!(
        all,
        [
            MobileSection::Terminal,
            MobileSection::Explorer,
            MobileSection::Git,
            MobileSection::Search,
            MobileSection::Settings,
        ]
    );
    for section in all {
        let key = section.nav_key();
        for locale in [Locale::Zh, Locale::En] {
            set_locale(locale);
            assert_ne!(
                ridge_gui::i18n::t(key),
                key,
                "nav key {key} must resolve under {locale:?}"
            );
        }
    }
}

#[test]
fn nav_slots_split_the_width_equally() {
    let (x, w) = nav_slot(0, 5, 320.0);
    assert_eq!((x, w), (0.0, 64.0));
    let (x, w) = nav_slot(4, 5, 320.0);
    assert_eq!((x, w), (256.0, 64.0));
    // Degenerate counts never divide by zero.
    let (_, w) = nav_slot(0, 0, 320.0);
    assert_eq!(w, 320.0);
}
