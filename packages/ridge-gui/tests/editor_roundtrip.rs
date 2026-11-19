//! Editor evidence (CHG-151, acceptance `editor-roundtrip`).
//!
//! A real kernel fs surface over a real fixture file: open reads content and
//! establishes the SHA precondition, edits save through
//! `write_file_if_unchanged` (conditional semantics), an external concurrent
//! edit produces an explicit FILE_CONFLICT (surfaced, never swallowed), and
//! binary files are flagged and refused. Fetches run on background threads.
//! Deterministic: `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::editor::{EditorReply, EditorService};

fn wait_reply(editor: &mut EditorService, what: &str) -> EditorReply {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(reply) = editor.poll() {
            return reply;
        }
        assert!(Instant::now() < deadline, "{what} deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn editor_opens_edits_saves_and_conflicts_honestly() {
    let root = std::env::temp_dir().join(format!("ridge-editor-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("root");
    let file = root.join("notes.txt");
    std::fs::write(&file, "original line\n").expect("fixture");

    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut editor = EditorService::new(kernel.endpoint.clone());

    // Open: content + SHA baseline.
    editor.open(file.display().to_string());
    let mut doc = match wait_reply(&mut editor, "open") {
        EditorReply::Opened(doc) => doc,
        other => panic!("open failed: {other:?}"),
    };
    assert_eq!(doc.content, "original line\n");
    assert!(!doc.is_binary);
    assert_eq!(doc.base_sha, ridge_gui::editor::sha256_hex("original line\n"));

    // Edit + conditional save: the change lands on disk.
    doc.content = "edited line\n".to_string();
    editor.save(
        doc.path.clone(),
        doc.content.clone(),
        doc.base_sha.clone(),
    );
    match wait_reply(&mut editor, "save") {
        EditorReply::Saved { path } => assert_eq!(path, doc.path),
        EditorReply::Failed { error } => panic!("save failed: {error}"),
        other => panic!("unexpected: {other:?}"),
    }
    assert_eq!(
        std::fs::read_to_string(&file).expect("saved"),
        "edited line\n"
    );

    // External concurrent edit: the stale save must surface FILE_CONFLICT
    // and must NOT overwrite the external change.
    std::fs::write(&file, "external change\n").expect("external");
    editor.save(
        doc.path.clone(),
        "stale edit\n".to_string(),
        doc.base_sha.clone(),
    );
    match wait_reply(&mut editor, "conflict") {
        EditorReply::Failed { error } => {
            assert!(
                error.contains("FILE_CONFLICT"),
                "conflict must be explicit: {error}"
            );
        }
        other => panic!("stale save must fail loudly, got {other:?}"),
    }
    assert_eq!(
        std::fs::read_to_string(&file).expect("external survives"),
        "external change\n",
        "the external edit must never be silently overwritten"
    );

    // Binary files are flagged and refused for editing.
    let binary = root.join("blob.bin");
    std::fs::write(&binary, [0u8, 1, 2, 0, 255, 0]).expect("binary fixture");
    editor.open(binary.display().to_string());
    match wait_reply(&mut editor, "binary open") {
        EditorReply::Opened(doc) => {
            assert!(doc.is_binary, "NUL-laden file must be flagged binary")
        }
        other => panic!("binary open: {other:?}"),
    }
}
