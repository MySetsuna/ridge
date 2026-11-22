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

// ── File operations (CHG-188) ─────────────────────────────────────────

use ridge_gui::explorer::{
    fs_request, join_child, ExplorerAction, FsAction, InlineEdit,
};

#[test]
fn fs_requests_match_the_dispatch_contract() {
    let (method, args) = fs_request(&FsAction::CreateFile {
        parent: r"C:\repo".into(),
        name: "新.txt".into(),
    });
    assert_eq!(method, "create_file");
    assert_eq!(args["path"], r"C:\repo\新.txt", "separator follows the parent");

    let (method, args) = fs_request(&FsAction::CreateDir {
        parent: "/home/用户".into(),
        name: "目录".into(),
    });
    assert_eq!(method, "create_directory");
    assert_eq!(args["path"], "/home/用户/目录");

    let (method, args) = fs_request(&FsAction::Rename {
        from: "/a/x".into(),
        to: "/a/y".into(),
    });
    assert_eq!(method, "rename_path");
    assert_eq!(args["from"], "/a/x");
    assert_eq!(args["to"], "/a/y");

    let (method, args) = fs_request(&FsAction::Delete { path: "/a/x".into() });
    assert_eq!(method, "delete_path");
    assert_eq!(args["path"], "/a/x");

    let (method, args) = fs_request(&FsAction::Copy {
        from: "/a/x".into(),
        to: "/a/y".into(),
    });
    assert_eq!(method, "copy_path");
    assert_eq!(args["overwrite"], false);

    let (method, _) = fs_request(&FsAction::Move {
        from: "/a/x".into(),
        to: "/b/x".into(),
    });
    assert_eq!(method, "move_path");
    assert_eq!(join_child("/a", "b"), "/a/b");
    assert_eq!(join_child(r"C:\a", "b"), r"C:\a\b");
}

#[test]
fn inline_edit_commits_valid_names_only() {
    let edit = InlineEdit {
        anchor: "/a".into(),
        rename_from: None,
        is_dir: true,
        draft: "新目录".into(),
    };
    assert!(edit.committable());
    assert_eq!(
        edit.action(),
        Some(FsAction::CreateDir {
            parent: "/a".into(),
            name: "新目录".into(),
        })
    );
    let rename = InlineEdit {
        anchor: "/a/x".into(),
        rename_from: Some("/a/x".into()),
        is_dir: false,
        draft: "y.txt".into(),
    };
    assert_eq!(
        rename.action(),
        Some(FsAction::Rename {
            from: "/a/x".into(),
            to: "/a/y.txt".into(),
        })
    );
    // Empty and separator-bearing drafts never commit.
    let empty = InlineEdit {
        draft: "   ".into(),
        ..edit.clone()
    };
    assert!(!empty.committable());
    assert_eq!(empty.action(), None);
    let bad = InlineEdit {
        draft: "a/b".into(),
        ..edit
    };
    assert!(!bad.committable());
    assert_eq!(bad.action(), None);
}

#[test]
fn explorer_file_ops_round_trip_through_the_kernel() {
    let root = std::env::temp_dir().join(format!("ridge-fs-ops-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("fixture dir");
    let root_str = root.display().to_string();
    let kernel = boot_inprocess_roots(root.clone(), root.clone()).expect("kernel boot");
    let mut service = ridge_gui::explorer::ExplorerService::new(kernel.endpoint.clone());

    // Create a file and a directory through the typed command surface.
    service.act(&FsAction::CreateFile {
        parent: root_str.clone(),
        name: "新.txt".into(),
    });
    wait_fs(&mut service).expect("create_file");
    service.act(&FsAction::CreateDir {
        parent: root_str.clone(),
        name: "目录".into(),
    });
    wait_fs(&mut service).expect("create_directory");

    // The tree sees both.
    let page = fetch_page(&kernel.endpoint, &root_str, 0, 50).expect("page");
    let names: Vec<&str> = page.entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"新.txt"), "created file listed: {names:?}");
    assert!(names.contains(&"目录"), "created dir listed: {names:?}");

    // Rename → old gone, new present.
    service.act(&FsAction::Rename {
        from: ridge_gui::explorer::join_child(&root_str, "新.txt"),
        to: ridge_gui::explorer::join_child(&root_str, "改.txt"),
    });
    wait_fs(&mut service).expect("rename");
    let page = fetch_page(&kernel.endpoint, &root_str, 0, 50).expect("page");
    let names: Vec<&str> = page.entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"改.txt") && !names.contains(&"新.txt"), "{names:?}");

    // Cut/paste = move into the directory.
    service.act(&FsAction::Move {
        from: ridge_gui::explorer::join_child(&root_str, "改.txt"),
        to: ridge_gui::explorer::join_child(
            &ridge_gui::explorer::join_child(&root_str, "目录"),
            "改.txt",
        ),
    });
    wait_fs(&mut service).expect("move");
    let sub = ridge_gui::explorer::join_child(&root_str, "目录");
    let page = fetch_page(&kernel.endpoint, &sub, 0, 50).expect("sub page");
    assert_eq!(page.entries.len(), 1, "moved into the dir");

    // Delete both; none of our entries remain (the kernel boot keeps its
    // own state files in the root — those are not our subject).
    service.act(&FsAction::Delete {
        path: ridge_gui::explorer::join_child(&sub, "改.txt"),
    });
    wait_fs(&mut service).expect("delete file");
    service.act(&FsAction::Delete { path: sub.clone() });
    wait_fs(&mut service).expect("delete dir");
    let page = fetch_page(&kernel.endpoint, &root_str, 0, 200).expect("page");
    let ours: Vec<&str> = page
        .entries
        .iter()
        .map(|e| e.name.as_str())
        .filter(|name| matches!(*name, "新.txt" | "改.txt" | "目录"))
        .collect();
    assert!(ours.is_empty(), "our entries all deleted: {ours:?}");
}

fn wait_fs(service: &mut ridge_gui::explorer::ExplorerService) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll_fs() {
            return result;
        }
        assert!(std::time::Instant::now() < deadline, "fs op deadline");
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

// ── Keyboard / multi-select / drag-drop (CHG-195) ─────────────────────

use ridge_gui::explorer_ops::{drop_action, paste_bytes, DragPayload, DropAction, SelectState};

#[test]
fn select_state_handles_modifiers_and_keyboard() {
    let rows = vec!["a".to_string(), "b".to_string(), "c".to_string(), "d".to_string()];
    let mut select = SelectState::default();
    // Plain click: exclusive selection + cursor.
    select.click(1, "b", false, false, &rows);
    assert_eq!(select.selected.len(), 1);
    assert!(select.selected.contains("b"));
    assert_eq!(select.cursor, Some(1));
    // Ctrl click toggles.
    select.click(2, "c", true, false, &rows);
    assert_eq!(select.selected.len(), 2);
    select.click(2, "c", true, false, &rows);
    assert_eq!(select.selected.len(), 1);
    // Shift click ranges from the anchor.
    select.click(3, "d", false, true, &rows);
    assert!(select.selected.contains("c") && select.selected.contains("d"), "range from anchor 2");
    // Keyboard walk + edges.
    select.move_by(4, true);
    assert_eq!(select.cursor, Some(3), "clamped at the end");
    select.move_by(4, false);
    assert_eq!(select.cursor, Some(2));
    select.move_edge(4, true);
    assert_eq!(select.cursor, Some(3));
    select.move_edge(4, false);
    assert_eq!(select.cursor, Some(0));
}

#[test]
fn drop_actions_resolve_folder_move_and_pane_paste() {
    let payload = DragPayload {
        paths: vec!["/a/x.txt".into(), "/a/y.txt".into()],
    };
    // Drop on a folder moves each dragged path into it.
    match drop_action(&payload, Some("/a/dir")) {
        Some(DropAction::Move { from, to_dir }) => {
            assert_eq!(from.len(), 2);
            assert_eq!(to_dir, "/a/dir");
        }
        other => panic!("expected move, got {other:?}"),
    }
    // Drop on a pane pastes the absolute paths (space-joined, bracketed).
    match drop_action(&payload, None) {
        Some(DropAction::Paste(paths)) => assert_eq!(paths.len(), 2),
        other => panic!("expected paste, got {other:?}"),
    }
    let bytes = paste_bytes(&payload, true);
    assert_eq!(bytes, "\x1b[200~/a/x.txt /a/y.txt\x1b[201~".as_bytes());
    // Empty payloads drop nothing.
    let empty = DragPayload { paths: Vec::new() };
    assert_eq!(drop_action(&empty, Some("/a")), None);
}
