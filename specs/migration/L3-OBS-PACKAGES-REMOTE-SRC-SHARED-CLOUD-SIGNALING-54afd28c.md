---
id: L3-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-SIGNALING-54afd28c
level: L3
parent: L2-OBS-PACKAGES-b28b1ed9
title: packages/remote/src/shared/cloud/signaling module
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/remote-shared/src/shared/cloud/signaling/index.ts
public_interface:
  - "export function isInboundSignal(msg: SignalMsg | { t: string }): msg is
    SignalIn"
  - "export function parseSignal(text: string): SignalMsg |"
  - export type SignalIn
test_targets: []
---

# packages/remote/src/shared/cloud/signaling module

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
