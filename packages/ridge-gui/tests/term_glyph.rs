//! Terminal glyph evidence (CHG-171, acceptance `term-glyph`): with the
//! system font set registered, CJK codepoints rasterize to real ink — not
//! the notdef box the old font set produced. Deterministic:
//! `-- --test-threads=1`.

use ridge_term_font::GlyphRasterizer;

fn ink(glyph: &ridge_term_font::RasterizedGlyph) -> usize {
    glyph.rgba.iter().filter(|byte| **byte > 0).count()
}

#[test]
fn cjk_glyphs_rasterize_to_real_ink() {
    ridge_gui::term_view::ensure_fonts().expect("fonts registered");
    let mut rasterizer = GlyphRasterizer::new(24, 40).expect("rasterizer");

    // A common simplified-Chinese character must paint real ink.
    let cjk = rasterizer
        .rasterize("monospace", 24.0, 1.0, 0, "中")
        .expect("rasterize 中");
    assert!(ink(&cjk) > 50, "CJK glyph painted: {} ink", ink(&cjk));

    // A private-use codepoint stays notdef; the two bitmaps must differ,
    // proving the CJK ink comes from a CJK face and not the box glyph.
    let notdef = rasterizer
        .rasterize("monospace", 24.0, 1.0, 0, "\u{e000}")
        .expect("rasterize notdef");
    assert_ne!(cjk.rgba, notdef.rgba, "CJK is not the notdef box");
    assert_ne!(cjk.width, 0, "rasterized geometry present");

    // Latin keeps working after the CJK faces joined the registry.
    let latin = rasterizer
        .rasterize("monospace", 24.0, 1.0, 0, "A")
        .expect("rasterize A");
    assert!(ink(&latin) > 20, "latin glyph painted");
}
