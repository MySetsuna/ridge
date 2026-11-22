//! Git menu & find models (CHG-194): the pure halves of the SCM second
//! pass — group action tables, commit/stash context menus, the graph
//! find state and inline naming rules.

/// Group-header actions (the old Stage All / Unstage All / discard rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GroupAction {
    StageAll,
    UnstageAll,
    DiscardAll,
    DeleteUntracked,
}

pub fn staged_header_items() -> &'static [(&'static str, GroupAction)] {
    &[("git.unstage_all", GroupAction::UnstageAll)]
}

pub fn changes_header_items() -> &'static [(&'static str, GroupAction)] {
    &[
        ("git.stage_all", GroupAction::StageAll),
        ("git.discard_all", GroupAction::DiscardAll),
    ]
}

pub fn untracked_header_items() -> &'static [(&'static str, GroupAction)] {
    &[
        ("git.stage_all", GroupAction::StageAll),
        ("git.delete_untracked", GroupAction::DeleteUntracked),
    ]
}

/// Commit-row context menu (the old SCM commit menu, honest subset).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommitAction {
    CopyShort,
    CopyFull,
    CreateBranch,
    CheckoutDetached,
    CherryPick,
    Revert,
    CreateTag,
    ResetSoft,
    ResetMixed,
    ResetHard,
}

pub fn commit_menu_items() -> &'static [(&'static str, CommitAction)] {
    &[
        ("menu.copy_hash", CommitAction::CopyShort),
        ("menu.copy_hash_full", CommitAction::CopyFull),
        ("menu.create_branch", CommitAction::CreateBranch),
        ("menu.checkout_detached", CommitAction::CheckoutDetached),
        ("menu.cherry_pick", CommitAction::CherryPick),
        ("menu.revert", CommitAction::Revert),
        ("menu.create_tag", CommitAction::CreateTag),
        ("menu.reset_soft", CommitAction::ResetSoft),
        ("menu.reset_mixed", CommitAction::ResetMixed),
        ("menu.reset_hard", CommitAction::ResetHard),
    ]
}

/// Which commit-menu actions are destructive (the app confirms first).
pub fn commit_action_destructive(action: CommitAction) -> bool {
    matches!(
        action,
        CommitAction::Revert
            | CommitAction::ResetSoft
            | CommitAction::ResetMixed
            | CommitAction::ResetHard
    )
}

/// Stash-row menu (the old stash context menu).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StashAction {
    Apply,
    Pop,
    Drop,
}

pub fn stash_menu_items() -> &'static [(&'static str, StashAction)] {
    &[
        ("git.stash_apply", StashAction::Apply),
        ("git.stash_pop", StashAction::Pop),
        ("git.stash_drop", StashAction::Drop),
    ]
}

/// Graph find state: filter + match navigation (the old find bar).
#[derive(Default)]
pub struct FindState {
    pub query: String,
    pub active: usize,
}

impl FindState {
    /// The commit indexes whose subject or hash contains the query
    /// (case-insensitive). Empty query = no filter.
    pub fn matches(&self, commits: &[(String, String)]) -> Vec<usize> {
        if self.query.trim().is_empty() {
            return Vec::new();
        }
        let needle = self.query.to_lowercase();
        commits
            .iter()
            .enumerate()
            .filter(|(_, (subject, hash))| {
                subject.to_lowercase().contains(&needle)
                    || hash.to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Cycle to the next match (`count` matches total).
    pub fn next(&mut self, count: usize) {
        if count > 0 {
            self.active = (self.active + 1) % count;
        }
    }

    pub fn prev(&mut self, count: usize) {
        if count > 0 {
            self.active = (self.active + count - 1) % count;
        }
    }
}

/// Inline naming rule for branches/tags: non-empty, no whitespace, no
/// git forbidden characters, no `..` runs and no leading dash.
pub fn valid_ref_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && !name.contains("..")
        && !name
            .chars()
            .any(|c| c.is_whitespace() || " ~^:?*[\\".contains(c))
        && !name.starts_with('-')
}

/// Inline prompt kinds (new branch / new tag).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptKind {
    NewBranch,
    /// The target commit hash for a tag.
    NewTag(String),
}
