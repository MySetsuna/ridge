//! Read-only Git/SCM panel (CHG-147).
//!
//! Reads go through the kernel's git surface (the same chain the CLI and
//! remote use). Fetching runs on one-shot background threads feeding a
//! bounded channel — the GUI thread never blocks on I/O. Write operations
//! and per-file diff views land in follow-up slices.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;

use ridge_core::commands::git::{BranchInfo, GitDiffSummary, ScmFile, ScmRepoStatus, StashEntry};
use ridge_kernel::client;
use ridge_kernel::registry::KernelEndpoint;

pub struct GitSnapshot {
    pub status: Option<ScmRepoStatus>,
    pub branches: Option<Vec<BranchInfo>>,
    pub stashes: Option<Vec<StashEntry>>,
    pub diff_summary: Option<GitDiffSummary>,
    pub error: Option<String>,
}

pub struct GitService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<GitSnapshot>>,
    pub path: String,
}

impl GitService {
    pub fn new(endpoint: KernelEndpoint, path: String) -> Self {
        Self {
            endpoint,
            rx: None,
            path,
        }
    }

    /// Kick a background read of the repo at `path` (or the current one).
    pub fn refresh(&mut self) {
        let endpoint = self.endpoint.clone();
        let path = self.path.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let status = client::read_domain_git_status(&endpoint, &path)
                .ok()
                .flatten();
            let is_repo = status.as_ref().map(|s| s.is_git_repo).unwrap_or(false);
            let (branches, stashes, diff_summary) = if is_repo {
                (
                    client::read_domain_git_branches(&endpoint, &path)
                        .ok()
                        .flatten(),
                    client::read_domain_git_stashes(&endpoint, &path)
                        .ok()
                        .flatten(),
                    client::read_domain_git_diff_summary(&endpoint, &path)
                        .ok()
                        .flatten(),
                )
            } else {
                (None, None, None)
            };
            let error = if status.is_none() {
                Some("git status unavailable".to_string())
            } else {
                None
            };
            let _ = tx.send(GitSnapshot {
                status,
                branches,
                stashes,
                diff_summary,
                error,
            });
        });
    }

    /// Non-blocking drain of the newest snapshot.
    pub fn poll(&mut self) -> Option<GitSnapshot> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(snapshot) = rx.try_recv() {
                latest = Some(snapshot);
            }
        }
        latest
    }

    /// Render the read-only panel body from the latest snapshot.
    pub fn draw(ui: &mut eframe::egui::Ui, snapshot: Option<&GitSnapshot>) {
        ui.heading("Git");
        let Some(snapshot) = snapshot else {
            ui.label("loading…");
            return;
        };
        if let Some(error) = &snapshot.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if let Some(status) = &snapshot.status {
            if !status.is_git_repo {
                ui.label("not a git repository");
                return;
            }
            ui.label(format!(
                "branch: {} (ahead {} / behind {})",
                status.current_branch.as_deref().unwrap_or("(detached)"),
                status.ahead,
                status.behind
            ));
            ui.separator();
            file_list(ui, "staged", &status.staged);
            file_list(ui, "changes", &status.changes);
            file_list(ui, "untracked", &status.untracked);
        }
        if let Some(summary) = &snapshot.diff_summary {
            ui.separator();
            ui.label(format!(
                "diff: +{} / -{}",
                summary.added, summary.removed
            ));
        }
        if let Some(branches) = &snapshot.branches {
            ui.separator();
            ui.label("branches");
            for branch in branches.iter().filter(|branch| !branch.is_remote) {
                let marker = if branch.is_current { "* " } else { "  " };
                ui.monospace(format!("{marker}{}", branch.name));
            }
        }
        if let Some(stashes) = &snapshot.stashes {
            if !stashes.is_empty() {
                ui.separator();
                ui.label(format!("stashes: {}", stashes.len()));
            }
        }
    }
}

fn file_list(ui: &mut eframe::egui::Ui, title: &str, files: &[ScmFile]) {
    if files.is_empty() {
        return;
    }
    ui.label(format!("{title} ({})", files.len()));
    for file in files.iter().take(32) {
        ui.monospace(format!("  {}", file.path));
    }
    if files.len() > 32 {
        ui.label(format!("  … {} more", files.len() - 32));
    }
}
