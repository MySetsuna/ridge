//! Git/SCM panel (CHG-147 reads, CHG-174 staging + history graph).
//!
//! Reads go through the kernel's git surface (the same chain the CLI and
//! remote use) on one-shot background threads — the GUI thread never
//! blocks on I/O. Writes go through the kernel's typed `git/mutate` enum
//! (stage / unstage / commit / checkout — arbitrary git argv never crosses
//! the domain boundary), also off-thread, with a completion signal the app
//! turns into a refresh. The history section renders the tauri-era
//! `gitGraphLayout` lane graph over `git read commits`.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use serde_json::{json, Value};

use ridge_core::commands::git::{BranchInfo, CommitNode, GitDiffSummary, ScmRepoStatus, StashEntry};
use ridge_kernel::client;
use ridge_kernel::registry::KernelEndpoint;

use crate::git_graph::{self, GraphCommit, GraphOptions};

/// Newest-first commits fetched per refresh.
const HISTORY_LIMIT: u32 = 200;

pub struct GitSnapshot {
    pub status: Option<ScmRepoStatus>,
    pub branches: Option<Vec<BranchInfo>>,
    pub stashes: Option<Vec<StashEntry>>,
    pub diff_summary: Option<GitDiffSummary>,
    pub commits: Option<Vec<CommitNode>>,
    pub error: Option<String>,
}

/// User intents from the SCM panel — the finite mutation set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitAction {
    Stage(Vec<String>),
    Unstage(Vec<String>),
    Commit { message: String, amend: bool },
    Checkout(String),
    Refresh,
}

/// The request body for the kernel's typed `git/mutate` surface. Pure so
/// the kebab-case operation contract is testable; `Refresh` maps to none.
pub fn mutate_request(action: &GitAction, repo_root: &str) -> Option<Value> {
    match action {
        GitAction::Stage(paths) => Some(json!({
            "operation": "stage",
            "repo_root": repo_root,
            "paths": paths,
        })),
        GitAction::Unstage(paths) => Some(json!({
            "operation": "unstage",
            "repo_root": repo_root,
            "paths": paths,
        })),
        GitAction::Commit { message, amend } => Some(json!({
            "operation": "commit",
            "repo_root": repo_root,
            "message": message,
            "amend": amend,
        })),
        GitAction::Checkout(branch) => Some(json!({
            "operation": "checkout",
            "repo_root": repo_root,
            "branch": branch,
        })),
        GitAction::Refresh => None,
    }
}

/// Commit topology extracted for the graph layout.
pub fn graph_commits(commits: &[CommitNode]) -> Vec<GraphCommit> {
    commits
        .iter()
        .map(|commit| GraphCommit {
            hash: commit.hash.clone(),
            parents: commit.parents.clone(),
        })
        .collect()
}

/// Panel editing state (the commit box).
#[derive(Default)]
pub struct GitPanelState {
    pub commit_message: String,
    pub amend: bool,
}

pub struct GitService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<GitSnapshot>>,
    mutation_rx: Option<Receiver<Result<(), String>>>,
    pub path: String,
}

impl GitService {
    pub fn new(endpoint: KernelEndpoint, path: String) -> Self {
        Self {
            endpoint,
            rx: None,
            mutation_rx: None,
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
            let (branches, stashes, diff_summary, commits) = if is_repo {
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
                    client::read_domain_git_commits(&endpoint, &path, 0, HISTORY_LIMIT)
                        .ok()
                        .flatten(),
                )
            } else {
                (None, None, None, None)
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
                commits,
                error,
            });
        });
    }

    /// Fire a mutation off-thread. Returns false for non-mutations
    /// (`Refresh`) — the caller refreshes directly.
    pub fn mutate(&mut self, action: &GitAction) -> bool {
        let Some(request) = mutate_request(action, &self.path) else {
            return false;
        };
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.mutation_rx = Some(rx);
        std::thread::spawn(move || {
            let result = client::mutate_domain_git(&endpoint, &request)
                .map(|_| ())
                .map_err(|error| error.to_string());
            let _ = tx.send(result);
        });
        true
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

    /// Non-blocking drain of the newest mutation outcome.
    pub fn poll_mutation(&mut self) -> Option<Result<(), String>> {
        let mut latest = None;
        if let Some(rx) = &self.mutation_rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }

    /// Render the panel body; returns the intents the user triggered.
    pub fn draw(
        ui: &mut egui::Ui,
        snapshot: Option<&GitSnapshot>,
        state: &mut GitPanelState,
    ) -> Vec<GitAction> {
        let mut actions = Vec::new();
        ui.heading("Git");
        if ui.small_button("refresh").clicked() {
            actions.push(GitAction::Refresh);
        }
        let Some(snapshot) = snapshot else {
            ui.label("loading…");
            return actions;
        };
        if let Some(error) = &snapshot.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if let Some(status) = &snapshot.status {
            if !status.is_git_repo {
                ui.label("not a git repository");
                return actions;
            }
            ui.label(format!(
                "branch: {} (ahead {} / behind {})",
                status.current_branch.as_deref().unwrap_or("(detached)"),
                status.ahead,
                status.behind
            ));
            ui.separator();
            // Commit box (the old SourceControl commit row).
            ui.horizontal(|ui| {
                ui.label("message:");
                ui.add(
                    egui::TextEdit::multiline(&mut state.commit_message)
                        .desired_rows(2)
                        .desired_width(240.0)
                        .hint_text("commit message"),
                );
            });
            ui.horizontal(|ui| {
                let can_commit = !state.commit_message.trim().is_empty() || state.amend;
                if ui
                    .add_enabled(can_commit, egui::Button::new("commit"))
                    .clicked()
                {
                    actions.push(GitAction::Commit {
                        message: state.commit_message.trim().to_string(),
                        amend: state.amend,
                    });
                    state.commit_message.clear();
                    state.amend = false;
                }
                ui.checkbox(&mut state.amend, "amend");
            });
            ui.separator();
            for (title, files, stage) in [
                ("changes", &status.changes, true),
                ("untracked", &status.untracked, true),
                ("staged", &status.staged, false),
            ] {
                if files.is_empty() {
                    continue;
                }
                ui.label(format!("{title} ({})", files.len()));
                for file in files.iter().take(64) {
                    ui.horizontal(|ui| {
                        ui.monospace(&file.path);
                        let (label, action) = if stage {
                            (
                                "+",
                                GitAction::Stage(vec![file.path.clone()]),
                            )
                        } else {
                            (
                                "−",
                                GitAction::Unstage(vec![file.path.clone()]),
                            )
                        };
                        if ui.small_button(label).clicked() {
                            actions.push(action);
                        }
                    });
                }
                if files.len() > 64 {
                    ui.label(format!("  … {} more", files.len() - 64));
                }
                ui.add_space(4.0);
            }
        }
        if let Some(summary) = &snapshot.diff_summary {
            ui.separator();
            ui.label(format!("diff: +{} / -{}", summary.added, summary.removed));
        }
        if let Some(branches) = &snapshot.branches {
            ui.separator();
            ui.label("branches");
            for branch in branches.iter().filter(|branch| !branch.is_remote) {
                ui.horizontal(|ui| {
                    let marker = if branch.is_current { "* " } else { "  " };
                    ui.monospace(format!("{marker}{}", branch.name));
                    if !branch.is_current && ui.small_button("checkout").clicked() {
                        actions.push(GitAction::Checkout(branch.name.clone()));
                    }
                });
            }
        }
        if let Some(stashes) = &snapshot.stashes {
            if !stashes.is_empty() {
                ui.separator();
                ui.label(format!("stashes: {}", stashes.len()));
            }
        }
        // History: the tauri-era lane graph; commit rows overlay the dot
        // rows so text stays dot-aligned.
        if let Some(commits) = &snapshot.commits {
            ui.separator();
            ui.label(format!("history ({})", commits.len()));
            let layout = git_graph::layout_graph(
                &graph_commits(commits),
                GraphOptions::default(),
                None,
            );
            let (graph_rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(layout.width), layout.total_height),
                egui::Sense::hover(),
            );
            git_graph::paint_graph(ui, graph_rect, &layout);
            for (index, commit) in commits.iter().enumerate() {
                let Some(dot) = layout.dots.get(index) else {
                    continue;
                };
                let row_rect = egui::Rect::from_min_max(
                    egui::pos2(
                        graph_rect.min.x + layout.width + 6.0,
                        graph_rect.min.y + dot.cy - layout.row_height * 0.5,
                    ),
                    egui::pos2(
                        graph_rect.max.x,
                        graph_rect.min.y + dot.cy + layout.row_height * 0.5,
                    ),
                );
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(row_rect),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(commit.subject.as_str())
                                    .size(11.0)
                                    .strong(),
                            );
                            let date = commit.date.split(' ').next().unwrap_or(&commit.date);
                            ui.label(
                                egui::RichText::new(format!("{} · {}", commit.author, date))
                                    .size(10.0)
                                    .weak(),
                            );
                            for decoration in &commit.refs {
                                ui.label(
                                    egui::RichText::new(decoration)
                                        .size(9.0)
                                        .color(ui.visuals().hyperlink_color),
                                );
                            }
                        });
                    },
                );
            }
        }
        actions
    }
}
