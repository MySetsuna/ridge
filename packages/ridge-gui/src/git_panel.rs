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
    /// Detached checkout of a commit (the old commit-menu item).
    CheckoutDetached(String),
    /// Inline branch creation (Checkout{create}).
    CreateBranch { name: String, base: Option<String> },
    /// Tag creation (the old commit-menu item).
    CreateTag { name: String, hash: Option<String> },
    CherryPick(String),
    Revert(String),
    Reset { hash: String, mode: String },
    /// Discard working-tree changes in these paths (destructive: the app
    /// confirms first).
    Discard(Vec<String>),
    /// Delete untracked files (destructive: the app confirms first).
    CleanUntracked(Vec<String>),
    StashPush,
    StashApply(String),
    StashPop(String),
    StashDrop(String),
    Fetch,
    Pull,
    Push,
    Sync,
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
        // Detached checkout reuses the checkout op with the hash as ref.
        GitAction::CheckoutDetached(hash) => Some(json!({
            "operation": "checkout",
            "repo_root": repo_root,
            "branch": hash,
        })),
        GitAction::CreateBranch { name, base } => Some(json!({
            "operation": "checkout",
            "repo_root": repo_root,
            "branch": name,
            "create": true,
            "base": base,
        })),
        GitAction::CreateTag { name, hash } => Some(json!({
            "operation": "create_tag",
            "repo_root": repo_root,
            "name": name,
            "hash": hash,
        })),
        GitAction::CherryPick(hash) => Some(json!({
            "operation": "cherry_pick",
            "repo_root": repo_root,
            "hash": hash,
        })),
        GitAction::Revert(hash) => Some(json!({
            "operation": "revert",
            "repo_root": repo_root,
            "hash": hash,
        })),
        GitAction::Reset { hash, mode } => Some(json!({
            "operation": "reset",
            "repo_root": repo_root,
            "hash": hash,
            "mode": mode,
        })),
        GitAction::Discard(paths) => Some(json!({
            "operation": "discard",
            "repo_root": repo_root,
            "paths": paths,
        })),
        GitAction::CleanUntracked(paths) => Some(json!({
            "operation": "clean_untracked",
            "repo_root": repo_root,
            "paths": paths,
        })),
        GitAction::StashPush => Some(json!({
            "operation": "stash_push",
            "repo_root": repo_root,
        })),
        GitAction::StashApply(reference) => Some(json!({
            "operation": "stash_apply",
            "repo_root": repo_root,
            "reference": reference,
        })),
        GitAction::StashPop(reference) => Some(json!({
            "operation": "stash_pop",
            "repo_root": repo_root,
            "reference": reference,
        })),
        GitAction::StashDrop(reference) => Some(json!({
            "operation": "stash_drop",
            "repo_root": repo_root,
            "reference": reference,
        })),
        GitAction::Fetch => Some(json!({ "operation": "fetch", "repo_root": repo_root })),
        GitAction::Pull => Some(json!({ "operation": "pull", "repo_root": repo_root })),
        GitAction::Push => Some(json!({ "operation": "push", "repo_root": repo_root })),
        GitAction::Sync => Some(json!({ "operation": "sync", "repo_root": repo_root })),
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

/// Panel editing state (the commit box + CHG-194 prompts and find).
#[derive(Default)]
pub struct GitPanelState {
    pub commit_message: String,
    pub amend: bool,
    pub prompt: Option<crate::git_menus::PromptKind>,
    pub prompt_draft: String,
    pub find: crate::git_menus::FindState,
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
        ui.heading(crate::i18n::t("git.title"));
        if ui.small_button(crate::i18n::t("git.refresh")).clicked() {
            actions.push(GitAction::Refresh);
        }
        let Some(snapshot) = snapshot else {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new());
                ui.label(crate::i18n::t("git.loading"));
            });
            return actions;
        };
        if let Some(error) = &snapshot.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if let Some(status) = &snapshot.status {
            if !status.is_git_repo {
                ui.label(crate::i18n::t("git.not_repo"));
                return actions;
            }
            ui.label(crate::i18n::t_fmt(
                "git.branch_fmt",
                &[
                    (
                        "branch",
                        status.current_branch.as_deref().unwrap_or("(detached)"),
                    ),
                    ("ahead", &status.ahead.to_string()),
                    ("behind", &status.behind.to_string()),
                ],
            ));
            ui.separator();
            // Commit box (the old SourceControl commit row).
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("git.message"));
                ui.add(
                    egui::TextEdit::multiline(&mut state.commit_message)
                        .desired_rows(2)
                        .desired_width(240.0)
                        .hint_text(crate::i18n::t("git.message_hint")),
                );
            });
            ui.horizontal(|ui| {
                let can_commit = !state.commit_message.trim().is_empty() || state.amend;
                if ui
                    .add_enabled(can_commit, egui::Button::new(crate::i18n::t("git.commit")))
                    .clicked()
                {
                    actions.push(GitAction::Commit {
                        message: state.commit_message.trim().to_string(),
                        amend: state.amend,
                    });
                    state.commit_message.clear();
                    state.amend = false;
                }
                ui.checkbox(&mut state.amend, crate::i18n::t("git.amend"));
            });
            ui.separator();
            for (title, files, stage) in [
                ("git.changes", &status.changes, true),
                ("git.untracked", &status.untracked, true),
                ("git.staged", &status.staged, false),
            ] {
                if files.is_empty() {
                    continue;
                }
                // Group header with the old batch actions (CHG-194).
                let items: &[_] = if title == "git.staged" {
                    crate::git_menus::staged_header_items()
                } else if title == "git.changes" {
                    crate::git_menus::changes_header_items()
                } else {
                    crate::git_menus::untracked_header_items()
                };
                ui.horizontal(|ui| {
                    ui.label(format!("{} ({})", crate::i18n::t(title), files.len()));
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            for (key, batch) in items {
                                if ui.small_button(crate::i18n::t(key)).clicked() {
                                    let paths: Vec<String> =
                                        files.iter().map(|f| f.path.clone()).collect();
                                    actions.push(match batch {
                                        crate::git_menus::GroupAction::StageAll => {
                                            GitAction::Stage(paths)
                                        }
                                        crate::git_menus::GroupAction::UnstageAll => {
                                            GitAction::Unstage(paths)
                                        }
                                        crate::git_menus::GroupAction::DiscardAll => {
                                            GitAction::Discard(paths)
                                        }
                                        crate::git_menus::GroupAction::DeleteUntracked => {
                                            GitAction::CleanUntracked(paths)
                                        }
                                    });
                                }
                            }
                        },
                    );
                });
                for file in files.iter().take(64) {
                    // CHG-185: hover rows + icon stage/unstage.
                    let (rect, response) = crate::ui_kit::hover_row(ui);
                    let action = if stage {
                        GitAction::Stage(vec![file.path.clone()])
                    } else {
                        GitAction::Unstage(vec![file.path.clone()])
                    };
                    let mut clicked = response.clicked();
                    let mut destructive: Option<GitAction> = None;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(&file.path)
                                    .size(crate::ui_kit::TEXT_SM)
                                    .monospace(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // Destructive per-file ops (CHG-194).
                                    if title == "git.changes"
                                        && ui
                                            .small_button(crate::i18n::t("git.discard"))
                                            .clicked()
                                    {
                                        destructive = Some(GitAction::Discard(vec![
                                            file.path.clone(),
                                        ]));
                                    }
                                    if title == "git.untracked"
                                        && ui
                                            .small_button(crate::i18n::t("git.delete"))
                                            .clicked()
                                    {
                                        destructive = Some(GitAction::CleanUntracked(vec![
                                            file.path.clone(),
                                        ]));
                                    }
                                    let icon = if stage {
                                        crate::ui_kit::Icon::Plus
                                    } else {
                                        crate::ui_kit::Icon::Minus
                                    };
                                    if crate::ui_kit::icon_button_sized(
                                        ui,
                                        icon,
                                        crate::i18n::t(if stage {
                                            "git.staged"
                                        } else {
                                            "git.changes"
                                        }),
                                        16.0,
                                    )
                                    .clicked()
                                    {
                                        clicked = true;
                                    }
                                },
                            );
                        });
                    });
                    if clicked {
                        actions.push(action);
                    }
                    if let Some(action) = destructive {
                        actions.push(action);
                    }
                }
                if files.len() > 64 {
                    ui.label(crate::i18n::t_fmt(
                        "common.more_fmt",
                        &[("count", &(files.len() - 64).to_string())],
                    ));
                }
                ui.add_space(4.0);
            }
        }
        if let Some(summary) = &snapshot.diff_summary {
            ui.separator();
            ui.label(crate::i18n::t_fmt(
                "git.diff_fmt",
                &[
                    ("added", &summary.added.to_string()),
                    ("removed", &summary.removed.to_string()),
                ],
            ));
        }
        if let Some(branches) = &snapshot.branches {
            ui.separator();
            ui.label(crate::i18n::t("git.branches"));
            for branch in branches.iter().filter(|branch| !branch.is_remote) {
                let (rect, response) = crate::ui_kit::hover_row(ui);
                let mut checkout = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    ui.horizontal(|ui| {
                        // Vector current-branch dot (CHG-192).
                        if branch.is_current {
                            let (dot_rect, _) = ui
                                .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            crate::ui_kit::paint_dot(
                                ui.painter(),
                                dot_rect.center(),
                                3.0,
                                ui.visuals().selection.bg_fill,
                            );
                        } else {
                            ui.add_space(10.0);
                        }
                        ui.label(
                            egui::RichText::new(&branch.name)
                                .size(crate::ui_kit::TEXT_SM)
                                .monospace(),
                        );
                        if !branch.is_current {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button(crate::i18n::t("git.checkout"))
                                        .clicked()
                                    {
                                        checkout = true;
                                    }
                                },
                            );
                        }
                    });
                });
                let _ = response;
                if checkout {
                    actions.push(GitAction::Checkout(branch.name.clone()));
                }
            }
            // Inline branch creation (CHG-194).
            if state.prompt.is_none()
                && ui
                    .button(crate::i18n::t("git.new_branch"))
                    .clicked()
            {
                state.prompt = Some(crate::git_menus::PromptKind::NewBranch);
                state.prompt_draft.clear();
            }
        }
        // Inline ref prompt (new branch / new tag): Enter commits, Esc
        // cancels (CHG-194).
        if state.prompt.is_some() {
            let mut commit_prompt = false;
            let mut cancel_prompt = false;
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut state.prompt_draft)
                        .desired_width(180.0)
                        .font(egui::TextStyle::Small)
                        .hint_text(crate::i18n::t("git.ref_hint")),
                );
                response.request_focus();
                if response.lost_focus()
                    && ui.input(|input| input.key_pressed(egui::Key::Enter))
                {
                    commit_prompt = true;
                }
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    cancel_prompt = true;
                }
            });
            if commit_prompt
                && crate::git_menus::valid_ref_name(&state.prompt_draft)
            {
                let name = state.prompt_draft.trim().to_string();
                match state.prompt.clone() {
                    Some(crate::git_menus::PromptKind::NewBranch) => {
                        actions.push(GitAction::CreateBranch { name, base: None });
                    }
                    Some(crate::git_menus::PromptKind::NewTag(hash)) => {
                        actions.push(GitAction::CreateTag { name, hash: Some(hash) });
                    }
                    None => {}
                }
                state.prompt = None;
                state.prompt_draft.clear();
            } else if cancel_prompt {
                state.prompt = None;
                state.prompt_draft.clear();
            }
        }
        // Stash list + push (CHG-194): the old stash surface.
        if let Some(stashes) = &snapshot.stashes {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("{} ({})", crate::i18n::t("git.stashes"), stashes.len()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(crate::i18n::t("git.stash_push")).clicked() {
                        actions.push(GitAction::StashPush);
                    }
                });
            });
            for stash in stashes.iter().take(16) {
                let (rect, response) = crate::ui_kit::hover_row(ui);
                let mut picked: Option<GitAction> = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&stash.message)
                                .size(crate::ui_kit::TEXT_SM),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                for (key, action) in crate::git_menus::stash_menu_items() {
                                    if ui.small_button(crate::i18n::t(key)).clicked() {
                                        picked = Some(match action {
                                            crate::git_menus::StashAction::Apply => {
                                                GitAction::StashApply(stash.reference.clone())
                                            }
                                            crate::git_menus::StashAction::Pop => {
                                                GitAction::StashPop(stash.reference.clone())
                                            }
                                            crate::git_menus::StashAction::Drop => {
                                                GitAction::StashDrop(stash.reference.clone())
                                            }
                                        });
                                    }
                                }
                            },
                        );
                    });
                });
                let _ = response;
                if let Some(action) = picked {
                    actions.push(action);
                }
            }
        }
        // History: the tauri-era lane graph with the find bar (CHG-189/194).
        if let Some(commits) = &snapshot.commits {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} ({})",
                    crate::i18n::t("git.history"),
                    commits.len()
                ));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut state.find.query)
                        .desired_width(140.0)
                        .font(egui::TextStyle::Small)
                        .hint_text(crate::i18n::t("git.find_hint")),
                );
                if response.changed() {
                    state.find.active = 0;
                }
                let pairs: Vec<(String, String)> = commits
                    .iter()
                    .map(|c| (c.subject.clone(), c.hash.clone()))
                    .collect();
                let matches = state.find.matches(&pairs);
                if !state.find.query.trim().is_empty() {
                    if matches.is_empty() {
                        ui.label(
                            egui::RichText::new(crate::i18n::t("git.no_match"))
                                .size(crate::ui_kit::TEXT_XS)
                                .weak(),
                        );
                    } else {
                        let active = state.find.active.min(matches.len() - 1);
                        ui.label(
                            egui::RichText::new(format!("{}/{}", active + 1, matches.len()))
                                .size(crate::ui_kit::TEXT_XS)
                                .weak(),
                        );
                        if ui.small_button("\u{25b4}").clicked() {
                            state.find.prev(matches.len());
                        }
                        if ui.small_button("\u{25be}").clicked() {
                            state.find.next(matches.len());
                        }
                    }
                    if ui.small_button("x").clicked() {
                        state.find.query.clear();
                        state.find.active = 0;
                    }
                }
            });
            // Filtered render (find narrows the graph to the matches).
            let pairs: Vec<(String, String)> = commits
                .iter()
                .map(|c| (c.subject.clone(), c.hash.clone()))
                .collect();
            let matches = state.find.matches(&pairs);
            let visible: Vec<CommitNode> = if state.find.query.trim().is_empty() {
                commits.clone()
            } else {
                matches.iter().filter_map(|i| commits.get(*i).cloned()).collect()
            };
            let active_hash = if state.find.query.trim().is_empty() {
                None
            } else {
                matches
                    .get(state.find.active.min(matches.len().saturating_sub(1)))
                    .and_then(|i| commits.get(*i))
                    .map(|c| c.hash.clone())
            };
            let layout =
                git_graph::layout_graph(&graph_commits(&visible), GraphOptions::default(), None);
            let (graph_rect, graph_response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(layout.width), layout.total_height),
                egui::Sense::hover(),
            );
            git_graph::paint_graph(ui, graph_rect, &layout);
            // Graph context menu (CHG-189): the old SCM sync strip.
            graph_response.context_menu(|ui| {
                for (key, action) in [
                    ("git.fetch", GitAction::Fetch),
                    ("git.pull", GitAction::Pull),
                    ("git.push", GitAction::Push),
                    ("git.sync", GitAction::Sync),
                    ("common.refresh", GitAction::Refresh),
                ] {
                    if ui.button(crate::i18n::t(key)).clicked() {
                        actions.push(action);
                        ui.close();
                    }
                }
            });
            for (index, commit) in visible.iter().enumerate() {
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
                if active_hash.as_deref() == Some(commit.hash.as_str()) {
                    ui.painter().rect_filled(
                        row_rect,
                        crate::ui_kit::RADIUS_SM,
                        ui.visuals().selection.bg_fill.gamma_multiply(0.35),
                    );
                }
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(row_rect),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(commit.subject.as_str())
                                    .size(crate::ui_kit::TEXT_SM)
                                    .strong(),
                            );
                            let date = commit.date.split(' ').next().unwrap_or(&commit.date);
                            ui.label(
                                egui::RichText::new(format!("{} \u{b7} {}", commit.author, date))
                                    .size(crate::ui_kit::TEXT_XS)
                                    .weak(),
                            );
                            for decoration in &commit.refs {
                                ui.label(
                                    egui::RichText::new(decoration)
                                        .size(crate::ui_kit::TEXT_XS - 1.0)
                                        .color(ui.visuals().hyperlink_color),
                                );
                            }
                        });
                    },
                );
                // Commit-row context menu (CHG-189/194): the old SCM menu.
                let row_response = ui.interact(
                    row_rect,
                    ui.id().with(("commit-row", index)),
                    egui::Sense::click(),
                );
                row_response.context_menu(|ui| {
                    for (key, action) in crate::git_menus::commit_menu_items() {
                        if ui.button(crate::i18n::t(key)).clicked() {
                            match action {
                                crate::git_menus::CommitAction::CopyShort => {
                                    let short: String =
                                        commit.hash.chars().take(7).collect();
                                    ui.ctx().copy_text(short);
                                }
                                crate::git_menus::CommitAction::CopyFull => {
                                    ui.ctx().copy_text(commit.hash.clone());
                                }
                                crate::git_menus::CommitAction::CreateBranch => {
                                    state.prompt =
                                        Some(crate::git_menus::PromptKind::NewBranch);
                                    state.prompt_draft.clear();
                                }
                                crate::git_menus::CommitAction::CheckoutDetached => {
                                    actions.push(GitAction::CheckoutDetached(commit.hash.clone()));
                                }
                                crate::git_menus::CommitAction::CherryPick => {
                                    actions.push(GitAction::CherryPick(commit.hash.clone()));
                                }
                                crate::git_menus::CommitAction::Revert => {
                                    actions.push(GitAction::Revert(commit.hash.clone()));
                                }
                                crate::git_menus::CommitAction::CreateTag => {
                                    state.prompt = Some(crate::git_menus::PromptKind::NewTag(
                                        commit.hash.clone(),
                                    ));
                                    state.prompt_draft.clear();
                                }
                                crate::git_menus::CommitAction::ResetSoft => {
                                    actions.push(GitAction::Reset {
                                        hash: commit.hash.clone(),
                                        mode: "soft".into(),
                                    });
                                }
                                crate::git_menus::CommitAction::ResetMixed => {
                                    actions.push(GitAction::Reset {
                                        hash: commit.hash.clone(),
                                        mode: "mixed".into(),
                                    });
                                }
                                crate::git_menus::CommitAction::ResetHard => {
                                    actions.push(GitAction::Reset {
                                        hash: commit.hash.clone(),
                                        mode: "hard".into(),
                                    });
                                }
                            }
                            ui.close();
                        }
                    }
                });
            }
        }
        actions
    }
}

/// Destructive actions get a human label for the confirm dialog.
pub fn destructive_label(action: &GitAction) -> &'static str {
    match action {
        GitAction::Discard(_) => "discard",
        GitAction::CleanUntracked(_) => "delete untracked",
        GitAction::Reset { mode, .. } => match mode.as_str() {
            "soft" => "reset soft",
            "mixed" => "reset mixed",
            _ => "reset hard",
        },
        GitAction::StashDrop(_) => "drop stash",
        GitAction::Revert(_) => "revert",
        _ => "action",
    }
}
