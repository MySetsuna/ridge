//! Lucide icon path data (lucide-svelte v1.0.1 — ISC; extracted
//! verbatim from the community library's icon nodes). 24×24 grid SVG
//! path strings; multi-path icons join with `|`. Rect/circle/line nodes
//! normalize to paths. Keyed by the lucide source name — this is the
//! community-shared vector source the chrome paints from: regular
//! geometry, one stroke language.

/// Lucide source name → path data.
pub const ICON_PATHS: &[(&str, &str)] = &[
    ("x", "M18 6 6 18|m6 6 12 12"),
    ("plus", "M5 12h14|M12 5v14"),
    ("minus", "M5 12h14"),
    ("settings", "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915|M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0"),
    ("search", "m21 21-4.34-4.34|M3 11a8 8 0 1 0 16 0a8 8 0 1 0 -16 0"),
    ("folder", "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"),
    ("git-branch", "M15 6a9 9 0 0 0-9 9V3|M15 6a3 3 0 1 0 6 0a3 3 0 1 0 -6 0|M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0"),
    ("terminal", "M12 19h8|m4 17 6-6-6-6"),
    ("columns-2", "M3 3h18v18h-18Z|M12 3v18"),
    ("rows-2", "M3 3h18v18h-18Z|M3 12h18"),
    ("file-diff", "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z|M9 10h6|M12 13V7|M9 17h6"),
    ("file-text", "M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z|M14 2v5a1 1 0 0 0 1 1h5|M10 9H8|M16 13H8|M16 17H8"),
    ("users", "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2|M16 3.128a4 4 0 0 1 0 7.744|M22 21v-2a4 4 0 0 0-3-3.87|M5 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0"),
    ("server", "M2 2h20v8h-20Z|M2 14h20v8h-20Z|M6 6L6.01 6|M6 18L6.01 18"),
    ("pencil", "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z|m15 5 4 4"),
    ("trash-2", "M10 11v6|M14 11v6|M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6|M3 6h18|M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"),
    ("check", "M20 6 9 17l-5-5"),
    ("refresh-cw", "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8|M21 3v5h-5|M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16|M8 16H3v5"),
    ("layout-grid", "M3 3h7v7h-7Z|M14 3h7v7h-7Z|M14 14h7v7h-7Z|M3 14h7v7h-7Z"),
];

/// Extra glyph paths used by the glyph kit (chevrons, ellipsis).
pub const GLYPH_PATHS: &[(&str, &str)] = &[
    ("chevron-right", "m9 18 6-6-6-6"),
    ("ellipsis", "M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0|M18 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0|M4 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0"),
];

/// The path data for an icon name (empty when unknown).
pub fn path_for(name: &str) -> &'static str {
    ICON_PATHS
        .iter()
        .chain(GLYPH_PATHS.iter())
        .find(|(key, _)| *key == name)
        .map(|(_, data)| *data)
        .unwrap_or("")
}
