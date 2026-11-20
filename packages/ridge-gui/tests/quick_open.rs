//! Quick-open evidence (CHG-170, acceptance `quick-open`): the fuzzy
//! filter is a case-insensitive subsequence match ranked by match
//! compactness then first-hit position; empty queries list everything.
//! Pure function — deterministic (`-- --test-threads=1`).

use ridge_gui::quick_open::{fuzzy_filter, QuickOpenState};

fn candidates(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

#[test]
fn subsequence_matching_is_case_insensitive() {
    let list = candidates(&["src/main.rs", "README.md", "src/lib.rs"]);
    let hits = fuzzy_filter("smain", &list);
    assert_eq!(hits, vec![0], "s…main subsequence hits src/main.rs");
    let hits = fuzzy_filter("README", &list);
    assert_eq!(hits, vec![1]);
    let hits = fuzzy_filter("zzz", &list);
    assert!(hits.is_empty(), "no match stays empty");
}

#[test]
fn ranking_prefers_compact_then_early_matches() {
    let list = candidates(&["a_long_long_name_target", "target", "xx_target"]);
    let hits = fuzzy_filter("target", &list);
    // The exact compact span wins, then the earlier first hit.
    assert_eq!(hits[0], 1, "compact span first: {hits:?}");
    assert_eq!(hits, vec![1, 2, 0], "{hits:?}");
}

#[test]
fn empty_query_lists_everything_in_order() {
    let list = candidates(&["b", "a", "c"]);
    assert_eq!(fuzzy_filter("", &list), vec![0, 1, 2]);
    let mut state = QuickOpenState::default();
    state.open_with(list);
    assert_eq!(state.cursor, 0);
    assert!(state.query.is_empty());
}
