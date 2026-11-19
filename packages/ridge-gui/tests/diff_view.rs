//! Diff evidence (CHG-152, acceptance `diff-view`).
//!
//! A real git fixture repo with a known edit through a real kernel: the
//! per-file unified diff arrives from the kernel git surface (working-tree
//! and staged states), parses into byte-exact hunks/lines, and renders.
//! Deterministic: `-- --test-threads=1`.

use std::process::Command;
use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::diff_view;
use ridge_gui::diff_view::{parse_unified_diff, DiffService, LineKind};

fn git(repo: &std::path::Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} must succeed");
}

fn wait_diff(service: &mut DiffService, what: &str) -> ridge_gui::diff_view::FileDiff {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll() {
            return result.expect("diff fetch");
        }
        assert!(Instant::now() < deadline, "{what} deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn diff_view_parses_real_hunks_exactly() {
    let root = std::env::temp_dir().join(format!("ridge-diff-{}", uuid::Uuid::new_v4()));
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).expect("repo dir");
    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["config", "user.name", "Ridge Test"]);
    git(&repo, &["config", "user.email", "ridge@test.invalid"]);
    std::fs::write(repo.join("file.txt"), "keep one\nold two\nkeep three\n").expect("seed");
    git(&repo, &["add", "file.txt"]);
    git(&repo, &["commit", "-m", "seed"]);
    // Known edit: replace "old two" with "new two" and append a line.
    std::fs::write(
        repo.join("file.txt"),
        "keep one\nnew two\nkeep three\nextra four\n",
    )
    .expect("edit");

    // Pure parser fixture first (hand-written unified diff).
    let synthetic = "--- a/x.txt\n+++ b/x.txt\n@@ -1,2 +1,2 @@\n alpha\n-beta\n+gamma\n";
    let parsed = parse_unified_diff(synthetic);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].path, "x.txt");
    assert_eq!(parsed[0].hunks.len(), 1);
    let hunk = &parsed[0].hunks[0];
    assert!(hunk.header.starts_with("@@ -1,2 +1,2 @@"));
    assert_eq!(
        hunk.lines
            .iter()
            .map(|line| (line.kind, line.text.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (LineKind::Context, "alpha"),
            (LineKind::Del, "beta"),
            (LineKind::Add, "gamma"),
        ]
    );

    // Real kernel fetch: working-tree diff carries the exact edit.
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut service = DiffService::new(kernel.endpoint.clone());
    service.fetch(
        repo.display().to_string(),
        "file.txt".to_string(),
        false,
    );
    let diff = wait_diff(&mut service, "worktree diff");
    assert_eq!(diff.path, "file.txt");
    let flat: Vec<(LineKind, &str)> = diff
        .hunks
        .iter()
        .flat_map(|hunk| hunk.lines.iter())
        .map(|line| (line.kind, line.text.as_str()))
        .collect();
    assert!(
        flat.contains(&(LineKind::Del, "old two")),
        "deleted line exact: {flat:?}"
    );
    assert!(
        flat.contains(&(LineKind::Add, "new two")),
        "added line exact: {flat:?}"
    );
    assert!(flat.contains(&(LineKind::Add, "extra four")));
    assert!(flat.contains(&(LineKind::Context, "keep one")));

    // Staged state: stage the edit, the staged diff must show the same lines
    // while the working-tree diff turns empty.
    git(&repo, &["add", "file.txt"]);
    service.fetch(repo.display().to_string(), "file.txt".to_string(), true);
    let staged = wait_diff(&mut service, "staged diff");
    assert!(staged
        .hunks
        .iter()
        .flat_map(|hunk| hunk.lines.iter())
        .any(|line| line.kind == LineKind::Add && line.text == "new two"));
    service.fetch(repo.display().to_string(), "file.txt".to_string(), false);
    let clean = wait_diff(&mut service, "clean worktree");
    assert!(
        clean.hunks.is_empty(),
        "working tree turns clean after staging"
    );

    // Render smoke over a parsed diff in a live egui context.
    let ctx = eframe::egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            diff_view::render(ui, &diff);
        });
    });
    output.textures_delta.clear();
}
