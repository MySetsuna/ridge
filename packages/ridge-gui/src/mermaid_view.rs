//! Mermaid flowchart subset (CHG-161): real parsing, layered layout and
//! egui painter rendering — never a screenshot mock. Unsupported syntax
//! returns `Err` and the markdown layer falls back to a code block with an
//! honest note. Supported: `graph`/`flowchart` with TD/TB/LR/RL, node ids
//! with `[label]` or `"quoted label"`, edges `-->` / `---` / `-.->` with
//! `|label|` or `-- label -->` forms, and `subgraph … end` wrappers.

use eframe::egui;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdgeStyle {
    Arrow,
    Line,
    Dashed,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub layer: usize,
    pub rect: egui::Rect,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub style: EdgeStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    TopDown,
    LeftRight,
}

#[derive(Debug, Clone)]
pub struct Diagram {
    pub direction: Direction,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

/// Parse the supported flowchart subset. Any unsupported construct yields
/// `Err` so the caller can fall back honestly.
pub fn parse(source: &str) -> Result<Diagram, String> {
    let mut direction = None;
    let mut ids: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut edges: Vec<(String, String, Option<String>, EdgeStyle)> = Vec::new();
    let mut in_subgraph = false;

    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if direction.is_none() {
            let dir = if lower.starts_with("graph ") || lower.starts_with("flowchart ") {
                let tail = lower.split_whitespace().nth(1).unwrap_or("");
                match tail {
                    "td" | "tb" => Some(Direction::TopDown),
                    "lr" => Some(Direction::LeftRight),
                    "rl" => Some(Direction::LeftRight), // rendered LTR in the subset
                    _ => return Err(format!("unsupported mermaid direction: {tail}")),
                }
            } else {
                return Err("mermaid flowchart must open with graph/flowchart".into())
            };
            direction = dir;
            continue;
        }
        if lower.starts_with("subgraph") {
            in_subgraph = true;
            continue;
        }
        if lower == "end" {
            in_subgraph = false;
            continue;
        }
        let _ = in_subgraph;
        for unsupported in ["classdef", "click ", "style ", "linkstyle", "styleDef"] {
            if lower.starts_with(unsupported) {
                return Err(format!("unsupported mermaid construct: {unsupported}"));
            }
        }
        // Edge forms: `A --> B`, `A -- text --> B`, `A -->|text| B`,
        // `A --- B`, `A -.-> B`.
        if let Some((left, rest)) = split_edge(line) {
            let (label, right) = strip_edge_label(rest);
            let style = edge_style(left.1);
            let (from, from_label) = parse_node(left.0.trim())
                .unwrap_or_else(|| (left.0.trim().to_string(), left.0.trim().to_string()));
            let (to, to_label) = parse_node(right.trim())
                .unwrap_or_else(|| (right.trim().to_string(), right.trim().to_string()));
            push_node(&mut ids, &mut labels, &from);
            push_node(&mut ids, &mut labels, &to);
            if left.0.trim().contains(['[', '{']) {
                if let Some(index) = ids.iter().position(|existing| *existing == from) {
                    labels[index] = from_label;
                }
            }
            if right.trim().contains(['[', '{']) {
                if let Some(index) = ids.iter().position(|existing| *existing == to) {
                    labels[index] = to_label;
                }
            }
            edges.push((from, to, label, style));
            continue;
        }
        // Node declaration: `A[label]`, `A["label"]`, or bare `A`.
        if let Some((id, label)) = parse_node(line) {
            push_node(&mut ids, &mut labels, &id);
            if let Some(index) = ids.iter().position(|existing| *existing == id) {
                labels[index] = label;
            }
            continue;
        }
        return Err(format!("unsupported mermaid line: {line}"));
    }

    let Some(direction) = direction else {
        return Err("mermaid flowchart missing direction".into());
    };
    if ids.is_empty() {
        return Err("mermaid flowchart has no nodes".into());
    }

    let mut nodes: Vec<Node> = ids
        .iter()
        .zip(labels.iter())
        .map(|(id, label)| Node {
            id: id.clone(),
            label: label.clone(),
            layer: 0,
            rect: egui::Rect::NOTHING,
        })
        .collect();
    let edges: Vec<Edge> = edges
        .into_iter()
        .map(|(from, to, label, style)| Edge {
            from: nodes.iter().position(|n| n.id == from).expect("node indexed"),
            to: nodes.iter().position(|n| n.id == to).expect("node indexed"),
            label,
            style,
        })
        .collect();

    // Longest-path layering from in-degree-zero roots (deterministic order).
    let mut indegree = vec![0usize; nodes.len()];
    for edge in &edges {
        indegree[edge.to] += 1;
    }
    let mut layer = vec![0usize; nodes.len()];
    let mut queue: Vec<usize> = (0..nodes.len()).filter(|n| indegree[*n] == 0).collect();
    let mut seen = 0usize;
    while let Some(node) = queue.first().copied() {
        queue.remove(0);
        seen += 1;
        for edge in edges.iter().filter(|edge| edge.from == node) {
            layer[edge.to] = layer[edge.to].max(layer[node] + 1);
            indegree[edge.to] -= 1;
            if indegree[edge.to] == 0 {
                queue.push(edge.to);
            }
        }
    }
    if seen != nodes.len() {
        // Cycles: clamp remaining nodes to the layer they reached.
        for (index, node) in nodes.iter_mut().enumerate() {
            node.layer = layer[index];
        }
    } else {
        for (index, node) in nodes.iter_mut().enumerate() {
            node.layer = layer[index];
        }
    }
    Ok(Diagram {
        direction,
        nodes,
        edges,
    })
}

/// Deterministic layered layout: same-layer nodes sit side by side at equal
/// pitch; layers stack along the direction axis. No overlaps by construction.
pub fn layout(diagram: &mut Diagram) {
    let mut per_layer: Vec<Vec<usize>> = Vec::new();
    for (index, node) in diagram.nodes.iter().enumerate() {
        while per_layer.len() <= node.layer {
            per_layer.push(Vec::new());
        }
        per_layer[node.layer].push(index);
    }
    let node_w = 150.0;
    let node_h = 46.0;
    let gap = 36.0;
    for (layer, members) in per_layer.iter().enumerate() {
        for (slot, index) in members.iter().enumerate() {
            let offset = (members.len() as f32 - 1.0) / 2.0;
            let (x, y) = match diagram.direction {
                Direction::TopDown => (
                    (slot as f32 - offset) * (node_w + gap),
                    layer as f32 * (node_h + gap),
                ),
                Direction::LeftRight => (
                    layer as f32 * (node_w + gap),
                    (slot as f32 - offset) * (node_h + gap),
                ),
            };
            diagram.nodes[*index].rect = egui::Rect::from_min_size(
                egui::pos2(x, y),
                egui::vec2(node_w, node_h),
            );
        }
    }
}

/// Paint the diagram: rounded node boxes with labels, edges as straight
/// arrows/lines/dashes with optional labels.
pub fn draw(ui: &mut egui::Ui, diagram: &Diagram) -> egui::Response {
    let mut bounds = egui::Rect::NOTHING;
    for node in &diagram.nodes {
        bounds = bounds.union(node.rect);
    }
    let size = bounds.size() + egui::vec2(48.0, 48.0);
    let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let origin = response.rect.min + egui::vec2(24.0 - bounds.min.x, 24.0 - bounds.min.y);
    let to_screen = |point: egui::Pos2| egui::pos2(point.x + origin.x, point.y + origin.y);

    for edge in &diagram.edges {
        let from = diagram.nodes[edge.from].rect.center();
        let to = diagram.nodes[edge.to].rect.center();
        let start = to_screen(edge_point(diagram.nodes[edge.from].rect, to));
        let end = to_screen(edge_point(diagram.nodes[edge.to].rect, from));
        let color = ui.visuals().text_color();
        let stroke = match edge.style {
            EdgeStyle::Dashed => egui::Stroke::new(1.2, color),
            _ => egui::Stroke::new(1.6, color),
        };
        if edge.style == EdgeStyle::Dashed {
            let mut t = 0.0;
            while t < 1.0 {
                let a = start.lerp(end, t);
                let b = start.lerp(end, (t + 0.06).min(1.0));
                painter.line_segment([a, b], stroke);
                t += 0.12;
            }
        } else {
            painter.line_segment([start, end], stroke);
        }
        if edge.style == EdgeStyle::Arrow {
            let dir = (end - start).normalized();
            let normal = egui::vec2(-dir.y, dir.x);
            let tip = end;
            let base = end - dir * 9.0;
            painter.add(egui::Shape::convex_polygon(
                vec![tip, base + normal * 4.0, base - normal * 4.0],
                color,
                egui::Stroke::NONE,
            ));
        }
        if let Some(label) = &edge.label {
            let mid = start.lerp(end, 0.5);
            painter.text(
                mid,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(11.0),
                ui.visuals().weak_text_color(),
            );
        }
    }

    for node in &diagram.nodes {
        let rect = egui::Rect::from_min_size(
            to_screen(node.rect.min),
            node.rect.size(),
        );
        painter.rect_filled(rect, 8.0, ui.visuals().faint_bg_color);
        painter.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.2, ui.visuals().text_color()),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            &node.label,
            egui::FontId::proportional(13.0),
            ui.visuals().text_color(),
        );
    }
    response
}

fn edge_point(rect: egui::Rect, toward: egui::Pos2) -> egui::Pos2 {
    let center = rect.center();
    let dir = (toward - center).normalized();
    let half = rect.size() / 2.0;
    let scale = if dir.x.abs() * half.y > dir.y.abs() * half.x {
        half.x / dir.x.abs().max(1e-6)
    } else {
        half.y / dir.y.abs().max(1e-6)
    };
    center + dir * scale.min(half.x.max(half.y))
}

fn edge_style(kind: &str) -> EdgeStyle {
    match kind {
        "dashed" => EdgeStyle::Dashed,
        "arrow" => EdgeStyle::Arrow,
        _ => EdgeStyle::Line,
    }
}

fn split_edge(line: &str) -> Option<((String, &'static str), &str)> {
    // `A -- label --> B`: the label rides between plain dashes before -->.
    if let Some(index) = line.find(" -- ") {
        let rest = &line[index + 4..];
        if rest.contains("-->") {
            return Some(((line[..index].to_string(), "arrow"), rest));
        }
    }
    for (marker, kind) in [
        (" -->|", "arrow"),
        (" -.->|", "dashed"),
        (" ---|", "line"),
        (" --> ", "arrow"),
        (" -.-> ", "dashed"),
        (" --- ", "line"),
    ] {
        if let Some(index) = line.find(marker) {
            return Some(((line[..index].to_string(), kind), &line[index + marker.len()..]));
        }
    }
    None
}

fn strip_edge_label(rest: &str) -> (Option<String>, &str) {
    let rest = rest.trim();
    if let Some(end) = rest.find('|') {
        let label = rest[..end].trim().to_string();
        let right = &rest[end + 1..];
        return (Some(label), right);
    }
    if let Some(index) = rest.find(" --> ") {
        let label = rest[..index].trim().to_string();
        return (Some(label), &rest[index + 5..]);
    }
    if let Some(index) = rest.find(" -- ") {
        let label = rest[..index].trim().to_string();
        return (Some(label), &rest[index + 4..]);
    }
    (None, rest)
}

fn parse_node(line: &str) -> Option<(String, String)> {
    let line = line.trim().trim_end_matches(';');
    if line.is_empty() {
        return None;
    }
    if let Some(open) = line.find(['[', '{']) {
        let id = line[..open].trim().to_string();
        let close = if line.as_bytes()[open] == b'[' { ']' } else { '}' };
        let end = line.rfind(close)?;
        let mut label = line[open + 1..end].trim().to_string();
        label = label.trim_matches('"').to_string();
        if id.is_empty() {
            return None;
        }
        return Some((id, label));
    }
    if line.contains(' ') {
        return None;
    }
    Some((line.to_string(), line.to_string()))
}

fn push_node(ids: &mut Vec<String>, labels: &mut Vec<String>, id: &str) {
    if !ids.iter().any(|existing| existing == id) {
        ids.push(id.to_string());
        labels.push(id.to_string());
    }
}
