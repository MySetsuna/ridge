//! Multi-tab editor model (CHG-155): tab lifecycle with per-tab edit state.
//! Opening the same path twice focuses the existing tab (dedupe), switching
//! never drops edits or dirty flags, closing drops that tab's state, and
//! closing the last tab returns to the empty state.

use crate::editor::EditorDoc;

pub struct Tab {
    pub doc: EditorDoc,
    pub dirty: bool,
}

#[derive(Default)]
pub struct EditorTabs {
    tabs: Vec<Tab>,
    active: usize,
}

impl EditorTabs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    /// Open a document: the same path focuses its existing tab instead of
    /// duplicating. Returns the active index.
    pub fn open(&mut self, doc: EditorDoc) -> usize {
        if let Some(index) = self.tabs.iter().position(|tab| tab.doc.path == doc.path) {
            self.active = index;
            return index;
        }
        self.tabs.push(Tab {
            doc,
            dirty: false,
        });
        self.active = self.tabs.len() - 1;
        self.active
    }

    /// Switch tabs; out-of-range indexes are ignored.
    pub fn switch(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    /// Close one tab (its edits and dirty flag are dropped with it). When the
    /// active tab closes, focus falls back to the nearest survivor.
    pub fn close(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active = 0;
        } else if index < self.active {
            self.active -= 1;
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        true
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    pub fn active_path(&self) -> Option<&str> {
        self.tabs.get(self.active).map(|tab| tab.doc.path.as_str())
    }

    pub fn dirty_count(&self) -> usize {
        self.tabs.iter().filter(|tab| tab.dirty).count()
    }

    /// Tab paths in visual order (for the tab bar).
    pub fn paths(&self) -> Vec<(String, bool)> {
        self.tabs
            .iter()
            .map(|tab| (tab.doc.path.clone(), tab.dirty))
            .collect()
    }
}
