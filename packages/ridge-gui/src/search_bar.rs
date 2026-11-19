//! Scrollback search bar (CHG-149): a thin wrapper over ridge-term's
//! `SearchState` — the preserved search algorithm from the web terminal.
//! The active match maps to the existing selection overlay for highlight.

use ridge_term::search::{MatchAbs, SearchState};
use ridge_term::selection::Range;
use ridge_term::term::Terminal;

pub struct SearchBar {
    pub query: String,
    pub case_sensitive: bool,
    state: SearchState,
}

/// One navigation step: where to scroll and what to highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchJump {
    pub scroll_offset: usize,
    pub highlight: Option<Range>,
    pub active_index: usize,
    pub match_count: usize,
}

impl SearchBar {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            case_sensitive: false,
            state: SearchState::new(),
        }
    }

    /// Reindex against the live terminal; returns the exact match count.
    pub fn reindex(&mut self, terminal: &Terminal) -> usize {
        self.state
            .set_query(terminal, &self.query, self.case_sensitive)
    }

    pub fn match_count(&self) -> usize {
        self.state.match_count()
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.state.clear();
    }

    pub fn next(&mut self, terminal: &Terminal) -> Option<SearchJump> {
        let m = self.state.next()?;
        self.jump(m, terminal)
    }

    pub fn prev(&mut self, terminal: &Terminal) -> Option<SearchJump> {
        let m = self.state.prev()?;
        self.jump(m, terminal)
    }

    fn jump(&self, m: MatchAbs, terminal: &Terminal) -> Option<SearchJump> {
        let scrollback_len = terminal.scrollback_len();
        let scroll_offset = SearchState::desired_scroll_offset_for(m, scrollback_len);
        let highlight =
            SearchState::match_to_viewport_range(m, scroll_offset, scrollback_len, terminal.rows());
        Some(SearchJump {
            scroll_offset,
            highlight,
            active_index: self.state.active_index().unwrap_or(0),
            match_count: self.state.match_count(),
        })
    }
}
