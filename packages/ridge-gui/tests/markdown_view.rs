//! Markdown evidence (CHG-150, acceptance `markdown-view`).
//!
//! Real pulldown-cmark parsing: exact block AST assertions (heading levels,
//! bold/italic/inline code, fenced code with language + verbatim body,
//! nested ordered/unordered lists, links, quotes) plus an egui render smoke
//! over the parsed blocks. Pure logic — deterministic
//! (`-- --test-threads=1`).

use ridge_gui::markdown_view::{parse, render, Block, Inline};

#[test]
fn markdown_parses_and_renders_real_blocks() {
    let source = "\
# Title **bold**

A paragraph with *em*, `code`, and a [link](https://example.com/path).

## Sub

> quoted line

- one
- two
  - nested

1. first
2. second

```rust
fn main() { let x = 1; }
```

---

done
";
    let blocks = parse(source);

    // Walk the AST with exact expectations.
    let mut seen: Vec<&str> = Vec::new();
    for block in &blocks {
        match block {
            Block::Heading { level, spans } => {
                seen.push("heading");
                if *level == 1 {
                    // "Title **bold**" flattens to Title bold with a strong span.
                    let has_strong = spans
                        .iter()
                        .any(|span| matches!(span, Inline::Strong(text) if text == "bold"));
                    assert!(has_strong, "strong span inside heading: {spans:?}");
                }
                assert_eq!(*level, if seen.iter().filter(|s| **s == "heading").count() == 1 { 1 } else { 2 });
            }
            Block::Paragraph(spans) => {
                seen.push("paragraph");
                let _ = spans;
            }
            Block::Quote(inner) => {
                seen.push("quote");
                assert!(matches!(inner.first(), Some(Block::Paragraph(_))));
            }
            Block::List { ordered, items } => {
                seen.push(if *ordered { "ol" } else { "ul" });
                if !ordered {
                    assert_eq!(items.len(), 2);
                    // The nested list rides inside the second item's blocks.
                    let nested = items[1]
                        .iter()
                        .any(|block| matches!(block, Block::List { ordered: false, items } if items.len() == 1));
                    assert!(nested, "nested bullet list must be preserved");
                } else {
                    assert_eq!(items.len(), 2);
                }
            }
            Block::Code { language, code } => {
                seen.push("code");
                assert_eq!(language.as_deref(), Some("rust"));
                assert_eq!(code, "fn main() { let x = 1; }\n");
            }
            Block::Rule => seen.push("rule"),
        }
    }
    assert_eq!(
        seen,
        vec![
            "heading",
            "paragraph",
            "heading",
            "quote",
            "ul",
            "ol",
            "code",
            "rule",
            "paragraph"
        ],
        "block order must match the source document"
    );

    // Inline specifics in the first paragraph block (index 1).
    if let Block::Paragraph(spans) = &blocks[1] {
        assert!(spans
            .iter()
            .any(|span| matches!(span, Inline::Emphasis(text) if text == "em")));
        assert!(spans
            .iter()
            .any(|span| matches!(span, Inline::Code(text) if text == "code")));
        assert!(spans.iter().any(|span| matches!(
            span,
            Inline::Link { text, href }
                if text == "link" && href == "https://example.com/path"
        )));
    } else {
        panic!("block 1 must be a paragraph");
    }

    // Render smoke: every block renders without panicking in a live egui
    // context (the same widgets the preview panel uses).
    let ctx = eframe::egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            render(ui, &blocks);
        });
    });
    output.textures_delta.clear();
}
