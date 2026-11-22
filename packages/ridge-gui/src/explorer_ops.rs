//! Explorer operation models (CHG-195): the fs action surface (moved
//! out of explorer.rs — the tree view was over the line budget), the
//! inline-edit rules and the keyboard/multi-select/drag-drop models.
//! Pure and deterministic.

use serde_json::{json, Value};

/// File-operation intents over the typed fs command surface (the old
/// Explorer's create/rename/delete/cut/paste). Never raw fs argv.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FsAction {
    CreateFile { parent: String, name: String },
    CreateDir { parent: String, name: String },
    Rename { from: String, to: String },
    Delete { path: String },
    Copy { from: String, to: String },
    Move { from: String, to: String },
}

/// Join a child name under a directory (separator follows the parent).
pub fn join_child(parent: &str, name: &str) -> String {
    let sep = if parent.contains('\\') && !parent.contains('/') {
        '\\'
    } else {
        '/'
    };
    format!("{}{}{}", parent.trim_end_matches(['/', '\\']), sep, name)
}

/// The WS-command pair for one action (pure; the dispatch contract).
pub fn fs_request(action: &FsAction) -> (&'static str, Value) {
    match action {
        FsAction::CreateFile { parent, name } => (
            "create_file",
            json!({ "path": join_child(parent, name) }),
        ),
        FsAction::CreateDir { parent, name } => (
            "create_directory",
            json!({ "path": join_child(parent, name) }),
        ),
        FsAction::Rename { from, to } => (
            "rename_path",
            json!({ "from": from, "to": to }),
        ),
        FsAction::Delete { path } => ("delete_path", json!({ "path": path })),
        FsAction::Copy { from, to } => (
            "copy_path",
            json!({ "from": from, "to": to, "overwrite": false }),
        ),
        FsAction::Move { from, to } => {
            ("move_path", json!({ "from": from, "to": to }))
        }
    }
}

/// Inline create/rename editing (the old inline input row).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineEdit {
    /// Parent directory (create) or the row's own path (rename).
    pub anchor: String,
    /// `Some(original)` = rename mode.
    pub rename_from: Option<String>,
    pub is_dir: bool,
    pub draft: String,
}

impl InlineEdit {
    /// A draft is committable when it names something without path
    /// separators.
    pub fn committable(&self) -> bool {
        let name = self.draft.trim();
        !name.is_empty() && !name.contains('/') && !name.contains('\\')
    }

    /// The action a commit produces.
    pub fn action(&self) -> Option<FsAction> {
        if !self.committable() {
            return None;
        }
        let name = self.draft.trim();
        match &self.rename_from {
            Some(from) => {
                let parent = from.rsplit_once(['/', '\\']).map(|(p, _)| p)?;
                Some(FsAction::Rename {
                    from: from.clone(),
                    to: join_child(parent, name),
                })
            }
            None => Some(if self.is_dir {
                FsAction::CreateDir {
                    parent: self.anchor.clone(),
                    name: name.to_string(),
                }
            } else {
                FsAction::CreateFile {
                    parent: self.anchor.clone(),
                    name: name.to_string(),
                }
            }),
        }
    }
}

// ── Keyboard navigation + multi-select (CHG-195) ──────────────────────

use std::collections::BTreeSet;

/// Row cursor + selection state (the old root keyboard coordinator and
/// ctrl/shift multi-select).
#[derive(Default)]
pub struct SelectState {
    /// Keyboard focus flag: arrows only steer the tree while held (the
    /// old root keyboard coordinator).
    pub focused: bool,
    pub cursor: Option<usize>,
    /// Shift-anchor row index for range selection.
    pub anchor: Option<usize>,
    pub selected: BTreeSet<String>,
}

impl SelectState {
    /// One row click: plain clears + moves, ctrl toggles, shift ranges
    /// from the anchor (paths = the flattened visible rows).
    pub fn click(&mut self, index: usize, path: &str, ctrl: bool, shift: bool, paths: &[String]) {
        if shift {
            let anchor = self.anchor.unwrap_or(index);
            let (lo, hi) = if anchor <= index {
                (anchor, index)
            } else {
                (index, anchor)
            };
            for row in paths.iter().take(hi + 1).skip(lo) {
                self.selected.insert(row.clone());
            }
            self.cursor = Some(index);
            return;
        }
        if ctrl {
            if !self.selected.remove(path) {
                self.selected.insert(path.to_string());
            }
            self.cursor = Some(index);
            self.anchor = Some(index);
            return;
        }
        self.selected.clear();
        self.selected.insert(path.to_string());
        self.cursor = Some(index);
        self.anchor = Some(index);
    }

    /// Keyboard cursor movement over `count` rows.
    pub fn move_by(&mut self, count: usize, forward: bool) {
        if count == 0 {
            return;
        }
        let current = self.cursor.unwrap_or(0);
        self.cursor = Some(if forward {
            (current + 1).min(count - 1)
        } else {
            current.saturating_sub(1)
        });
    }

    pub fn move_edge(&mut self, count: usize, end: bool) {
        if count == 0 {
            return;
        }
        self.cursor = Some(if end { count - 1 } else { 0 });
    }
}

// ── Drag & drop (CHG-195) ─────────────────────────────────────────────

/// Files riding a drag (the old ghost payload).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragPayload {
    pub paths: Vec<String>,
}

/// What a drop resolves to (the old drop-on-folder / drop-on-pane).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropAction {
    /// Move into a directory (drop on a folder row).
    Move { from: Vec<String>, to_dir: String },
    /// Paste absolute paths into a terminal pane (space-joined, bracketed
    /// by the pane's own mode).
    Paste(Vec<String>),
}

/// Resolve a drop on `target` (`None` = a terminal pane).
pub fn drop_action(payload: &DragPayload, target_dir: Option<&str>) -> Option<DropAction> {
    if payload.paths.is_empty() {
        return None;
    }
    match target_dir {
        Some(dir) => Some(DropAction::Move {
            from: payload.paths.clone(),
            to_dir: dir.to_string(),
        }),
        None => Some(DropAction::Paste(payload.paths.clone())),
    }
}

/// The bytes a drop-on-pane pastes (space-joined absolute paths, wrapped
/// by the pane's bracketed-paste mode).
pub fn paste_bytes(payload: &DragPayload, bracketed: bool) -> Vec<u8> {
    ridge_term::input::wrap_paste(&payload.paths.join(" "), bracketed)
}
