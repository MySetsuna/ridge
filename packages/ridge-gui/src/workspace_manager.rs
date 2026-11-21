//! Workspace layout model (CHG-169): the tauri-era multi-workspace shape —
//! each workspace owns its pane tree, focus and name; the ACTIVE workspace
//! lives in the app's live fields and inactive ones stash here, exchanged
//! on switch. The manager is pure state: the tabs/sidebar views return
//! [`WorkspaceAction`]s and the app applies them.

use std::collections::{HashMap, VecDeque};

use crate::term_view::TermView;
use crate::workspace::Layout;
use ridge_client::ids::PaneKey;

/// One terminal slot inside a workspace's pane tree.
pub struct PaneSlot {
    pub key: Option<PaneKey>,
    pub view: Option<TermView>,
    pub pending: VecDeque<Vec<u8>>,
    /// Last grid size shown by the view (live follow).
    pub last_grid: Option<(u16, u16)>,
    /// Last grid size sent to the Host; PTY resize debounces to settled
    /// geometry (CHG-171, the tauri-era drag-end semantics).
    pub sent_grid: Option<(u16, u16)>,
    pub grid_settled_at: Option<std::time::Instant>,
}

impl PaneSlot {
    pub fn fresh() -> Self {
        Self {
            key: None,
            view: None,
            pending: VecDeque::new(),
            last_grid: None,
            sent_grid: None,
            grid_settled_at: None,
        }
    }
}

/// A workspace's live state while it is NOT the active one (CHG-169).
/// Editor tabs stay global for now (the tauri-era split lands later).
pub struct WorkspaceStash {
    pub layout: Layout,
    pub panes: HashMap<usize, PaneSlot>,
    pub focused: usize,
}

/// Per-workspace metadata plus its stash when inactive. `uid` is a stable
/// identity (never reused) so pending spawns and output route home across
/// switches and closes (CHG-171).
pub struct WorkspaceEntry {
    pub uid: usize,
    pub name: String,
    pub saved: bool,
    pub unread: bool,
    pub stash: Option<WorkspaceStash>,
}

/// What a layout view asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceAction {
    Switch(usize),
    New,
    Rename(usize, String),
    /// Close by stable uid; the app must destroy the closed workspace's
    /// live panes.
    Close(usize),
    Reorder(usize, usize),
    Save(usize),
}

pub struct WorkspaceManager {
    pub entries: Vec<WorkspaceEntry>,
    pub active: usize,
    next_uid: usize,
}

impl WorkspaceManager {
    /// Start with one workspace, mirroring the tauri-era default.
    pub fn single() -> Self {
        Self {
            entries: vec![WorkspaceEntry {
                uid: 0,
                name: "workspace 1".into(),
                saved: false,
                unread: false,
                stash: None,
            }],
            active: 0,
            next_uid: 1,
        }
    }

    pub fn add(&mut self, name: String) -> usize {
        let uid = self.next_uid;
        self.next_uid += 1;
        self.entries.push(WorkspaceEntry {
            uid,
            name,
            saved: false,
            unread: false,
            stash: None,
        });
        self.entries.len() - 1
    }

    /// Stable identity of the active workspace.
    pub fn current_uid(&self) -> usize {
        self.entries[self.active].uid
    }

    /// Find a workspace by stable identity (for routing across switches).
    pub fn index_of_uid(&self, uid: usize) -> Option<usize> {
        self.entries.iter().position(|entry| entry.uid == uid)
    }

    /// Switch with a stash exchange: `current` is the outgoing workspace's
    /// live state; the incoming one's stash (or a fresh default) comes back.
    pub fn switch(&mut self, index: usize, current: WorkspaceStash) -> WorkspaceStash {
        assert!(index < self.entries.len(), "workspace index in range");
        let incoming = self.entries[index]
            .stash
            .take()
            .unwrap_or(WorkspaceStash {
                layout: Layout::single(),
                panes: HashMap::from([(0, PaneSlot::fresh())]),
                focused: 0,
            });
        self.entries[self.active].stash = Some(current);
        self.active = index;
        self.entries[index].unread = false;
        incoming
    }

    pub fn rename(&mut self, index: usize, name: String) {
        if let Some(entry) = self.entries.get_mut(index) {
            if !name.trim().is_empty() {
                entry.name = name;
            }
        }
    }

    /// Close guard: the last workspace never closes. `None` means refused;
    /// `Some(stash)` reports the closed workspace's parked state (its live
    /// half is the caller's) so the app can end exactly those sessions.
    pub fn close(&mut self, index: usize) -> Option<Option<WorkspaceStash>> {
        if self.entries.len() <= 1 || index >= self.entries.len() {
            return None;
        }
        let entry = self.entries.remove(index);
        if self.active > index {
            self.active -= 1;
        } else if self.active == index {
            self.active = self.active.min(self.entries.len() - 1);
        }
        Some(entry.stash)
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from >= self.entries.len() || to >= self.entries.len() || from == to {
            return;
        }
        let entry = self.entries.remove(from);
        self.entries.insert(to, entry);
        if self.active == from {
            self.active = to;
        } else if from < self.active && to >= self.active {
            self.active -= 1;
        } else if from > self.active && to <= self.active {
            self.active += 1;
        }
    }

    pub fn mark_unread(&mut self, index: usize) {
        if index != self.active {
            if let Some(entry) = self.entries.get_mut(index) {
                entry.unread = true;
            }
        }
    }
}
