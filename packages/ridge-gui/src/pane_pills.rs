//! Pane pills (CHG-177): the tauri-era PaneGitPill — branch + diff
//! summary in the pane header with a dropdown (branch checkout, open in
//! SCM, refresh). Checkout rides the existing typed `git/mutate` path.
//! Data comes from the shared repo snapshot; per-pane multi-repo pills
//! arrive with the multi-host round.

use eframe::egui;

use ridge_core::commands::git::{BranchInfo, GitDiffSummary};

use crate::i18n::t;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PillAction {
    OpenScm,
    Refresh,
    Checkout(String),
}

/// The static dropdown tail: `(i18n key, action)`.
pub fn pill_static_items() -> &'static [(&'static str, PillAction)] {
    &[
        ("pill.open_scm", PillAction::OpenScm),
        ("common.refresh", PillAction::Refresh),
    ]
}

/// The pill face: `⑂ branch +a/-b` (diff summary folded in).
pub fn pill_label(branch: &str, diff: Option<&GitDiffSummary>) -> String {
    match diff {
        Some(summary) => format!(
            "⑂ {branch} +{}/-{}",
            summary.added, summary.removed
        ),
        None => format!("⑂ {branch}"),
    }
}

/// Draw the pill as a menu button; returns the actions the user clicked.
pub fn draw_git_pill(
    ui: &mut egui::Ui,
    label: &str,
    branches: Option<&Vec<BranchInfo>>,
    current_branch: &str,
) -> Vec<PillAction> {
    let mut actions = Vec::new();
    ui.menu_button(label, |ui| {
        if let Some(branches) = branches {
            for branch in branches.iter().filter(|branch| !branch.is_remote) {
                let marker = if branch.name == current_branch { "✓ " } else { "  " };
                if ui.button(format!("{marker}{}", branch.name)).clicked() {
                    actions.push(PillAction::Checkout(branch.name.clone()));
                    ui.close();
                }
            }
            ui.separator();
        }
        for (key, action) in pill_static_items() {
            if ui.button(t(key)).clicked() {
                actions.push(action.clone());
                ui.close();
            }
        }
    });
    actions
}
