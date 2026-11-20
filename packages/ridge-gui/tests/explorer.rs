//! Explorer evidence (CHG-170, acceptance `explorer`): the tree model
//! pages real kernel `fs.list` output exactly (dirs first, lazy expand,
//! "load more" accumulation) and flattens depth-first over expanded
//! directories. Deterministic: `-- --test-threads=1`.

use ridge_client::probe::boot_inprocess_roots;
use ridge_gui::explorer::{fetch_page, DirPage, ExplorerState, FileRow};

fn row(name: &str, path: &str, is_dir: bool) -> FileRow {
    FileRow {
        name: name.into(),
        path: path.into(),
        is_dir,
        ignored: false,
    }
}

#[test]
fn tree_flattens_depth_first_over_expanded_directories() {
    let mut state = ExplorerState::default();
    state.ingest(
        "/root",
        DirPage {
            entries: vec![row("a-dir", "/root/a-dir", true), row("z.txt", "/root/z.txt", false)],
            has_more: false,
            total: 2,
        },
        false,
    );
    state.ingest(
        "/root/a-dir",
        DirPage {
            entries: vec![row("inner.md", "/root/a-dir/inner.md", false)],
            has_more: true,
            total: 5,
        },
        false,
    );
    // Collapsed: only the root level shows.
    let rows = state.rows("/root");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].row.name, "a-dir", "directories sort first");
    // Expanding shows the child at depth 1.
    state.expanded.insert("/root/a-dir".into());
    let rows = state.rows("/root");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].depth, 1);
    assert_eq!(rows[1].row.name, "inner.md");
    // Load more appends and keeps the flag.
    assert!(state.more("/root/a-dir").is_some());
    state.ingest(
        "/root/a-dir",
        DirPage {
            entries: vec![row("more.txt", "/root/a-dir/more.txt", false)],
            has_more: false,
            total: 5,
        },
        true,
    );
    assert_eq!(state.pages["/root/a-dir"].len(), 2, "append kept both pages");
    assert!(state.more("/root/a-dir").is_none(), "exhausted");
}

#[test]
fn toggle_only_fetches_on_the_cold_expand() {
    let mut state = ExplorerState::default();
    let request = state.toggle("/root").expect("first expand fetches");
    assert_eq!(request.offset, 0);
    // Warm: collapsing and re-expanding keeps the loaded pages.
    state.ingest("/root", DirPage::default(), false);
    assert!(state.toggle("/root").is_none(), "collapse");
    assert!(state.toggle("/root").is_none(), "warm expand needs no fetch");
}

#[test]
fn kernel_fs_list_pages_real_files() {
    let root = std::env::temp_dir().join(format!("ridge-explorer-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(root.join("sub")).expect("mkdir sub");
    for index in 0..5 {
        std::fs::write(root.join(format!("file-{index}.txt")), "x").expect("plant");
    }
    let kernel = boot_inprocess_roots(
        std::env::temp_dir().join(format!("ridge-explorer-data-{}", uuid::Uuid::new_v4())),
        root.clone(),
    )
    .expect("kernel boot");
    let endpoint = kernel.endpoint.clone();

    // Page 1: limit 3 — the kernel answers with has_more.
    let page = fetch_page(&endpoint, &root.display().to_string(), 0, 3).expect("page 1");
    assert_eq!(page.entries.len(), 3, "{page:?}");
    assert!(page.has_more, "more pages remain");
    assert_eq!(page.total, 6, "five files + one directory");

    // Page 2: the rest.
    let more = fetch_page(&endpoint, &root.display().to_string(), 3, 3).expect("page 2");
    assert_eq!(more.entries.len(), 3, "{more:?}");
    assert!(!more.has_more, "exhausted");
    let mut names: Vec<&str> = page
        .entries
        .iter()
        .chain(more.entries.iter())
        .map(|row| row.name.as_str())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "file-0.txt",
            "file-1.txt",
            "file-2.txt",
            "file-3.txt",
            "file-4.txt",
            "sub"
        ],
        "every planted entry listed exactly once"
    );
}
