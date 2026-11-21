//! Git graph evidence (CHG-174, acceptance `git_graph`): the tauri-era
//! `GitGraph.test.ts` layout assertions, ported one-to-one onto the Rust
//! lane-layout port. Pure model — deterministic (`-- --test-threads=1`).

use ridge_gui::git_graph::{layout_graph, color_for_lane, GraphCommit, GraphOptions, Seg};

fn opts() -> GraphOptions {
    GraphOptions {
        dx: 10.0,
        dy: 20.0,
        pad_x: 5.0,
        pad_y: 10.0,
        expanded_extra: 0.0,
    }
}

fn commit(hash: &str, parents: &[&str]) -> GraphCommit {
    GraphCommit {
        hash: hash.to_string(),
        parents: parents.iter().map(|p| p.to_string()).collect(),
    }
}

#[test]
fn renders_a_single_linear_chain_in_lane_0() {
    let commits = [
        commit("c", &["b"]),
        commit("b", &["a"]),
        commit("a", &[]),
    ];
    let out = layout_graph(&commits, opts(), None);
    assert_eq!(out.dots.len(), 3);
    assert!(out.dots.iter().all(|d| d.cx == 5.0), "one lane wide");
    // Three rows at padY, padY+dy, padY+2*dy.
    let ys: Vec<f32> = out.dots.iter().map(|d| d.cy).collect();
    assert_eq!(ys, vec![10.0, 30.0, 50.0]);
    // Width is one lane wide: padX*2 + dx.
    assert_eq!(out.width, 5.0 + 5.0 + 10.0);
}

#[test]
fn opens_a_fresh_lane_for_each_parent_of_a_merge_commit() {
    // m has two parents — A on the trunk, F unseen. m sits in lane 0;
    // the new parent F opens lane 1.
    let commits = [
        commit("m", &["a", "f"]),
        commit("a", &[]),
        commit("f", &[]),
    ];
    let out = layout_graph(&commits, opts(), None);
    let dot = |hash: &str| {
        out.dots
            .iter()
            .find(|d| d.hash == hash)
            .unwrap_or_else(|| panic!("dot {hash}"))
    };
    assert_eq!(dot("m").cx, 5.0);
    // `a` reuses the trunk lane (continuation of m's first parent).
    assert_eq!(dot("a").cx, 5.0);
    // `f` lands in the second lane the merge opened.
    assert_eq!(dot("f").cx, 15.0);
}

#[test]
fn emits_a_curve_for_the_merge_leg_into_a_new_lane() {
    let commits = [
        commit("m", &["a", "f"]),
        commit("a", &[]),
        commit("f", &[]),
    ];
    let out = layout_graph(&commits, opts(), None);
    // Any curve segment confirms the merge leg is a bezier, not a line.
    assert!(
        out.lines.iter().any(|line| matches!(line.seg, Seg::Curve { .. })),
        "merge leg must render as a cubic bezier"
    );
}

#[test]
fn reuses_a_freed_lane_before_extending_width() {
    // Lane 1 frees mid-graph (branch A dies); the next branch must slot
    // back into lane 1 instead of opening lane 2.
    //
    //   m    ← merges trunk + branchA
    //   |\
    //   | a  ← tip of branchA
    //   |
    //   t1   ← trunk (no parent in this slice — lane 1 frees up)
    //   |
    //   t2   ← trunk parent
    //   |\
    //   | b  ← branchB starts here — should reuse lane 1
    let commits = [
        commit("m", &["t1", "a"]),
        commit("a", &[]), // branch A dies — lane 1 frees
        commit("t1", &["t2"]),
        commit("t2", &["t3", "b"]), // opens new lane for b
        commit("b", &[]),
        commit("t3", &[]),
    ];
    let out = layout_graph(&commits, opts(), None);
    let b = out.dots.iter().find(|d| d.hash == "b").expect("dot b");
    assert_eq!(b.cx, 15.0, "lane 1 reused, width did not grow");
    // 2 lanes total: padX*2 + 2*dx.
    assert_eq!(out.width, 5.0 + 5.0 + 2.0 * 10.0);
}

#[test]
fn colors_are_deterministic_for_the_same_input() {
    let commits = [commit("abc123", &[])];
    let out1 = layout_graph(&commits, opts(), None);
    let out2 = layout_graph(&commits, opts(), None);
    assert_eq!(out1.dots[0].lane, out2.dots[0].lane);
    assert_eq!(
        color_for_lane(out1.dots[0].lane),
        color_for_lane(out2.dots[0].lane)
    );
    assert_eq!(out1, out2, "whole layout is deterministic");
}

#[test]
fn handles_an_empty_commit_list() {
    let out = layout_graph(&[], opts(), None);
    assert!(out.dots.is_empty());
    assert!(out.lines.is_empty());
    assert_eq!(out.total_height, 0.0);
}

#[test]
fn emits_exactly_one_dot_per_commit_hash() {
    // The old keyed-each invariant: duplicate hashes would silently drop
    // rows. Lock it.
    let commits = [
        commit("m", &["a", "b"]),
        commit("a", &["c"]),
        commit("b", &["c"]),
        commit("c", &[]),
    ];
    let out = layout_graph(&commits, opts(), None);
    let mut seen = std::collections::HashSet::new();
    for dot in &out.dots {
        assert!(seen.insert(dot.hash.clone()), "duplicate dot hash");
    }
    assert_eq!(seen.len(), commits.len());
}

#[test]
fn total_height_covers_the_bottom_dot_edge_for_tall_pad_y() {
    // padY > dy/2 used to under-count the height (last dot clipped).
    let commits = [commit("a", &[]), commit("b", &[])];
    let out = layout_graph(
        &commits,
        GraphOptions {
            dx: 10.0,
            dy: 20.0,
            pad_x: 5.0,
            pad_y: 18.0,
            expanded_extra: 0.0,
        },
        None,
    );
    // Last dot center: 18 + 20 = 38. totalHeight: 38 + 18 = 56.
    assert_eq!(out.total_height, 56.0);
}
