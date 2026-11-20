//! Editor slice 2 evidence (CHG-154, acceptance `editor-replace`).
//!
//! Replace semantics are exact (case sensitivity, multiple occurrences with
//! counts, no-match and empty-pattern safety), and the syntax-highlighted
//! editor body renders with the syntect layouter in a live egui context.
//! Pure logic + render smoke — deterministic (`-- --test-threads=1`).

use ridge_gui::editor::{draw_editor_body, language_for, replace_all, EditorDoc};

#[test]
fn replace_all_is_exact_and_safe() {
    // Case-insensitive multi-replacement with exact count.
    let (text, count) = replace_all("Foo foo FOO foo", "foo", "bar", false);
    assert_eq!(count, 4);
    assert_eq!(text, "bar bar bar bar");

    // Case-sensitive: only the exact case matches.
    let (text, count) = replace_all("Foo foo FOO foo", "foo", "bar", true);
    assert_eq!(count, 2);
    assert_eq!(text, "Foo bar FOO bar");

    // No match: text untouched, count zero.
    let (text, count) = replace_all("unchanged", "zzz", "yyy", false);
    assert_eq!(count, 0);
    assert_eq!(text, "unchanged");

    // Empty pattern: never a destructive surprise.
    let (text, count) = replace_all("keep me", "", "boom", true);
    assert_eq!(count, 0);
    assert_eq!(text, "keep me");

    // Replacement containing the pattern must not loop forever.
    let (text, count) = replace_all("aa", "a", "aa", true);
    assert_eq!(count, 2);
    assert_eq!(text, "aaaa");

    // Multi-line document replacement.
    let source = "fn main() {}\nfn helper() {}\nfn main() {}\n";
    let (text, count) = replace_all(source, "fn main", "fn renamed", true);
    assert_eq!(count, 2);
    assert_eq!(
        text,
        "fn renamed() {}\nfn helper() {}\nfn renamed() {}\n"
    );
}

#[test]
fn languages_follow_extensions() {
    assert_eq!(language_for("src/main.rs"), "rust");
    assert_eq!(language_for("app.ts"), "javascript");
    assert_eq!(language_for("data.json"), "json");
    assert_eq!(language_for("README.md"), "markdown");
    assert_eq!(language_for("noext"), "plain text");
}

#[test]
fn highlighted_editor_body_renders() {
    let mut doc = EditorDoc {
        path: "demo.rs".to_string(),
        content: "fn main() {\n    let value = 42; // comment\n}\n".to_string(),
        base_sha: String::new(),
        base_content: "fn main() {\n    let value = 42; // comment\n}\n".to_string(),
        is_binary: false,
    };
    let ctx = eframe::egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            let response = draw_editor_body(ui, &mut doc);
            assert!(!response.changed(), "render-only smoke must not edit");
        });
    });
    output.textures_delta.clear();
    assert_eq!(
        doc.content,
        "fn main() {\n    let value = 42; // comment\n}\n",
        "content must survive rendering"
    );
}
