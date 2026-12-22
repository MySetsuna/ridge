---
id: L4-OBS-SRC-LIB-COMPONENTS-RIDGEDIALOG-SVELTE-0b1fc5d1
level: L4
parent: L3-OBS-SRC-LIB-COMPONENTS-28f39e09
title: RidgeDialog.svelte
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/components/RidgeDialog.svelte
test_targets:
  - archive/spa/src/lib/components/customTheme.test.ts
  - archive/spa/src/lib/components/explorerPaste.test.ts
  - archive/spa/src/lib/components/GitGraph.test.ts
  - archive/spa/src/lib/components/inputBufferTracker.test.ts
  - archive/spa/src/lib/components/interactionContracts.test.ts
  - archive/spa/src/lib/components/SettingsPanel.test.ts
  - archive/spa/src/lib/components/SidebarLazyMount.test.ts
  - archive/spa/src/lib/components/SplitContainer.test.ts
public_interface:
  - "export function alertDialog(opts: DialogOptions): Promise<void>"
  - "export function choiceDialog(opts: DialogOptions & { secondaryLabel: string
    }): Promise<ChoiceResult>"
  - "export function confirmDialog(opts: DialogOptions): Promise<boolean>"
  - "export function promptDialog(opts: DialogOptions): Promise<string | null>"
  - export interface DialogOptions
  - export type ChoiceResult
verified_by:
  - TEST-OBS-SRC-LIB-COMPONENTS-CUSTOMTHEME-TEST-TS-0b73284d
  - TEST-OBS-SRC-LIB-COMPONENTS-EXPLORERPASTE-TEST-TS-e29ef2f9
  - TEST-OBS-SRC-LIB-COMPONENTS-GITGRAPH-TEST-TS-69aabbd2
  - TEST-OBS-SRC-LIB-COMPONENTS-INPUTBUFFERTRACKER-TEST-TS-a37220a2
  - TEST-OBS-SRC-LIB-COMPONENTS-INTERACTIONCONTRACTS-TEST-TS-6ff9d90a
  - TEST-OBS-SRC-LIB-COMPONENTS-SETTINGSPANEL-TEST-TS-a77c4772
  - TEST-OBS-SRC-LIB-COMPONENTS-SIDEBARLAZYMOUNT-TEST-TS-a0bebf5d
  - TEST-OBS-SRC-LIB-COMPONENTS-SPLITCONTAINER-TEST-TS-1932765d
---

# RidgeDialog.svelte

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
