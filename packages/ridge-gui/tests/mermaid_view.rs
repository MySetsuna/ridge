//! Mermaid subset evidence (CHG-161, acceptance `mermaid-view`).
//!
//! Flowchart subset parsing is exact (direction, node labels, edge styles,
//! edge labels, longest-path layering), layered layout never overlaps, the
//! egui painter renders without panicking, and unsupported syntax falls
//! back to a code block honestly. Pure logic + render smoke — deterministic
//! (`-- --test-threads=1`).

use ridge_gui::mermaid_view::{parse, EdgeStyle};

#[test]
fn mermaid_flowchart_parses_layouts_and_renders() {
    let source = "graph TD\n  A[开始] --> B{判断}\n  A --> C[结束]\n  B -->|是| C\n  B -.-> D[重试]\n";
    let mut diagram = parse(source).expect("subset parses");
    assert_eq!(diagram.nodes.len(), 4);
    assert_eq!(diagram.edges.len(), 4);
    assert_eq!(diagram.nodes[0].label, "开始");
    assert_eq!(diagram.nodes[1].label, "判断");

    // Longest-path layering: A=0; B,C wait — C is reached from A directly
    // AND from B, so C lands at layer 2 (longest path wins).
    let layer_of = |id: &str| diagram.nodes.iter().find(|n| n.id == id).unwrap().layer;
    assert_eq!(layer_of("A"), 0);
    assert_eq!(layer_of("B"), 1);
    assert_eq!(layer_of("C"), 2);
    assert_eq!(layer_of("D"), 2);

    // Edge styles and labels.
    let dashed = diagram
        .edges
        .iter()
        .find(|edge| edge.style == EdgeStyle::Dashed)
        .expect("dashed edge present");
    assert_eq!(diagram.nodes[dashed.to].id, "D");
    let labeled = diagram
        .edges
        .iter()
        .find(|edge| edge.label.as_deref() == Some("是"))
        .expect("edge label preserved");
    assert_eq!(diagram.nodes[labeled.from].id, "B");

    // Layout: no two node rects overlap.
    ridge_gui::mermaid_view::layout(&mut diagram);
    for (i, a) in diagram.nodes.iter().enumerate() {
        for b in &diagram.nodes[i + 1..] {
            assert!(
                !a.rect.intersects(b.rect),
                "layout must not overlap: {} vs {}",
                a.id,
                b.id
            );
        }
    }

    // LR direction lays layers out horizontally.
    let mut lr = parse("graph LR\n  X --> Y\n  Y --> Z\n").expect("lr parses");
    ridge_gui::mermaid_view::layout(&mut lr);
    let x = lr.nodes.iter().find(|n| n.id == "X").unwrap().rect;
    let z = lr.nodes.iter().find(|n| n.id == "Z").unwrap().rect;
    assert!(z.min.x > x.min.x, "LR layers advance along x");

    // Render smoke in a live egui context.
    let ctx = eframe::egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ctx| {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            ridge_gui::mermaid_view::draw(ui, &diagram);
        });
    });
    output.textures_delta.clear();

    // Unsupported syntax falls back honestly (Err, never a fake render).
    assert!(parse("classDef foo fill:#f00\n").is_err());
    assert!(parse("sequenceDiagram\n  A->>B: hi\n").is_err());
    // -- label --> form parses with its label.
    let mut labeled2 = parse("graph TD\n  A -- 是 --> B\n").expect("dash-label form");
    assert_eq!(
        labeled2.edges[0].label.as_deref(),
        Some("是"),
        "dash-form edge label preserved"
    );
    let _ = &mut labeled2;
}
