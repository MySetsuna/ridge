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

pub const SPLITTER: f32 = 8.0;

/// Where a dropped pane lands relative to its target (dock drag & drop).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropZone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

/// Drop-zone quadrant of a point inside `rect`: the outer 25% bands map
/// to edges, the middle cross maps to Center.
pub fn zone_for(rect: Rect, x: f32, y: f32) -> DropZone {
    let band_x = rect.w * 0.25;
    let band_y = rect.h * 0.25;
    if x < rect.x + band_x {
        DropZone::Left
    } else if x >= rect.x + rect.w - band_x {
        DropZone::Right
    } else if y < rect.y + band_y {
        DropZone::Top
    } else if y >= rect.y + rect.h - band_y {
        DropZone::Bottom
    } else {
        DropZone::Center
    }
}

/// Direction for pane keyboard traversal (CHG-183).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavDir {
    Left,
    Right,
    Up,
    Down,
}

/// Geometric neighbor for keyboard pane traversal: the pane whose center
/// lies in `dir` from the source center, preferring the closest one along
/// the direction axis (ties break on off-axis distance).
pub fn neighbor(rects: &[(usize, Rect)], from: usize, dir: NavDir) -> Option<usize> {
    let source = rects.iter().find(|(slot, _)| *slot == from)?.1;
    let (sx, sy) = (source.x + source.w * 0.5, source.y + source.h * 0.5);
    let mut best: Option<(usize, f32)> = None;
    for (slot, rect) in rects {
        if *slot == from {
            continue;
        }
        let (cx, cy) = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
        let (dx, dy) = (cx - sx, cy - sy);
        let (axis, off) = match dir {
            NavDir::Left => (-dx, dy.abs()),
            NavDir::Right => (dx, dy.abs()),
            NavDir::Up => (-dy, dx.abs()),
            NavDir::Down => (dy, dx.abs()),
        };
        if axis <= 0.5 {
            continue;
        }
        let score = axis + off * 0.5;
        if best.is_none_or(|(_, best_score)| score < best_score) {
            best = Some((*slot, score));
        }
    }
    best.map(|(slot, _)| slot)
}

/// The highlight band of a drop zone inside `rect` (Center = whole pane).
pub fn zone_band(rect: Rect, zone: DropZone) -> Rect {
    match zone {
        DropZone::Left => Rect {
            w: rect.w * 0.25,
            ..rect
        },
        DropZone::Right => Rect {
            x: rect.x + rect.w * 0.75,
            w: rect.w * 0.25,
            ..rect
        },
        DropZone::Top => Rect {
            h: rect.h * 0.25,
            ..rect
        },
        DropZone::Bottom => Rect {
            y: rect.y + rect.h * 0.75,
            h: rect.h * 0.25,
            ..rect
        },
        DropZone::Center => rect,
    }
}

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

    /// Dock drag & drop: move leaf `from` onto `zone` of leaf `to`. Edge
    /// zones re-split the target (the mover lands in the zone's half);
    /// Center swaps the two leaves' positions. Slot ids stay stable so
    /// pane ownership follows the move. Refuses self-drops and unknown
    /// slots.
    pub fn move_pane(&mut self, from: usize, to: usize, zone: DropZone) -> bool {
        if from == to || !self.has_leaf(from) || !self.has_leaf(to) {
            return false;
        }
        if zone == DropZone::Center {
            return swap_leaves(&mut self.root, from, to);
        }
        // Remove the mover (its old split collapses), then re-split the
        // target with the mover on the zone's side.
        let old = std::mem::replace(&mut self.root, Node::Leaf(0));
        let Some(tree) = remove_leaf(old, from) else {
            return false;
        };
        self.root = tree;
        let (axis, mover_first) = match zone {
            DropZone::Left => (Axis::Horizontal, true),
            DropZone::Right => (Axis::Horizontal, false),
            DropZone::Top => (Axis::Vertical, true),
            DropZone::Bottom => (Axis::Vertical, false),
            DropZone::Center => unreachable!("center handled above"),
        };
        insert_at(&mut self.root, to, from, axis, mover_first)
    }

    fn has_leaf(&self, slot: usize) -> bool {
        fn walk(node: &Node, slot: usize) -> bool {
            match node {
                Node::Leaf(current) => *current == slot,
                Node::Split { first, second, .. } => walk(first, slot) || walk(second, slot),
            }
        }
        walk(&self.root, slot)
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

/// Replace Leaf(target) with a split holding the mover on `mover_first`'s
/// side (dock drop on an edge).
fn insert_at(node: &mut Node, target: usize, mover: usize, axis: Axis, mover_first: bool) -> bool {
    match node {
        Node::Leaf(current) if *current == target => {
            let (first, second) = if mover_first {
                (Node::Leaf(mover), Node::Leaf(*current))
            } else {
                (Node::Leaf(*current), Node::Leaf(mover))
            };
            *node = Node::Split {
                axis,
                ratio: 0.5,
                first: Box::new(first),
                second: Box::new(second),
            };
            true
        }
        Node::Leaf(_) => false,
        Node::Split { first, second, .. } => {
            insert_at(first, target, mover, axis, mover_first)
                || insert_at(second, target, mover, axis, mover_first)
        }
    }
}

/// Swap two leaves' slot ids in place (dock drop on center).
fn swap_leaves(node: &mut Node, a: usize, b: usize) -> bool {
    fn walk(node: &mut Node, a: usize, b: usize, found_a: &mut bool, found_b: &mut bool) {
        match node {
            Node::Leaf(current) => {
                if *current == a {
                    *current = b;
                    *found_a = true;
                } else if *current == b {
                    *current = a;
                    *found_b = true;
                }
            }
            Node::Split { first, second, .. } => {
                walk(first, a, b, found_a, found_b);
                walk(second, a, b, found_a, found_b);
            }
        }
    }
    let mut found_a = false;
    let mut found_b = false;
    walk(node, a, b, &mut found_a, &mut found_b);
    found_a && found_b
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
        // Zero-gap adjacency (CHG-201): panes share their edge — the
        // splitter is a hit band, never a visual gap.
        Axis::Horizontal => {
            let first_w = (rect.w * ratio).round();
            (
                Rect {
                    w: first_w,
                    ..rect
                },
                Rect {
                    x: rect.x + first_w,
                    w: (rect.w - first_w).max(1.0),
                    ..rect
                },
            )
        }
        Axis::Vertical => {
            let first_h = (rect.h * ratio).round();
            (
                Rect {
                    h: first_h,
                    ..rect
                },
                Rect {
                    y: rect.y + first_h,
                    h: (rect.h - first_h).max(1.0),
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
            // The hit band straddles the shared edge (CHG-201).
            let band = match axis {
                Axis::Horizontal => Rect {
                    x: a.x + a.w - SPLITTER * 0.5,
                    y: rect.y,
                    w: SPLITTER,
                    h: rect.h,
                },
                Axis::Vertical => Rect {
                    x: rect.x,
                    y: a.y + a.h - SPLITTER * 0.5,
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
