//! Git history graph (CHG-174): a faithful port of the tauri-era
//! `gitGraphLayout.ts` pure lane-layout algorithm plus the egui painters
//! for its dots and lane lines. The layout is a deterministic pure
//! function (newest-first commits → dots + segments); painting is a thin
//! renderer over it. Algorithm invariants: one lane per active head, freed
//! interior lanes are reused before the width grows, merge legs sweep as
//! cubic beziers into their parent lane, and exactly one dot exists per
//! commit hash.

use eframe::egui;

/// One commit's topology input (newest-first order, like `git log`).
#[derive(Clone, Debug, PartialEq)]
pub struct GraphCommit {
    pub hash: String,
    pub parents: Vec<String>,
}

/// One rendered commit dot.
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub hash: String,
    pub cx: f32,
    pub cy: f32,
    pub lane: usize,
}

/// A lane line segment: vertical continuation or merge-leg cubic bezier
/// (`P0=(x0,y0)`, controls `(x0, y0+row_h/2)` / `(x1, y0+row_h/2)`,
/// `P3=(x1, y1)` — the `M x0 cy C x0 ymid, x1 ymid, x1 cy+rowH` sweep).
#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    Vertical { x: f32, y0: f32, y1: f32 },
    Curve { x0: f32, y0: f32, x1: f32, y1: f32 },
}

/// One rendered line, colored by its lane index.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub seg: Seg,
    pub lane: usize,
}

/// Row dimensions — the single source of truth both the graph and the
/// commit rows align on (the old `DEFAULT_DX`/`DEFAULT_DY` contract).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphOptions {
    pub dx: f32,
    pub dy: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    /// A commit with an inline detail panel gets `expanded_extra` more
    /// height, pushing later rows down so text stays dot-aligned.
    pub expanded_extra: f32,
}

impl Default for GraphOptions {
    fn default() -> Self {
        Self {
            dx: 14.0,
            dy: 30.0,
            pad_x: 10.0,
            pad_y: 16.0,
            expanded_extra: 0.0,
        }
    }
}

/// The layout result: dots, lane lines and the true bounding box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutOutput {
    pub dots: Vec<Dot>,
    pub lines: Vec<Line>,
    pub width: f32,
    pub row_height: f32,
    pub total_height: f32,
}

/// The 8-color lane palette (tailwind hues that read on dark surfaces).
const PALETTE: [egui::Color32; 8] = [
    egui::Color32::from_rgb(0xa7, 0x8b, 0xfa), // violet-400
    egui::Color32::from_rgb(0x34, 0xd3, 0x99), // emerald-400
    egui::Color32::from_rgb(0xf4, 0x72, 0xb6), // pink-400
    egui::Color32::from_rgb(0xfb, 0xbf, 0x24), // amber-400
    egui::Color32::from_rgb(0x60, 0xa5, 0xfa), // blue-400
    egui::Color32::from_rgb(0xfb, 0x92, 0x3c), // orange-400
    egui::Color32::from_rgb(0x22, 0xd3, 0xee), // cyan-400
    egui::Color32::from_rgb(0xa3, 0xe6, 0x35), // lime-400
];

/// Lane-based coloring: a lane reads as "one branch, one color". Lane
/// reuse after GC may repeat a color — the same accepted limitation the
/// old layout documents (VS Code GitGraph parity).
pub fn color_for_lane(lane: usize) -> egui::Color32 {
    PALETTE[lane % PALETTE.len()]
}

/// Compute the lane layout for `commits` (newest-first). Pure and
/// deterministic — no IO, no state.
pub fn layout_graph(commits: &[GraphCommit], options: GraphOptions, expanded_hash: Option<&str>) -> LayoutOutput {
    let GraphOptions {
        dx,
        dy,
        pad_x,
        pad_y,
        expanded_extra,
    } = options;
    let mut lanes: Vec<Option<String>> = Vec::new();
    let mut dots = Vec::new();
    let mut lines = Vec::new();
    let mut max_lane = 0usize;
    let mut cy = pad_y;
    let mut last_dot_cy = pad_y;

    for commit in commits {
        let this_row = if expanded_hash == Some(commit.hash.as_str()) {
            dy + expanded_extra.max(0.0)
        } else {
            dy
        };
        let my_lane = lane_index_for(&mut lanes, &commit.hash);
        max_lane = max_lane.max(my_lane);

        // Verticals for OTHER surviving lanes (before the dot paints).
        for (lane, occupied) in lanes.iter().enumerate() {
            if lane == my_lane || occupied.is_none() {
                continue;
            }
            lines.push(Line {
                seg: Seg::Vertical {
                    x: pad_x + lane as f32 * dx,
                    y0: cy,
                    y1: cy + this_row,
                },
                lane,
            });
        }

        dots.push(Dot {
            hash: commit.hash.clone(),
            cx: pad_x + my_lane as f32 * dx,
            cy,
            lane: my_lane,
        });
        last_dot_cy = cy;

        // Continuation: my lane hands over to the first parent.
        let primary = commit.parents.first().cloned();
        lanes[my_lane] = primary.clone();
        if primary.is_some() {
            lines.push(Line {
                seg: Seg::Vertical {
                    x: pad_x + my_lane as f32 * dx,
                    y0: cy,
                    y1: cy + this_row,
                },
                lane: my_lane,
            });
        }

        // Merge legs — extra parents open (or reuse) lanes.
        for parent in commit.parents.iter().skip(1) {
            let parent_lane = lane_index_for(&mut lanes, parent);
            if parent_lane == my_lane {
                continue;
            }
            lines.push(Line {
                seg: Seg::Curve {
                    x0: pad_x + my_lane as f32 * dx,
                    y0: cy,
                    x1: pad_x + parent_lane as f32 * dx,
                    y1: cy + this_row,
                },
                lane: parent_lane,
            });
            max_lane = max_lane.max(parent_lane);
        }

        // GC trailing free lanes; interior nulls stay for reuse.
        while matches!(lanes.last(), Some(None)) {
            lanes.pop();
        }
        cy += this_row;
    }

    LayoutOutput {
        dots,
        lines,
        width: pad_x * 2.0 + (max_lane + 1) as f32 * dx,
        row_height: dy,
        total_height: if commits.is_empty() {
            0.0
        } else {
            last_dot_cy + pad_y
        },
    }
}

/// The lane owning `hash`, or the leftmost free slot, or a fresh tail lane.
fn lane_index_for(lanes: &mut Vec<Option<String>>, hash: &str) -> usize {
    if let Some(index) = lanes.iter().position(|slot| slot.as_deref() == Some(hash)) {
        return index;
    }
    if let Some(index) = lanes.iter().position(Option::is_none) {
        lanes[index] = Some(hash.to_string());
        return index;
    }
    lanes.push(Some(hash.to_string()));
    lanes.len() - 1
}

/// Paint one layout into `rect` (dots + lane lines only; the commit meta
/// column is the caller's job and aligns on `row_height`).
pub fn paint_graph(ui: &mut egui::Ui, rect: egui::Rect, layout: &LayoutOutput) {
    let painter = ui.painter_at(rect);
    let offset = rect.min;
    let stroke_for = |lane: usize| egui::Stroke::new(1.5, color_for_lane(lane));
    for line in &layout.lines {
        match line.seg {
            Seg::Vertical { x, y0, y1 } => {
                painter.line_segment(
                    [
                        egui::pos2(offset.x + x, offset.y + y0),
                        egui::pos2(offset.x + x, offset.y + y1),
                    ],
                    stroke_for(line.lane),
                );
            }
            Seg::Curve { x0, y0, x1, y1 } => {
                let y_mid = (y0 + y1) * 0.5;
                let shape = egui::epaint::CubicBezierShape::from_points_stroke(
                    [
                        egui::pos2(offset.x + x0, offset.y + y0),
                        egui::pos2(offset.x + x0, offset.y + y_mid),
                        egui::pos2(offset.x + x1, offset.y + y_mid),
                        egui::pos2(offset.x + x1, offset.y + y1),
                    ],
                    false,
                    egui::Color32::TRANSPARENT,
                    stroke_for(line.lane),
                );
                painter.add(shape);
            }
        }
    }
    for dot in &layout.dots {
        painter.circle_filled(
            egui::pos2(offset.x + dot.cx, offset.y + dot.cy),
            4.5,
            color_for_lane(dot.lane),
        );
    }
}
