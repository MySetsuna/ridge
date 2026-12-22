---
id: L4-OBS-SRC-TAURI-CARGO-TOML-fe4c6a80
level: L4
parent: L3-OBS-SRC-TAURI-6056d0ef
title: Cargo.toml
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/src-tauri/Cargo.toml
test_targets:
  - archive/src-tauri/tests/win_manifest_boot.rs
verified_by:
  - TEST-OBS-SRC-TAURI-TESTS-WIN-MANIFEST-BOOT-RS-681c2eff
---

# Desktop crate version

The desktop Ridge crate version must equal the root product version and Tauri bundle version before tagging. Cargo.lock must reflect that exact version. Preserve dependency and platform boot behavior; independent package versions do not change implicitly.
