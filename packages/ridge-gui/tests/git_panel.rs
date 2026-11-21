//! Git panel evidence (CHG-147 reads, CHG-174 staging round-trip).
//!
//! A real kernel plus a real git fixture repository (init, commit, modified
//! tracked file, untracked file, extra branch): the panel service reads
//! status/branches/diff summary/commits through the kernel's git surface on
//! a background thread (the refresh call returns without blocking). Writes
//! go through the typed mutate surface — stage then commit round-trips into
//! a clean tree with the new subject at the head of history. A non-repo
//! path yields the explicit empty state. Deterministic: `-- --test-threads=1`.

use std::process::Command;
use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::git_panel::{mutate_request, GitAction, GitService};

fn git(repo: &std::path::Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} must succeed");
}

fn fixture(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("ridge-git-panel-{name}-{}", uuid::Uuid::new_v4()));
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
    root
}

fn wait_snapshot(panel: &mut GitService) -> ridge_gui::git_panel::GitSnapshot {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(snapshot) = panel.poll() {
            return snapshot;
        }
        assert!(Instant::now() < deadline, "git snapshot deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn wait_mutation(panel: &mut GitService) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = panel.poll_mutation() {
            result.expect("mutation succeeds");
            return;
        }
        assert!(Instant::now() < deadline, "git mutation deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn mutate_requests_match_the_kernel_contract() {
    // The typed mutate surface: kebab-case operation tags, exact fields.
    let stage = mutate_request(&GitAction::Stage(vec!["a.txt".into()]), r"C:\repo").unwrap();
    assert_eq!(stage["operation"], "stage");
    assert_eq!(stage["repo_root"], r"C:\repo");
    assert_eq!(stage["paths"], serde_json::json!(["a.txt"]));
    let unstage = mutate_request(&GitAction::Unstage(vec!["a.txt".into()]), r"C:\repo").unwrap();
    assert_eq!(unstage["operation"], "unstage");
    let commit = mutate_request(
        &GitAction::Commit { message: "hi".into(), amend: true },
        r"C:\repo",
    )
    .unwrap();
    assert_eq!(commit["operation"], "commit");
    assert_eq!(commit["message"], "hi");
    assert_eq!(commit["amend"], true);
    let checkout = mutate_request(&GitAction::Checkout("feature".into()), r"C:\repo").unwrap();
    assert_eq!(checkout["operation"], "checkout");
    assert_eq!(checkout["branch"], "feature");
    // Refresh is a read — no mutate request.
    assert!(mutate_request(&GitAction::Refresh, r"C:\repo").is_none());
}

#[test]
fn git_panel_reads_a_real_repo_through_the_kernel() {
    let root = fixture("read");
    let repo = root.join("repo");

    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut git_panel = GitService::new(
        kernel.endpoint.clone(),
        repo.display().to_string(),
    );
    git_panel.refresh(); // must return immediately (background fetch)
    let snapshot = wait_snapshot(&mut git_panel);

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
    let commits = snapshot.commits.expect("commits present");
    assert!(
        commits.iter().any(|c| c.subject == "initial"),
        "history must carry the fixture commit"
    );

    // Non-repo path: explicit empty state, not a fake repo.
    let mut outside = GitService::new(
        kernel.endpoint.clone(),
        root.join("not-a-repo").display().to_string(),
    );
    outside.refresh();
    let empty = wait_snapshot(&mut outside);
    if let Some(empty_status) = empty.status {
        assert!(!empty_status.is_git_repo, "non-repo must read as empty state");
    }
}

#[test]
fn git_panel_stages_and_commits_through_the_kernel_mutate_surface() {
    let root = fixture("write");
    let repo = root.join("repo");

    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut git_panel = GitService::new(
        kernel.endpoint.clone(),
        repo.display().to_string(),
    );

    // Stage the modified tracked file → it must land in `staged`.
    assert!(git_panel.mutate(&GitAction::Stage(vec!["tracked.txt".into()])));
    wait_mutation(&mut git_panel);
    git_panel.refresh();
    let staged = wait_snapshot(&mut git_panel);
    let staged = staged.status.expect("status").staged;
    assert!(
        staged.iter().any(|f| f.path.contains("tracked.txt")),
        "staged list must carry tracked.txt: {staged:?}"
    );

    // Commit it → tree clean for tracked.txt and the subject at HEAD.
    assert!(git_panel.mutate(&GitAction::Commit {
        message: "second commit".into(),
        amend: false,
    }));
    wait_mutation(&mut git_panel);
    git_panel.refresh();
    let after = wait_snapshot(&mut git_panel);
    let status = after.status.expect("status");
    assert!(
        !status.staged.iter().any(|f| f.path.contains("tracked.txt")),
        "staged must be empty of tracked.txt after commit"
    );
    assert!(
        !status.changes.iter().any(|f| f.path.contains("tracked.txt")),
        "working tree must be clean for tracked.txt after commit"
    );
    assert!(
        status.untracked.iter().any(|f| f.path.contains("new.txt")),
        "the untracked file stays untouched by the commit"
    );
    let commits = after.commits.expect("commits");
    assert!(
        commits.iter().any(|c| c.subject == "second commit"),
        "history must carry the new commit: {:?}",
        commits.iter().map(|c| &c.subject).collect::<Vec<_>>()
    );
}
