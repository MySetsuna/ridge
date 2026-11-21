import type { PaneInfo, PaneRef, RemotePanel, WorkspaceInfo } from '@ridge/remote';

export type RemoteViewer = {
  kind: 'file' | 'diff';
  path: string;
  line?: number;
  cached?: boolean;
};

/** Pure browser/UI state. Remote snapshots and terminal kernels live elsewhere. */
export class MobileRemoteUiState {
  /** Workspace + pane move as one value so effects never observe a cross-wired pair. */
  private activeLocation = $state<{ workspaceId: string; paneId: string | null; version: number }>({
    workspaceId: '',
    paneId: null,
    version: 0,
  });
  selectionMode = $state(false);
  sentenceBuffer = $state(false);
  sidebarTab = $state<RemotePanel | null>(null);
  viewer = $state<RemoteViewer | null>(null);
  showKeyboard = $state(true);
  keyboardShift = $state(0);

  constructor(sentenceBuffer: boolean) {
    this.sentenceBuffer = sentenceBuffer;
  }

  get activeWorkspaceId(): string {
    return this.activeLocation.workspaceId;
  }

  set activeWorkspaceId(workspaceId: string) {
    this.navigate(workspaceId, workspaceId === this.activeLocation.workspaceId ? this.activeLocation.paneId : null);
  }

  get activePaneId(): string | null {
    return this.activeLocation.paneId;
  }

  set activePaneId(paneId: string | null) {
    this.navigate(this.activeWorkspaceId, paneId);
  }

  get selectionVersion(): number {
    return this.activeLocation.version;
  }

  activePaneRef(): PaneRef | null {
    const { workspaceId, paneId } = this.activeLocation;
    return workspaceId && paneId ? { workspaceId, paneId } : null;
  }

  reconcileWorkspace(workspace: Pick<WorkspaceInfo, 'id' | 'panes'>, knownPanes?: readonly PaneInfo[]): void {
    const currentPaneId = workspace.id === this.activeWorkspaceId ? this.activePaneId : null;
    const panes = workspace.panes ?? knownPanes;
    if (!panes) {
      this.navigate(workspace.id, currentPaneId);
      return;
    }
    this.navigate(workspace.id, panes.find(pane => pane.id === currentPaneId)?.id ?? panes[0]?.id ?? null);
  }

  navigate(workspaceId: string, paneId: string | null): void {
    if (workspaceId === this.activeWorkspaceId && paneId === this.activePaneId) return;
    this.select(workspaceId, paneId);
  }

  /** An explicit selection supersedes old results even when its PaneRef is unchanged. */
  select(workspaceId: string, paneId: string | null): void {
    this.activeLocation = { workspaceId, paneId, version: this.selectionVersion + 1 };
  }
}
