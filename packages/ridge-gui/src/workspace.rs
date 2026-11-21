//! Split layout tree for the egui workspace shell (CHG-146).
//!
//! Pure geometry: leaves are pane slots, splits carry an axis and a ratio.
//! Rect computation and hit-testing are deterministic functions of the
//! layout plus the allotted rect — the same math drives the GUI and the
//! `workspace_layout` tests. Splitters are 4 CSS px wide; dragging adjusts
//! the ratio of the split at the dragged path.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug)]
pub enum Node {
    Leaf(usize),
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

#[derive(Debug)]
pub struct Layout {
    root: Node,
    next_slot: usize,
}

pub const SPLITTER: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

impl Layout {
    pub fn single() -> Self {
        Self {
            root: Node::Leaf(0),
            next_slot: 1,
        }
    }

    /// Split the given leaf along `axis`: the original content keeps the
    /// first half, a fresh slot opens in the second half.
    pub fn split(&mut self, slot: usize, axis: Axis) -> Option<usize> {
        let new_slot = self.next_slot;
        if replace_leaf(&mut self.root, slot, new_slot, axis) {
            self.next_slot += 1;
            Some(new_slot)
        } else {
            None
        }
    }

    /// Close a leaf; a split left with one child collapses into it.
    pub fn close(&mut self, slot: usize) -> bool {
        if matches!(self.root, Node::Leaf(_)) {
            return false;
        }
        let old = std::mem::replace(&mut self.root, Node::Leaf(0));
        self.root = remove_leaf(old, slot).unwrap_or_else(|| Node::Leaf(0));
        true
    }

    /// Leaf rects for the allotted rectangle (paint order).
    pub fn rects(&self, rect: Rect) -> Vec<(usize, Rect)> {
        let mut out = Vec::new();
        collect_rects(&self.root, rect, &mut out);
        out
    }

    /// The slot whose rect contains the point.
    pub fn slot_at(&self, rect: Rect, x: f32, y: f32) -> Option<usize> {
        self.rects(rect)
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(slot, _)| slot)
    }

    /// Hit-test splitters; returns the split path (child index sequence) and
    /// the rect whose trailing edge is the dragged splitter.
    pub fn splitter_at(&self, rect: Rect, x: f32, y: f32) -> Option<(Vec<usize>, Rect)> {
        let mut path = Vec::new();
        find_splitter(&self.root, rect, x, y, &mut path)
    }

    /// Drag the split at `path` so its boundary follows `pos`, clamped so
    /// both children keep a usable minimum.
    pub fn drag_splitter(&mut self, path: &[usize], mut rect: Rect, x: f32, y: f32) {
        let mut node = &mut self.root;
        for step in path {
            let (axis, ratio) = match node {
                Node::Split { axis, ratio, .. } => (*axis, *ratio),
                Node::Leaf(_) => return,
            };
            let (a, b) = split_rect(rect, axis, ratio);
            node = if *step == 0 {
                match node {
                    Node::Split { first, .. } => &mut **first,
                    Node::Leaf(_) => return,
                }
            } else {
                rect = b;
                match node {
                    Node::Split { second, .. } => &mut **second,
                    Node::Leaf(_) => return,
                }
            };
            if *step == 0 {
                rect = a;
            }
        }
        if let Node::Split { axis, ratio, .. } = node {
            let extent = match axis {
                Axis::Horizontal => rect.w,
                Axis::Vertical => rect.h,
            };
            let origin = match axis {
                Axis::Horizontal => rect.x,
                Axis::Vertical => rect.y,
            };
            // Keep both sides usable terminals (CHG-171): a drag must not
            // shrink a pane below ~8 cells — tiny grids destroy wrapped
            // lines on reflow and read as a dead pane.
            let min = (SPLITTER * 2.0).max(64.0);
            if extent > min * 2.0 {
                let pos = match axis {
                    Axis::Horizontal => x,
                    Axis::Vertical => y,
                };
                let value = (pos - origin).clamp(min, extent - min);
                *ratio = value / extent;
            }
        }
    }
}

fn replace_leaf(node: &mut Node, slot: usize, fresh_slot: usize, axis: Axis) -> bool {
    match node {
        Node::Leaf(current) if *current == slot => {
            *node = Node::Split {
                axis,
                ratio: 0.5,
                first: Box::new(Node::Leaf(*current)),
                second: Box::new(Node::Leaf(fresh_slot)),
            };
            true
        }
        Node::Leaf(_) => false,
        Node::Split { first, second, .. } => {
            replace_leaf(first, slot, fresh_slot, axis)
                || replace_leaf(second, slot, fresh_slot, axis)
        }
    }
}

fn remove_leaf(node: Node, slot: usize) -> Option<Node> {
    match node {
        Node::Leaf(current) => (current != slot).then_some(Node::Leaf(current)),
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let first = remove_leaf(*first, slot);
            let second = remove_leaf(*second, slot);
            match (first, second) {
                (None, None) => None,
                (Some(only), None) | (None, Some(only)) => Some(only),
                (Some(first), Some(second)) => Some(Node::Split {
                    axis,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
            }
        }
    }
}

fn collect_rects(node: &Node, rect: Rect, out: &mut Vec<(usize, Rect)>) {
    match node {
        Node::Leaf(slot) => out.push((*slot, rect)),
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let (a, b) = split_rect(rect, *axis, *ratio);
            collect_rects(first, a, out);
            collect_rects(second, b, out);
        }
    }
}

fn split_rect(rect: Rect, axis: Axis, ratio: f32) -> (Rect, Rect) {
    let ratio = ratio.clamp(0.05, 0.95);
    match axis {
        Axis::Horizontal => {
            let first_w = ((rect.w - SPLITTER) * ratio).round();
            (
                Rect {
                    w: first_w,
                    ..rect
                },
                Rect {
                    x: rect.x + first_w + SPLITTER,
                    w: (rect.w - first_w - SPLITTER).max(1.0),
                    ..rect
                },
            )
        }
        Axis::Vertical => {
            let first_h = ((rect.h - SPLITTER) * ratio).round();
            (
                Rect {
                    h: first_h,
                    ..rect
                },
                Rect {
                    y: rect.y + first_h + SPLITTER,
                    h: (rect.h - first_h - SPLITTER).max(1.0),
                    ..rect
                },
            )
        }
    }
}

fn find_splitter(
    node: &Node,
    rect: Rect,
    x: f32,
    y: f32,
    path: &mut Vec<usize>,
) -> Option<(Vec<usize>, Rect)> {
    match node {
        Node::Leaf(_) => None,
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let (a, b) = split_rect(rect, *axis, *ratio);
            let band = match axis {
                Axis::Horizontal => Rect {
                    x: a.x + a.w,
                    y: rect.y,
                    w: SPLITTER,
                    h: rect.h,
                },
                Axis::Vertical => Rect {
                    x: rect.x,
                    y: a.y + a.h,
                    w: rect.w,
                    h: SPLITTER,
                },
            };
            if band.contains(x, y) {
                return Some((path.clone(), a));
            }
            path.push(0);
            if let Some(found) = find_splitter(first, a, x, y, path) {
                return Some(found);
            }
            path.pop();
            path.push(1);
            if let Some(found) = find_splitter(second, b, x, y, path) {
                return Some(found);
            }
            path.pop();
            None
        }
    }
}
