---
id: L4-OBS-SRC-LIB-ACTIONS-OVERLAYSCROLL-TS-a8048386
level: L4
parent: L3-OBS-SRC-LIB-ACTIONS-531bf1fb
title: overlayScroll.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/actions/overlayScroll.ts
test_targets:
  - archive/spa/src/lib/actions/hostSessionDrag.test.ts
  - archive/spa/src/lib/actions/overlayScroll.test.ts
  - archive/spa/src/lib/actions/paneDockDrag.test.ts
public_interface:
  - "export function overlayScroll( node: HTMLElement, params:
    OverlayScrollOptions | undefined = undefined )"
  - export interface OverlayScrollLayout
  - export interface OverlayScrollOptions
  - export type OverlayScrollPreset
verified_by:
  - TEST-OBS-SRC-LIB-ACTIONS-HOSTSESSIONDRAG-TEST-TS-fe959003
  - TEST-OBS-SRC-LIB-ACTIONS-OVERLAYSCROLL-TEST-TS-9878339d
  - TEST-OBS-SRC-LIB-ACTIONS-PANEDOCKDRAG-TEST-TS-3c0ebf73
---

# overlayScroll.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
