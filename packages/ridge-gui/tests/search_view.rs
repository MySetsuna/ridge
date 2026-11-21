//! Search surface evidence (CHG-175, acceptance `search_view`): the pure
//! request-contract and grouping models, plus a real kernel round-trip —
//! text search with all three toggles and glob filters, filename search,
//! invalid-glob diagnostics and a real on-disk replace verified by
//! re-search. Deterministic: `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::search_service::{
    command_request, diagnostics_args, filename_search_args, replace_args, split_globs,
    text_search_args, SearchOutcome, SearchQuery, SearchService,
};
use ridge_gui::search_view::{group_results, SearchViewState};
use ridge_core::fs::search::SearchResult;

fn hit(file: &str, line: usize) -> SearchResult {
    SearchResult {
        file: file.to_string(),
        line,
        column: 1,
        content: format!("line {line}"),
        match_text: None,
    }
}

#[test]
fn command_requests_match_the_kernel_contract() {
    let envelope = command_request(
        "text_search",
        serde_json::json!({"x": 1}),
        &[r"C:\root".to_string()],
        "00000000-0000-4000-8000-000000000001",
    );
    assert_eq!(envelope["method"], "text_search");
    assert_eq!(envelope["args"]["x"], 1);
    assert_eq!(envelope["native"], true);
    assert_eq!(envelope["connectionId"], "00000000-0000-4000-8000-000000000001");
    assert_eq!(envelope["roots"], serde_json::json!([r"C:\root"]));

    let options = SearchQuery {
        query: "needle".into(),
        case_sensitive: true,
        use_regex: true,
        whole_word: true,
        max_results: Some(500),
        include_globs: vec!["*.rs".into()],
        exclude_globs: vec!["target/**".into()],
    };
    let args = text_search_args(r"C:\root", &options);
    assert_eq!(args["root"], r"C:\root");
    assert_eq!(args["query"], "needle");
    assert_eq!(args["caseSensitive"], true);
    assert_eq!(args["useRegex"], true);
    assert_eq!(args["wholeWord"], true);
    assert_eq!(args["maxResults"], 500);
    assert_eq!(args["includeGlobs"], serde_json::json!(["*.rs"]));
    assert_eq!(args["excludeGlobs"], serde_json::json!(["target/**"]));

    let filename = filename_search_args(r"C:\root", "c.txt");
    assert_eq!(filename["pattern"], "c.txt");

    let replace = replace_args(
        r"C:\root",
        "old",
        "new",
        &["a.txt".into()],
        false,
        true,
    );
    assert_eq!(replace["search"], "old");
    assert_eq!(replace["replace"], "new");
    assert_eq!(replace["files"], serde_json::json!(["a.txt"]));
    assert_eq!(replace["useRegex"], true);

    let diagnostics = diagnostics_args(&["[bad".into()], &[]);
    assert_eq!(diagnostics["includeGlobs"], serde_json::json!(["[bad"]));
}

#[test]
fn split_globs_parses_comma_lists() {
    assert_eq!(split_globs(" *.rs , src/** ,, "), vec!["*.rs", "src/**"]);
    assert!(split_globs("").is_empty());
}

#[test]
fn group_results_groups_by_file_in_line_order() {
    let flat = vec![
        hit("b.txt", 3),
        hit("a.txt", 2),
        hit("b.txt", 1),
        hit("a.txt", 1),
    ];
    let groups = group_results(&flat);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].file, "a.txt", "first-seen file order");
    assert_eq!(groups[1].file, "b.txt");
    let a_lines: Vec<usize> = groups[0].hits.iter().map(|h| h.line).collect();
    assert_eq!(a_lines, vec![1, 2], "hits sorted by line");
    let b_lines: Vec<usize> = groups[1].hits.iter().map(|h| h.line).collect();
    assert_eq!(b_lines, vec![1, 3]);
}

fn wait_outcome(service: &mut SearchService) -> SearchOutcome {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(outcome) = service.poll() {
            return outcome;
        }
        assert!(Instant::now() < deadline, "search outcome deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn text_results(service: &mut SearchService, root: &str, query: &SearchQuery) -> Vec<SearchResult> {
    service.text_search(root, query);
    match wait_outcome(service) {
        SearchOutcome::Text { results, .. } => results,
        other => panic!("expected text results, got {other:?}"),
    }
}

#[test]
fn search_and_replace_round_trip_through_the_kernel() {
    let root = std::env::temp_dir().join(format!("ridge-search-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(root.join("sub")).expect("fixture dirs");
    std::fs::write(
        root.join("a.txt"),
        "Hello world\nfoo BAR baz\nhello again\n",
    )
    .expect("a.txt");
    std::fs::write(root.join("b.rs"), "fn foo() {}\n// barfoo\n").expect("b.rs");
    std::fs::write(root.join("sub/c.txt"), "needle here\n").expect("c.txt");

    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut service = SearchService::new(kernel.endpoint.clone());
    let root_str = root.display().to_string();

    // Plain (case-insensitive) search finds both `hello` lines in a.txt.
    let plain = SearchQuery {
        query: "hello".into(),
        ..SearchQuery::default()
    };
    let results = text_results(&mut service, &root_str, &plain);
    assert!(
        results.iter().all(|hit| hit.file.ends_with("a.txt")),
        "only a.txt carries hello: {results:?}"
    );
    let mut lines: Vec<usize> = results.iter().map(|hit| hit.line).collect();
    lines.sort_unstable();
    assert_eq!(lines, vec![1, 3], "Hello + hello both match");

    // Case sensitivity splits them.
    let sensitive = SearchQuery {
        query: "Hello".into(),
        case_sensitive: true,
        ..SearchQuery::default()
    };
    assert_eq!(text_results(&mut service, &root_str, &sensitive).len(), 1);

    // Whole-word keeps `foo` off `barfoo`.
    let word = SearchQuery {
        query: "foo".into(),
        whole_word: true,
        ..SearchQuery::default()
    };
    let word_hits = text_results(&mut service, &root_str, &word);
    assert!(
        !word_hits.iter().any(|hit| hit.content.contains("barfoo")),
        "barfoo must not match whole-word foo: {word_hits:?}"
    );
    assert_eq!(word_hits.len(), 2, "a.txt foo + b.rs foo() only: {word_hits:?}");

    // Regex mode.
    let regex = SearchQuery {
        query: "f.o BAR".into(),
        use_regex: true,
        ..SearchQuery::default()
    };
    assert_eq!(text_results(&mut service, &root_str, &regex).len(), 1);

    // Include globs filter the walk.
    let scoped = SearchQuery {
        query: "hello".into(),
        include_globs: vec!["*.txt".into()],
        ..SearchQuery::default()
    };
    assert_eq!(text_results(&mut service, &root_str, &scoped).len(), 2);

    // Filename search.
    service.filename_search(&root_str, "c.txt");
    let filenames = match wait_outcome(&mut service) {
        SearchOutcome::Filenames(filenames) => filenames,
        other => panic!("expected filenames, got {other:?}"),
    };
    assert!(
        filenames.iter().any(|file| file.ends_with("c.txt")),
        "c.txt must be found by name: {filenames:?}"
    );

    // Invalid include glob comes back decorated, not silently dropped.
    service.text_search(
        &root_str,
        &SearchQuery {
            query: "hello".into(),
            include_globs: vec!["[unclosed".into()],
            ..SearchQuery::default()
        },
    );
    let (results, bad) = match wait_outcome(&mut service) {
        SearchOutcome::Text { results, bad_globs } => (results, bad_globs),
        other => panic!("expected text results, got {other:?}"),
    };
    assert!(
        bad.iter().any(|glob| glob.field == "include" && glob.pattern == "[unclosed"),
        "bad glob must be reported: {bad:?}"
    );
    assert_eq!(
        results.len(),
        2,
        "a bad glob is reported alongside results, never a silent empty"
    );

    // Real replace over the checked file, verified by re-search.
    let mut state = SearchViewState::default();
    state.query = "hello".into();
    state.replace = "howdy".into();
    service.replace(
        &root_str,
        &state.query,
        &state.replace,
        &[root.join("a.txt").display().to_string()],
        false,
        false,
    );
    let stats = match wait_outcome(&mut service) {
        SearchOutcome::Replaced(stats) => stats,
        other => panic!("expected replace stats, got {other:?}"),
    };
    assert_eq!(stats.files_modified, 1, "exactly one checked file rewritten");
    assert_eq!(
        stats.replacements, 1,
        "the engine counts replacements per file: {stats:?}"
    );
    assert!(stats.errors.is_empty(), "replace errors: {stats:?}");
    let rewritten = std::fs::read_to_string(root.join("a.txt")).expect("read back");
    assert!(
        rewritten.contains("howdy world") && rewritten.contains("howdy again"),
        "both occurrences landed on disk: {rewritten}"
    );
    assert!(
        !rewritten.to_lowercase().contains("hello"),
        "old text gone: {rewritten}"
    );
    let after = SearchQuery {
        query: "howdy".into(),
        ..SearchQuery::default()
    };
    assert_eq!(text_results(&mut service, &root_str, &after).len(), 2);

    // The view model folds outcomes into a status line (locale-pinned).
    ridge_gui::i18n::set_locale(ridge_gui::i18n::Locale::En);
    let mut view = SearchViewState::default();
    view.ingest(SearchOutcome::Text {
        results: vec![hit("a.txt", 1)],
        bad_globs: Vec::new(),
    });
    assert_eq!(view.status.as_deref(), Some("1 matches"));
}
