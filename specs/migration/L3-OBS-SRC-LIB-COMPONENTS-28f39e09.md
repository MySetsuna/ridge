---
id: L3-OBS-SRC-LIB-COMPONENTS-28f39e09
level: L3
parent: L2-OBS-SRC-25a66342
title: src/lib/components module
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/components/ContextMenu.svelte
  - archive/spa/src/lib/components/customTheme.ts
  - archive/spa/src/lib/components/CustomThemeModal.svelte
  - archive/spa/src/lib/components/DevIssueDialog.svelte
  - archive/spa/src/lib/components/DiffEditorModal.svelte
  - archive/spa/src/lib/components/EditorWindow.svelte
  - archive/spa/src/lib/components/Explorer.svelte
  - archive/spa/src/lib/components/explorerPaste.ts
  - archive/spa/src/lib/components/FileEditor.svelte
  - archive/spa/src/lib/components/FileTree.svelte
  - archive/spa/src/lib/components/GitGraph.svelte
  - archive/spa/src/lib/components/gitGraphLayout.ts
  - archive/spa/src/lib/components/ImagePreviewOverlay.svelte
  - archive/spa/src/lib/components/inputBufferTracker.ts
  - archive/spa/src/lib/components/LangSwitch.svelte
  - archive/spa/src/lib/components/MarkdownPreview.svelte
  - archive/spa/src/lib/components/PaneDiffPill.svelte
  - archive/spa/src/lib/components/PaneGitPill.svelte
  - archive/spa/src/lib/components/PaneRepoSwitcher.svelte
  - archive/spa/src/lib/components/PaneShellSwitcher.svelte
  - archive/spa/src/lib/components/QuickOpen.svelte
  - archive/spa/src/lib/components/RidgeDialog.svelte
  - archive/spa/src/lib/components/RidgePane.svelte
  - archive/spa/src/lib/components/SaveWorkspaceDialog.svelte
  - archive/spa/src/lib/components/SearchModal.svelte
  - archive/spa/src/lib/components/SearchSidebar.svelte
  - archive/spa/src/lib/components/SettingsPanel.svelte
  - archive/spa/src/lib/components/SidebarPluginRegion.svelte
  - archive/spa/src/lib/components/SourceControl.svelte
  - archive/spa/src/lib/components/SplitContainer.svelte
  - archive/spa/src/lib/components/Toggle.svelte
  - archive/spa/src/lib/components/WindToast.svelte
  - archive/spa/src/lib/components/WorkspaceSidebar.svelte
  - archive/spa/src/lib/components/WorkspaceTabs.svelte
public_interface:
  - "export function alertDialog(opts: DialogOptions): Promise<void>"
  - "export function buildThemeEntry(f: ThemeFormState): ThemeEntry"
  - "export function choiceDialog(opts: DialogOptions & { secondaryLabel: string
    }): Promise<ChoiceResult>"
  - "export function colorForHash(hash: string): string"
  - "export function colorForLane(laneIndex: number): string"
  - "export function computeReplaySequence(state: InputBufferState): string"
  - "export function confirmDialog(opts: DialogOptions): Promise<boolean>"
  - "export function deriveBufferEvent(spec: KeySpec): InputBufferEvent | null"
  - "export function layoutGraph( commits: GraphCommit[], options: { dx?:
    number; dy?: number; padX?: number; padY?: number; /** 当某 commit
    被展开（GitGraph inline 详情）时，在该 commit 下方多腾出的高度。 */ expandedHash?: string;
    expandedExtra?: number; } = {} ): LayoutOutput"
  - "export function openDiffEditor(args: OpenDiffArgs): void"
  - "export function previewStyle(colors: Record<string, string>): string"
  - "export function promptDialog(opts: DialogOptions): Promise<string | null>"
  - "export function summarizeExplorerPaste(outcomes: readonly
    ExplorerPasteOutcome[]): ExplorerPasteSummary"
  - "export function updateInputBuffer( state: InputBufferState, ev:
    InputBufferEvent ): InputBufferState"
  - export interface DialogOptions
  - export interface ExplorerPasteFailure
  - export interface ExplorerPasteSummary
  - export interface GraphCommit
  - export interface InputBufferState
  - export interface KeySpec
  - export interface LayoutOutput
  - export interface OpenDiffArgs
  - export interface RenderedDot
  - export interface RenderedLine
  - export interface ThemeFormState
  - export type ChoiceResult
  - export type ExplorerPasteOutcome
  - export type InputBufferEvent
test_targets: []
---

# src/lib/components module

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
