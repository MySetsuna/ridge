//! Layout-shell evidence (CHG-187, acceptance `layout_shell`): the
//! activity-rail section model and the sidebar width rules (default
//! 288, hard floor 160, 80% viewport cap, sub-20px collapse) — the old
//! grip semantics as pure functions. Deterministic:
//! `-- --test-threads=1`.

use ridge_gui::app::{
    clamp_sidebar_width, collapses_at, SidebarSection, SIDEBAR_DEFAULT_W,
};
use ridge_gui::i18n::{set_locale, Locale};

#[test]
fn sidebar_width_rules_match_the_old_grip() {
    assert_eq!(SIDEBAR_DEFAULT_W, 288.0, "the old default");
    // Normal widths clamp between 160 and 80% of the viewport.
    assert_eq!(clamp_sidebar_width(300.0, 1200.0), 300.0);
    assert_eq!(clamp_sidebar_width(50.0, 1200.0), 160.0, "hard floor");
    assert_eq!(clamp_sidebar_width(1000.0, 1200.0), 960.0, "80% cap");
    // Narrow viewports never squeeze the floor away.
    assert_eq!(clamp_sidebar_width(500.0, 100.0), 160.0);
    // A sub-20px drag collapses the bar.
    assert!(collapses_at(19.9));
    assert!(!collapses_at(20.0));
}

#[test]
fn rail_sections_stay_in_order_with_resolvable_tooltips() {
    assert_eq!(
        SidebarSection::all(),
        [
            SidebarSection::Files,
            SidebarSection::Search,
            SidebarSection::Git,
            SidebarSection::Agents,
            SidebarSection::Hosts,
        ]
    );
    for section in SidebarSection::all() {
        let key = section.nav_key();
        for locale in [Locale::Zh, Locale::En] {
            set_locale(locale);
            assert_ne!(
                ridge_gui::i18n::t(key),
                key,
                "rail tooltip {key} must resolve under {locale:?}"
            );
        }
    }
}
