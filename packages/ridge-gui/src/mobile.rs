//! Mobile layout shell (CHG-178): the tauri-era phone remote shell's
//! responsive seam — pure layout-mode and section-routing models plus the
//! touch-geometry constants. Rendering lives in the app shell; this module
//! keeps the routing rules deterministic and testable.

/// Viewport width (CSS px) below which the mobile shell takes over.
pub const MOBILE_WIDTH: f32 = 640.0;

/// Bottom navigation band height.
pub const NAV_HEIGHT: f32 = 52.0;

/// Minimum touch target per the old shell's ergonomics.
pub const TOUCH_MIN: f32 = 44.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayoutMode {
    Desktop,
    Mobile,
}

/// The responsive layout mode for a viewport width.
pub fn layout_mode(width: f32) -> LayoutMode {
    if width < MOBILE_WIDTH {
        LayoutMode::Mobile
    } else {
        LayoutMode::Desktop
    }
}

/// The mobile shell's single-column sections.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MobileSection {
    Terminal,
    Explorer,
    Git,
    Search,
    Settings,
}

impl MobileSection {
    /// Nav order (left to right).
    pub fn all() -> [MobileSection; 5] {
        [
            MobileSection::Terminal,
            MobileSection::Explorer,
            MobileSection::Git,
            MobileSection::Search,
            MobileSection::Settings,
        ]
    }

    /// The nav label's i18n key.
    pub fn nav_key(self) -> &'static str {
        match self {
            MobileSection::Terminal => "mobile.nav_terminal",
            MobileSection::Explorer => "mobile.nav_explorer",
            MobileSection::Git => "mobile.nav_git",
            MobileSection::Search => "mobile.nav_search",
            MobileSection::Settings => "mobile.nav_settings",
        }
    }
}

/// Equal-width nav slots: `(x, width)` for `index` of `count`.
pub fn nav_slot(index: usize, count: usize, width: f32) -> (f32, f32) {
    let count = count.max(1) as f32;
    (index as f32 * width / count, width / count)
}
