//! Diff-engine evidence (CHG-190, acceptance `diff_engine`): Myers
//! correctness (equal/insert/delete/replace, a 2000-line case well past
//! the old LCS cutoff), replace-pair line statuses, word-level intraline
//! spans (CJK per character) and the bracket matcher. Pure model —
//! deterministic (`-- --test-threads=1`).

use ridge_gui::diff_engine::{
    line_statuses, matching_bracket, myers_diff, word_diff, DiffOp, LineStatus,
};

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

#[test]
fn myers_diff_covers_the_elementary_shapes() {
    // Equal.
    let ops = myers_diff(&lines("a\nb"), &lines("a\nb"));
    assert!(ops.iter().all(|op| matches!(op, DiffOp::Equal { .. })));
    // Pure insert.
    let ops = myers_diff(&lines("a\nc"), &lines("a\nb\nc"));
    assert!(ops.iter().any(|op| matches!(op, DiffOp::Insert { .. })));
    assert!(!ops.iter().any(|op| matches!(op, DiffOp::Delete { .. })));
    // Pure delete.
    let ops = myers_diff(&lines("a\nb\nc"), &lines("a\nc"));
    assert!(ops.iter().any(|op| matches!(op, DiffOp::Delete { .. })));
    // Replace pair: one delete + one insert.
    let ops = myers_diff(&lines("a\nb\nc"), &lines("a\nX\nc"));
    assert_eq!(
        ops.iter()
            .filter(|op| matches!(op, DiffOp::Delete { .. } | DiffOp::Insert { .. }))
            .count(),
        2,
        "a replace is a delete+insert pair: {ops:?}"
    );
    // Every op index is in range and the equal spine covers both sides.
    for op in &ops {
        match op {
            DiffOp::Equal { old, new } => {
                assert_eq!(lines("a\nb\nc")[*old], lines("a\nX\nc")[*new]);
            }
            DiffOp::Delete { old } => assert!(*old < 3),
            DiffOp::Insert { new } => assert!(*new < 3),
        }
    }
}

#[test]
fn myers_diff_scales_past_the_old_lcs_cutoff() {
    // The old LCS path fell back beyond 1500 rows; Myers must stay exact.
    let old: Vec<String> = (0..2000).map(|i| format!("line {i}")).collect();
    let mut new: Vec<String> = old.clone();
    new.insert(0, "injected".to_string());
    let old_refs: Vec<&str> = old.iter().map(String::as_str).collect();
    let new_refs: Vec<&str> = new.iter().map(String::as_str).collect();
    let ops = myers_diff(&old_refs, &new_refs);
    let inserts = ops
        .iter()
        .filter(|op| matches!(op, DiffOp::Insert { .. }))
        .count();
    let deletes = ops
        .iter()
        .filter(|op| matches!(op, DiffOp::Delete { .. }))
        .count();
    assert_eq!(inserts, 1, "exactly one insertion");
    assert_eq!(deletes, 0, "no deletions");
    assert_eq!(
        ops.iter()
            .filter(|op| matches!(op, DiffOp::Equal { .. }))
            .count(),
        2000
    );
}

#[test]
fn line_statuses_pair_replaces_and_count_pure_deletes() {
    // b→B replace: Changed on the new side, no pure deletion counted.
    let (statuses, deleted) = line_statuses(&lines("a\nb\nc"), &lines("a\nB\nc"));
    assert_eq!(statuses, vec![None, Some(LineStatus::Changed), None]);
    assert_eq!(deleted, 0, "the pair collapsed into Changed");
    // Bare insert = Added; bare delete counts one.
    let (statuses, deleted) = line_statuses(&lines("a\nc"), &lines("a\nb\nc"));
    assert_eq!(statuses, vec![None, Some(LineStatus::Added), None]);
    let (statuses, deleted2) = line_statuses(&lines("a\nb\nc"), &lines("a\nc"));
    assert!(statuses.iter().all(Option::is_none));
    assert_eq!((deleted, deleted2), (0, 1));
    // CJK replace pairs the same way.
    let (statuses, deleted) = line_statuses(&lines("中文\n旧"), &lines("中文\n新"));
    assert_eq!(statuses, vec![None, Some(LineStatus::Changed)]);
    assert_eq!(deleted, 0);
}

#[test]
fn word_diff_marks_changed_spans_cjk_and_latin() {
    let (old_spans, new_spans) = word_diff("hello brave world", "hello bold world");
    assert_eq!(old_spans.len(), 1, "one old span: {old_spans:?}");
    assert_eq!(new_spans.len(), 1, "one new span: {new_spans:?}");
    assert_eq!("hello brave world".get(old_spans[0].start..old_spans[0].end), Some("brave"));
    assert_eq!("hello bold world".get(new_spans[0].start..new_spans[0].end), Some("bold"));
    // CJK: per-character tokenization keeps spans tight.
    let (old_spans, new_spans) = word_diff("中文测试内容", "中文验证内容");
    assert_eq!("中文测试内容".get(old_spans[0].start..old_spans[0].end), Some("测试"));
    assert_eq!("中文验证内容".get(new_spans[0].start..new_spans[0].end), Some("验证"));
    // Identical text: no spans.
    let (old_spans, new_spans) = word_diff("same", "same");
    assert!(old_spans.is_empty() && new_spans.is_empty());
}

#[test]
fn matching_bracket_finds_pairs_in_both_directions() {
    let text = "fn main() { let x = [1, (2)]; }";
    // At the `(` of main().
    let (open, close) = matching_bracket(text, 8).expect("paren pair");
    assert_eq!(text.get(open..=open), Some("("));
    assert_eq!(text.get(close..=close), Some(")"));
    // From the closing `}` backwards to its opener.
    let (open, close) = matching_bracket(text, text.len() - 1).expect("brace pair");
    assert_eq!(text.get(open..=open), Some("{"));
    assert_eq!(text.get(close..=close), Some("}"));
    // Nested inner bracket resolves its own partner.
    let (open, close) = matching_bracket(text, 20).expect("bracket pair");
    assert_eq!((text[open..=open].to_string(), text[close..=close].to_string()), ("[".into(), "]".into()));
    // No bracket nearby: none.
    assert_eq!(matching_bracket("plain text", 4), None);
}

#[test]
fn side_by_side_pairs_delete_add_runs() {
    use ridge_gui::diff_view::{side_by_side_rows, DiffLine, FileDiff, Hunk, LineKind};
    let diff = FileDiff {
        path: "x.txt".into(),
        hunks: vec![Hunk {
            header: "@@ -1,3 +1,3 @@".into(),
            lines: vec![
                DiffLine { kind: LineKind::Del, text: "old".into() },
                DiffLine { kind: LineKind::Add, text: "new".into() },
                DiffLine { kind: LineKind::Context, text: "same".into() },
            ],
        }],
    };
    let rows = side_by_side_rows(&diff);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].changed, "the delete/add pair flags as changed");
    assert_eq!(rows[0].old.as_ref().map(|(n, _)| *n), Some(1));
    assert_eq!(rows[0].new.as_ref().map(|(n, _)| *n), Some(1));
    assert!(!rows[1].changed);
    assert_eq!(rows[1].old.as_ref().map(|(_, t)| t.as_str()), Some("same"));
    // One-sided rows survive as pure drops/adds.
    let diff = FileDiff {
        path: "y.txt".into(),
        hunks: vec![Hunk {
            header: "@@ -1,1 +1,2 @@".into(),
            lines: vec![
                DiffLine { kind: LineKind::Add, text: "a".into() },
                DiffLine { kind: LineKind::Add, text: "b".into() },
            ],
        }],
    };
    let rows = side_by_side_rows(&diff);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.old.is_none() && !r.changed));
}
