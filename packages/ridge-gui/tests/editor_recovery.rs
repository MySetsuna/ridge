//! Editor crash-recovery evidence (CHG-168, acceptance `editor-recovery`):
//! the recovery store round-trips open tabs verbatim (including unsaved
//! content), preserves corrupt originals as `.corrupt-<ts>` instead of
//! destroying them, clears only on clean exit, and leaves no temp litter.
//! Deterministic: `-- --test-threads=1`.

use ridge_gui::editor_recovery::{RecoveredTab, RecoveryStore};

fn tab(path: &str, content: &str, dirty: bool) -> RecoveredTab {
    RecoveredTab {
        path: path.into(),
        content: content.into(),
        base_content: format!("{content}-as-read"),
        base_sha: format!("sha-{path}"),
        dirty,
    }
}

fn temp_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ridge-recovery-{name}-{}.json",
        uuid::Uuid::new_v4()
    ))
}

#[test]
fn recovery_round_trips_tabs_verbatim() {
    let path = temp_path("roundtrip");
    let store = RecoveryStore::new(path.clone());
    let tabs = vec![
        tab("a.rs", "fn main() {}\n", false),
        tab("b.md", "# draft\nunsaved\n", true),
    ];
    store.save(&tabs).expect("save");
    let restored = store.load().expect("load");
    assert_eq!(restored, tabs, "every tab survives verbatim");
    assert!(!path.with_extension("json.tmp").exists(), "no temp litter");
    // A second save backs the previous snapshot up.
    store.save(&tabs).expect("re-save");
    let mut backup = path.clone().into_os_string();
    backup.push(".bak");
    assert!(std::path::PathBuf::from(backup).exists(), ".bak written");
    store.clear().expect("clear");
}

#[test]
fn corrupt_recovery_is_preserved_and_starts_clean() {
    let path = temp_path("corrupt");
    std::fs::write(&path, b"{ this is not json").expect("plant corrupt file");
    let store = RecoveryStore::new(path.clone());
    let restored = store.load().expect("load resolves, never destroys");
    assert!(restored.is_empty(), "corrupt input starts clean");
    let parent = path.parent().expect("parent");
    let preserved = std::fs::read_dir(parent)
        .expect("dir")
        .filter_map(|entry| entry.ok())
        .any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("ridge-recovery-corrupt-")
                && entry
                    .file_name()
                    .to_string_lossy()
                    .contains(".corrupt-")
        });
    assert!(preserved, "the corrupt original is preserved");
}

#[test]
fn clean_exit_clears_and_crash_keeps_the_snapshot() {
    let path = temp_path("clear");
    let store = RecoveryStore::new(path.clone());
    store.save(&[tab("keep.rs", "content", true)]).expect("save");
    // "Crash": nothing clears the file.
    assert!(path.exists(), "snapshot survives a crash");
    store.clear().expect("clean exit clear");
    assert!(!path.exists(), "clean exit removes the snapshot");
    // Clear on an already-clean state is idempotent.
    store.clear().expect("idempotent clear");
    assert!(store.load().expect("load").is_empty());
}
