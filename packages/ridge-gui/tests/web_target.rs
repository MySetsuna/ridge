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
    let version = std::fs::read_to_string(web_dir().join("version.js")).expect("version.js");

    // index.html binds the manifest and the canvas the wasm entry draws into.
    assert!(index.contains(r#"href="manifest.webmanifest""#), "manifest link");
    assert!(index.contains(r#"id="ridge-canvas""#), "canvas mount");
    assert!(index.contains(r#"register("sw.js")"#), "sw registration");

    // One app identity across manifest + sw cache name + page title.
    let manifest: serde_json::Value =
        serde_json::from_str(&manifest_raw).expect("manifest parses");
    assert_eq!(manifest["name"], "Ridge");
    assert_eq!(manifest["short_name"], "Ridge");
    assert_eq!(manifest["display"], "standalone");
    assert!(index.contains("<title>Ridge</title>"), "title binds identity");

    // Version binding (CHG-166): one source, no hardcoded cache identity.
    assert!(
        version.contains("RIDGE_SHELL_VERSION"),
        "version source defines the identity"
    );
    assert!(sw.contains(r#"importScripts("./version.js")"#), "sw binds the version source");
    assert!(sw.contains("RIDGE_SHELL_VERSION"), "cache name derives from the version");
    assert!(sw.contains("ridge-shell-"), "cache identity keeps the shell prefix");
    assert!(!sw.contains("ridge-shell-v1"), "no stale hardcoded cache name");
    assert!(index.contains("version.js"), "page loads the same version source");
    assert!(sw.contains("manifest.webmanifest"), "sw caches the manifest");
}

#[test]
fn offline_shell_falls_back_and_fails_explicitly() {
    let sw = std::fs::read_to_string(web_dir().join("sw.js")).expect("sw.js");
    // Navigations fall back to the cached application shell; uncached
    // requests fail with an explicit 503 instead of an empty response;
    // kernel/session data is never cached.
    assert!(sw.contains(r#"request.mode === "navigate""#), "navigation shell fallback");
    assert!(sw.contains("caches.match(\"./index.html\")"), "shell is the fallback");
    assert!(sw.contains("status: 503"), "explicit offline failure");
    assert!(sw.contains(r#"/v1/"#), "live kernel data stays out of the cache");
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

    // The wasm entry is the shared shell with an honest disconnected link,
    // and the native probe never enters the wasm build.
    assert!(main_rs.contains("#[cfg(target_arch = \"wasm32\")]"), "wasm branch exists");
    assert!(web_rs.contains("DisconnectedLink"), "honest disconnected start");
    // CHG-198: the wasm HostLink slice wires the real fetch transport
    // when a kernel URL is present, and keeps the disconnected fallback.
    assert!(web_rs.contains("FetchKernelTransport"), "fetch transport wired");
    assert!(web_rs.contains("CoopLink"), "recovery link wrapper wired");
    assert!(web_rs.contains("link_params_from"), "query parsing present");
    assert!(web_rs.contains("?kernel="), "documented query contract");
    assert!(
        client_lib.contains("#[cfg(not(target_arch = \"wasm32\"))]\npub mod probe;"),
        "probe stays native-only"
    );
}
