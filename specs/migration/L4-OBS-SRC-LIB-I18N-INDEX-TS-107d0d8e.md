---
id: L4-OBS-SRC-LIB-I18N-INDEX-TS-107d0d8e
level: L4
parent: L3-OBS-SRC-LIB-I18N-68a74cf3
title: index.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/i18n/index.ts
public_interface:
  - "export function tr(key: string, vars?: TranslateVars): string"
  - "export function translate(loc: Locale, key: string, vars?: TranslateVars):
    string"
  - export type TranslateVars
test_targets: []
---

# index.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
