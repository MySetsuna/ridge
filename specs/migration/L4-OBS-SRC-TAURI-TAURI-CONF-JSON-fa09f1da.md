---
id: L4-OBS-SRC-TAURI-TAURI-CONF-JSON-fa09f1da
level: L4
parent: L3-OBS-SRC-TAURI-6056d0ef
title: tauri.conf.json
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/src-tauri/tauri.conf.json
test_targets:
  - archive/src-tauri/tests/win_manifest_boot.rs
verified_by:
  - TEST-OBS-SRC-TAURI-TESTS-WIN-MANIFEST-BOOT-RS-681c2eff
---

# Bundle version

Tauri bundle metadata must equal the root product version, desktop crate, Cargo.lock Ridge entry and release tag. Bundle version checks must pass before creating installers; preserve the existing Windows manifest boot contract.
