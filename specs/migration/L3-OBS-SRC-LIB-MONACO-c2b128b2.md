---
id: L3-OBS-SRC-LIB-MONACO-c2b128b2
level: L3
parent: L2-OBS-SRC-25a66342
title: src/lib/monaco module
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/monaco/ridgeTheme.ts
  - archive/spa/src/lib/monaco/workers.ts
public_interface:
  - "export function ridgeMonacoThemeId(themeId: string): string"
  - "export function applyRidgeMonacoTheme(themeId: string, themeType?: 'dark' |
    'light'): void"
  - "export function setupMonacoWorkers(): void"
test_targets: []
---

# src/lib/monaco module

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
