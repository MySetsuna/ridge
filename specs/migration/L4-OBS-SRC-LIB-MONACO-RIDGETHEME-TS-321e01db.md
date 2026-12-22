---
id: L4-OBS-SRC-LIB-MONACO-RIDGETHEME-TS-321e01db
level: L4
parent: L3-OBS-SRC-LIB-MONACO-c2b128b2
title: ridgeTheme.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/monaco/ridgeTheme.ts
test_targets:
  - archive/spa/src/lib/monaco/ridgeTheme.test.ts
public_interface:
  - "export function applyRidgeMonacoTheme(themeId: string, themeType?: 'dark' |
    'light'): void"
  - "export function ridgeMonacoThemeId(themeId: string): string"
verified_by:
  - TEST-OBS-SRC-LIB-MONACO-RIDGETHEME-TEST-TS-3b597c0b
---

# ridgeTheme.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
