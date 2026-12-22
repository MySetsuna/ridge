---
id: L4-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-LINKAFFORDANCE-TS-6447eb98
level: L4
parent: L3-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-b1abe747
title: linkAffordance.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/remote-shared/src/shared/terminal/linkAffordance.ts
test_targets:
  - archive/remote-shared/src/shared/terminal/clipboardImage.test.ts
  - archive/remote-shared/src/shared/terminal/dropPaste.test.ts
  - archive/remote-shared/src/shared/terminal/fontDataService.test.ts
  - archive/remote-shared/src/shared/terminal/fontStack.test.ts
  - archive/remote-shared/src/shared/terminal/hostRemountPolicy.test.ts
  - archive/remote-shared/src/shared/terminal/imeAnchor.test.ts
  - archive/remote-shared/src/shared/terminal/imeDelta.test.ts
  - archive/remote-shared/src/shared/terminal/initialPaneFit.test.ts
  - archive/remote-shared/src/shared/terminal/linkAffordance.test.ts
  - archive/remote-shared/src/shared/terminal/linkOpenHost.test.ts
  - archive/remote-shared/src/shared/terminal/linkSpans.test.ts
  - archive/remote-shared/src/shared/terminal/manager.attach.test.ts
  - archive/remote-shared/src/shared/terminal/manager.test.ts
  - archive/remote-shared/src/shared/terminal/mobileCopy.test.ts
  - archive/remote-shared/src/shared/terminal/mobileTouchScroll.test.ts
  - archive/remote-shared/src/shared/terminal/mouseForwardPolicy.test.ts
  - archive/remote-shared/src/shared/terminal/paneDockResolve.test.ts
  - archive/remote-shared/src/shared/terminal/paneGeometry.test.ts
  - archive/remote-shared/src/shared/terminal/paneInputGate.test.ts
  - archive/remote-shared/src/shared/terminal/paneOrigin.test.ts
  - archive/remote-shared/src/shared/terminal/paneShell.test.ts
  - archive/remote-shared/src/shared/terminal/ptyBridge.test.ts
  - archive/remote-shared/src/shared/terminal/sentenceBuffer.test.ts
  - archive/remote-shared/src/shared/terminal/shellInputSnapshot.test.ts
  - archive/remote-shared/src/shared/terminal/terminalFeedPolicy.test.ts
  - archive/remote-shared/src/shared/terminal/terminalFocus.test.ts
  - archive/remote-shared/src/shared/terminal/terminalMemoryPolicy.test.ts
  - archive/remote-shared/src/shared/terminal/themeBridge.test.ts
  - archive/remote-shared/src/shared/terminal/tuiGate.test.ts
public_interface:
  - "export function decideHoverUnderline(opts: { hasLinkHit: boolean;
    modifierHeld: boolean; isMac?: boolean; spanText?: string | null; }):
    HoverUnderlineDecision"
  - "export function decideLinkClick(opts: { mouseReportingOn: boolean;
    modifierHeld: boolean; hasLinkHit: boolean; primaryButton: boolean; }):
    LinkClickDecision"
  - "export function osc8UnderlineRegions( grid: Osc8LinkGrid, row: number, col:
    number, uri: string | null, ):"
  - "export function parsePathWithLocation(text: string):"
  - "export function resolveOpenTarget( text: string, kind: LinkSpanKind |
    'osc8', ): LinkOpenTarget"
  - "export function resolvePathAgainstCwd( path: string, paneCwd: string | null
    | undefined, workspaceRoot: string | null | undefined, ): string"
  - "export function underlineRegionsFromSpan(span: Pick<LinkSpan, 'row' | 'c0'
    | 'c1'>):"
  - export interface HoverUnderlineDecision
  - export interface LinkClickDecision
  - export interface Osc8LinkGrid
  - export type LinkOpenTarget
verified_by:
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-CLIPBOARDIMAGE-TEST-TS-53411e31
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-DROPPASTE-TEST-TS-510e73ab
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-FONTDATASERVICE-TEST-TS-a11e69bb
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-FONTSTACK-TEST-TS-65f97da6
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-HOSTREMOUNTPOLICY-TEST-TS-117c2a90
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-IMEANCHOR-TEST-TS-105d9abf
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-IMEDELTA-TEST-TS-67f86c2c
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-INITIALPANEFIT-TEST-TS-fe5c49cf
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-LINKAFFORDANCE-TEST-TS-d1be43bc
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-LINKOPENHOST-TEST-TS-19b69752
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-LINKSPANS-TEST-TS-8d7f240f
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-MANAGER-ATTACH-TEST-TS-35aae100
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-MANAGER-TEST-TS-290fe11f
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-MOBILECOPY-TEST-TS-4906f450
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-MOBILETOUCHSCROLL-TEST-TS-ddb6edb0
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-MOUSEFORWARDPOLICY-TEST-TS-ddc8b0dc
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-PANEDOCKRESOLVE-TEST-TS-4fdcb558
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-PANEGEOMETRY-TEST-TS-ad29e3d7
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-PANEINPUTGATE-TEST-TS-06a1530b
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-PANEORIGIN-TEST-TS-6d99d562
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-PANESHELL-TEST-TS-e9209065
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-PTYBRIDGE-TEST-TS-3f30eb8e
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-SENTENCEBUFFER-TEST-TS-4bcd3337
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-SHELLINPUTSNAPSHOT-TEST-TS-9e6558fc
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-TERMINALFEEDPOLICY-TEST-TS-a929e750
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-TERMINALFOCUS-TEST-TS-ff98409c
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-TERMINALMEMORYPOLICY-TEST-TS-19d7b4ce
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-THEMEBRIDGE-TEST-TS-4fb837c0
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TERMINAL-TUIGATE-TEST-TS-146c1508
---

# linkAffordance.ts

Terminal link affordances classify only web URLs and file paths. Unsafe or unsupported OSC-8 URIs never receive pointer affordances; path targets resolve against pane CWD/workspace context before validation.
