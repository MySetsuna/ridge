//! Shape evidence (CHG-183, acceptance `shape_glyph`): box-drawing and
//! CJK glyphs stay contiguous and unclipped across the supported font
//! sizes and densities — pinning the font-size scaling seam and the
//! atlas slot capacity boundary. Deterministic:
//! `-- --test-threads=1`.

use ridge_term_font::GlyphRasterizer;

/// The atlas slot floors every glyph must fit (gpu_context contract).
const SLOT_W: u16 = 64;
const SLOT_H: u16 = 96;

fn ink(glyph: &ridge_term_font::RasterizedGlyph) -> usize {
    glyph.rgba.iter().filter(|byte| **byte > 0).count()
}

fn at(glyph: &ridge_term_font::RasterizedGlyph, x: u16, y: u16) -> u8 {
    glyph.rgba[(y as usize * glyph.width as usize + x as usize) * 4]
}

#[test]
fn glyphs_never_exceed_the_atlas_slots() {
    ridge_gui::term_view::ensure_fonts().expect("fonts registered");
    let mut rasterizer = GlyphRasterizer::new(SLOT_W, SLOT_H).expect("rasterizer");
    for (size, dpr) in [(8.0, 1.0), (14.0, 1.0), (20.0, 1.0), (32.0, 1.0), (14.0, 2.0), (32.0, 2.0)]
    {
        for text in ["─", "│", "┌", "┼", "中", "A"] {
            let glyph = rasterizer
                .rasterize("monospace", size, dpr, 0, text)
                .unwrap_or_else(|error| panic!("{text} @{size}x{dpr}: {error}"));
            assert!(
                glyph.width <= SLOT_W && glyph.height <= SLOT_H,
                "{text} @{size}x{dpr} rasterized {}x{} — exceeds the {}x{} slot (clipped)",
                glyph.width,
                glyph.height,
                SLOT_W,
                SLOT_H
            );
            assert!(ink(&glyph) > 0, "{text} @{size}x{dpr} paints ink");
        }
    }
}

#[test]
fn box_drawing_stays_contiguous_across_sizes() {
    ridge_gui::term_view::ensure_fonts().expect("fonts registered");
    let mut rasterizer = GlyphRasterizer::new(SLOT_W, SLOT_H).expect("rasterizer");
    for (size, dpr) in [(8.0, 1.0), (14.0, 1.0), (20.0, 1.0), (32.0, 2.0)] {
        // '─' must reach both horizontal edges of its ink extent on the
        // stroke row (no broken rule).
        let h = rasterizer
            .rasterize("monospace", size, dpr, 0, "─")
            .expect("rasterize ─");
        assert!(h.width >= 2, "rule has width @{size}x{dpr}");
        let row = h.height / 2;
        assert!(
            at(&h, 0, row) > 0 && at(&h, h.width - 1, row) > 0,
            "─ is edge-to-edge on its stroke row @{size}x{dpr}"
        );
        // '│' must reach both vertical edges of its ink extent.
        let v = rasterizer
            .rasterize("monospace", size, dpr, 0, "│")
            .expect("rasterize │");
        assert!(v.height >= 2, "rule has height @{size}x{dpr}");
        let col = v.width / 2;
        assert!(
            at(&v, col, 0) > 0 && at(&v, col, v.height - 1) > 0,
            "│ is edge-to-edge on its stroke column @{size}x{dpr}"
        );
    }
}
