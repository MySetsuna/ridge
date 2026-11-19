//! Mouse selection mapping for the egui terminal pane (CHG-145).
//!
//! egui drag positions map to grid cell coordinates and produce the
//! ridge-term selection `Range` the renderer already composites as the
//! selection overlay. Text extraction reads the VT grid only (no shadow
//! copy of history) and hands the result to the egui clipboard output.

use ridge_term::selection::{Pos, Range};
use ridge_term::term::Terminal;

#[derive(Default)]
pub struct SelectionState {
    anchor: Option<Pos>,
    current: Option<Pos>,
}

impl SelectionState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Map a pane-local CSS coordinate to a clamped grid cell.
    pub fn cell_at(x: f32, y: f32, cell_w: f32, cell_h: f32, rows: usize, cols: usize) -> Pos {
        let col = ((x / cell_w.max(1.0)).floor() as isize).clamp(0, cols.saturating_sub(1) as isize);
        let row = ((y / cell_h.max(1.0)).floor() as isize).clamp(0, rows.saturating_sub(1) as isize);
        Pos {
            row: row as usize,
            col: col as usize,
        }
    }

    pub fn begin(&mut self, pos: Pos) {
        self.anchor = Some(pos);
        self.current = Some(pos);
    }

    pub fn drag(&mut self, pos: Pos) {
        if self.anchor.is_some() {
            self.current = Some(pos);
        }
    }

    /// End the drag and return the normalized range (None when degenerate).
    pub fn finish(&mut self) -> Option<Range> {
        let range = self.range().filter(|range| !range.is_empty());
        if range.is_none() {
            self.anchor = None;
            self.current = None;
        }
        range
    }

    pub fn range(&self) -> Option<Range> {
        let start = self.anchor?;
        let end = self.current?;
        Some(Range { start, end }.normalized())
    }

    pub fn clear(&mut self) {
        self.anchor = None;
        self.current = None;
    }
}

/// Extract the selected text from the VT grid (rows trimmed at the right;
/// multi-row selections read like terminal copy: full rows in between).
pub fn selected_text(terminal: &Terminal, range: Range) -> String {
    let rows = terminal.rows();
    let cols = terminal.cols();
    let range = range.normalized();
    if range.start.row >= rows {
        return String::new();
    }
    let mut out = String::new();
    for row in range.start.row..=range.end.row.min(rows - 1) {
        let row_text: String = terminal
            .viewport_row(row)
            .map(|r| r.cells.iter().map(|cell| cell.ch).collect::<String>())
            .unwrap_or_default();
        let from = if row == range.start.row {
            range.start.col.min(cols)
        } else {
            0
        };
        let to = if row == range.end.row {
            range.end.col.min(cols)
        } else {
            cols
        };
        if from < to {
            out.push_str(row_text[from..to].trim_end());
        }
        if row != range.end.row {
            out.push('\n');
        }
    }
    out
}
