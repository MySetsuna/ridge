//! Git panel evidence (CHG-147, acceptance `git-panel`).
//!
//! A real kernel plus a real git fixture repository (init, commit, modified
//! tracked file, untracked file, extra branch): the panel service reads
//! status/branches/diff summary through the kernel's git surface on a
//! background thread (the refresh call returns without blocking). A non-repo
//! path yields the explicit empty state. Deterministic: `-- --test-threads=1`.

use std::process::Command;
use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::git_panel::GitService;

fn git(repo: &std::path::Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} must succeed");
}

#[test]
fn git_panel_reads_a_real_repo_through_the_kernel() {
    let root = std::env::temp_dir().join(format!("ridge-git-panel-{}", uuid::Uuid::new_v4()));
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).expect("repo dir");
    git(&repo, &["init", "-b", "main"]);
    git(&repo, &["config", "user.name", "Ridge Test"]);
    git(&repo, &["config", "user.email", "ridge@test.invalid"]);
    std::fs::write(repo.join("tracked.txt"), "one\n").expect("tracked file");
    git(&repo, &["add", "tracked.txt"]);
    git(&repo, &["commit", "-m", "initial"]);
    // Working-tree state: one modified tracked file and one untracked file.
    std::fs::write(repo.join("tracked.txt"), "one\ntwo\n").expect("modify");
    std::fs::write(repo.join("new.txt"), "fresh\n").expect("untracked");
    git(&repo, &["branch", "feature"]);

    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut git_panel = GitService::new(
        kernel.endpoint.clone(),
        repo.display().to_string(),
    );
    git_panel.refresh(); // must return immediately (background fetch)
    let deadline = Instant::now() + Duration::from_secs(15);
    let snapshot = loop {
        if let Some(snapshot) = git_panel.poll() {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "git snapshot deadline");
        std::thread::sleep(Duration::from_millis(25));
    };

    let status = snapshot.status.expect("status present");
    assert!(status.is_git_repo, "fixture must be a git repo");
    assert_eq!(status.current_branch.as_deref(), Some("main"));
    let changes: Vec<String> = status.changes.iter().map(|f| f.path.clone()).collect();
    let untracked: Vec<String> = status.untracked.iter().map(|f| f.path.clone()).collect();
    assert!(
        changes.iter().any(|p| p.contains("tracked.txt")),
        "modified tracked file must appear in changes: {changes:?}"
    );
    assert!(
        untracked.iter().any(|p| p.contains("new.txt")),
        "untracked file must appear: {untracked:?}"
    );
    let branches = snapshot.branches.expect("branches present");
    let names: Vec<&str> = branches.iter().map(|b| b.name.as_str()).collect();
    assert!(names.contains(&"main"), "branch list has main: {names:?}");
    assert!(names.contains(&"feature"), "branch list has feature: {names:?}");
    assert!(
        branches
            .iter()
            .any(|b| b.name == "main" && b.is_current),
        "main must be marked current"
    );
    let summary = snapshot.diff_summary.expect("diff summary present");
    assert!(
        summary.added + summary.removed > 0,
        "the working-tree edit must show up in the diff summary"
    );

    // Non-repo path: explicit empty state, not a fake repo.
    let mut outside = GitService::new(
        kernel.endpoint.clone(),
        root.join("not-a-repo").display().to_string(),
    );
    outside.refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    let empty = loop {
        if let Some(snapshot) = outside.poll() {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "empty snapshot deadline");
        std::thread::sleep(Duration::from_millis(25));
    };
    if let Some(empty_status) = empty.status {
        assert!(!empty_status.is_git_repo, "non-repo must read as empty state");
    }
}
