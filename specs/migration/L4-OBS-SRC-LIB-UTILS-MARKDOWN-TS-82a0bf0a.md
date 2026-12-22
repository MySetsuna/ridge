---
id: L4-OBS-SRC-LIB-UTILS-MARKDOWN-TS-82a0bf0a
level: L4
parent: L3-OBS-SRC-LIB-UTILS-2c402078
title: markdown.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/utils/markdown.ts
test_targets:
  - archive/spa/src/lib/utils/anchorRect.test.ts
  - archive/spa/src/lib/utils/ansi.test.ts
  - archive/spa/src/lib/utils/linkResolver.test.ts
  - archive/spa/src/lib/utils/linkTrust.test.ts
  - archive/spa/src/lib/utils/markdown.test.ts
  - archive/spa/src/lib/utils/path.test.ts
  - archive/spa/src/lib/utils/pathToken.test.ts
  - archive/spa/src/lib/utils/pLimit.test.ts
  - archive/spa/src/lib/utils/repeatedError.test.ts
  - archive/spa/src/lib/utils/resizeThrottle.test.ts
  - archive/spa/src/lib/utils/withTimeout.test.ts
public_interface:
  - "export async function highlightCodeBlocks(container: HTMLElement):
    Promise<void>"
  - "export async function renderMermaidBlocks(container: HTMLElement):
    Promise<void>"
  - "export function isMarkdownPath(path: string): boolean"
  - "export function renderMarkdown(source: string): string"
  - "export function stripFrontMatter(source: string): string"
  - "export function toggleTaskAtLine(source: string, lineIndex: number): string"
verified_by:
  - TEST-OBS-SRC-LIB-UTILS-ANCHORRECT-TEST-TS-105aff0a
  - TEST-OBS-SRC-LIB-UTILS-ANSI-TEST-TS-a521e4e0
  - TEST-OBS-SRC-LIB-UTILS-LINKRESOLVER-TEST-TS-a1aef792
  - TEST-OBS-SRC-LIB-UTILS-LINKTRUST-TEST-TS-a7833726
  - TEST-OBS-SRC-LIB-UTILS-MARKDOWN-TEST-TS-a9cb2814
  - TEST-OBS-SRC-LIB-UTILS-PATH-TEST-TS-82e03b6a
  - TEST-OBS-SRC-LIB-UTILS-PATHTOKEN-TEST-TS-b83f28c9
  - TEST-OBS-SRC-LIB-UTILS-PLIMIT-TEST-TS-47b9ca9a
  - TEST-OBS-SRC-LIB-UTILS-REPEATEDERROR-TEST-TS-16483412
  - TEST-OBS-SRC-LIB-UTILS-RESIZETHROTTLE-TEST-TS-34afb027
  - TEST-OBS-SRC-LIB-UTILS-WITHTIMEOUT-TEST-TS-02d14903
---

# markdown.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
