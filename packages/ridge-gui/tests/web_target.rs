//! Web target evidence (CHG-157, acceptance `web-target`).
//!
//! The PWA shell binds one identity across index.html, manifest and the
//! service worker; the entry gating structure is asserted (native probe and
//! kernel services never enter the wasm build). File-level checks — the wasm
//! compile itself is the `web-target-build` acceptance command.
//! Deterministic: `-- --test-threads=1`.

use std::path::PathBuf;

fn web_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web")
}

#[test]
fn pwa_shell_binds_one_identity() {
    let index = std::fs::read_to_string(web_dir().join("index.html")).expect("index.html");
    let manifest_raw =
        std::fs::read_to_string(web_dir().join("manifest.webmanifest")).expect("manifest");
    let sw = std::fs::read_to_string(web_dir().join("sw.js")).expect("sw.js");

    // index.html binds the manifest and the canvas the wasm entry draws into.
    assert!(index.contains(r#"href="manifest.webmanifest""#), "manifest link");
    assert!(index.contains(r#"id="ridge-canvas""#), "canvas mount");
    assert!(index.contains(r#"serviceWorker.register("sw.js")"#), "sw registration");

    // One app identity across manifest + sw cache name + page title.
    let manifest: serde_json::Value =
        serde_json::from_str(&manifest_raw).expect("manifest parses");
    assert_eq!(manifest["name"], "Ridge");
    assert_eq!(manifest["short_name"], "Ridge");
    assert_eq!(manifest["display"], "standalone");
    assert!(index.contains("<title>Ridge</title>"), "title binds identity");
    assert!(sw.contains("ridge-shell-v1"), "cache identity matches the shell");
    assert!(sw.contains("manifest.webmanifest"), "sw caches the manifest");
}

#[test]
fn entry_gating_keeps_native_paths_out_of_wasm() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let main_rs =
        std::fs::read_to_string(manifest_dir.join("src/main.rs")).expect("main.rs");
    let web_rs = std::fs::read_to_string(manifest_dir.join("src/web.rs")).expect("web.rs");
    let client_lib = std::fs::read_to_string(
        manifest_dir.join("../ridge-client/src/lib.rs"),
    )
    .expect("ridge-client lib.rs");

    // The wasm entry is the shared shell with a disconnected link, and the
    // native probe never enters the wasm build.
    assert!(main_rs.contains("#[cfg(target_arch = \"wasm32\")]"), "wasm branch exists");
    assert!(web_rs.contains("HostLink::disconnected()"), "honest disconnected start");
    assert!(
        client_lib.contains("#[cfg(not(target_arch = \"wasm32\"))]\npub mod probe;"),
        "probe stays native-only"
    );
}
