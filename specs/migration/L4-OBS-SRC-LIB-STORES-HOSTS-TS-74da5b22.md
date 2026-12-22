---
id: L4-OBS-SRC-LIB-STORES-HOSTS-TS-74da5b22
level: L4
parent: L3-OBS-SRC-LIB-STORES-c2ef71cf
title: hosts.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/lib/stores/hosts.ts
test_targets:
  - archive/spa/src/lib/actions/hostSessionDrag.test.ts
  - archive/spa/src/lib/hosts/hostSessionIsolation.test.ts
  - archive/spa/src/lib/remote/cloud/cloudHostStore.test.ts
  - archive/spa/src/lib/stores/clipboardResolve.test.ts
  - archive/spa/src/lib/stores/contextMenu.test.ts
  - archive/spa/src/lib/stores/dockRegionPicker.test.ts
  - archive/spa/src/lib/stores/editorWindow.test.ts
  - archive/spa/src/lib/stores/explorerLayout.test.ts
  - archive/spa/src/lib/stores/fileEditor.test.ts
  - archive/spa/src/lib/stores/fileExplorer.test.ts
  - archive/spa/src/lib/stores/fileWatcherSync.test.ts
  - archive/spa/src/lib/stores/fsEvents.test.ts
  - archive/spa/src/lib/stores/gitGuardStats.test.ts
  - archive/spa/src/lib/stores/hosts.connect.test.ts
  - archive/spa/src/lib/stores/hosts.refresh.test.ts
  - archive/spa/src/lib/stores/hostsMutation.test.ts
  - archive/spa/src/lib/stores/hostsPublic.test.ts
  - archive/spa/src/lib/stores/imagePreviewVersion.test.ts
  - archive/spa/src/lib/stores/paneGitStatus.test.ts
  - archive/spa/src/lib/stores/paneTree.coverage.test.ts
  - archive/spa/src/lib/stores/paneTree.test.ts
  - archive/spa/src/lib/stores/processGuardPolicy.test.ts
  - archive/spa/src/lib/stores/project.test.ts
  - archive/spa/src/lib/stores/remoteStatus.test.ts
  - archive/spa/src/lib/stores/scmCache.test.ts
  - archive/spa/src/lib/stores/searchState.test.ts
  - archive/spa/src/lib/stores/settings.test.ts
  - archive/spa/src/lib/stores/terminalHistory.test.ts
  - archive/spa/src/lib/stores/termSettings.test.ts
  - archive/spa/src/lib/stores/themes.slug.test.ts
  - archive/spa/src/lib/stores/themes.test.ts
public_interface:
  - "export async function acceptSharedWorkspace(grantId: string): Promise<void>"
  - "export async function attachHostSession(request: HostAttachRequest):
    Promise<string | null>"
  - "export async function attachRemoteHostSession( hostId: string, sessionId:
    string, remoteWorkspaceId?: string, ): Promise<string>"
  - "export async function attachSession( socket: string, target: string,
    workspaceId?: string ): Promise<void>"
  - "export async function attachSessionAt( socket: string, target: string,
    targetPaneId: string, region: AttachRegion ): Promise<void>"
  - "export async function changeHostPaneShell( hostId: string, workspaceId:
    string, paneId: string, shellId: string, ): Promise<void>"
  - "export async function closeHostPane(hostId: string, workspaceId: string,
    paneId: string): Promise<void>"
  - "export async function closeHostWorkspace(hostId: string, workspaceId:
    string): Promise<void>"
  - "export async function connectHost( kind: 'remote' | 'rdg', label: string,
    addr: string, token?: string, channel: 'lan' | 'public' = 'lan', ):
    Promise<void>"
  - "export async function createHostPane(hostId: string, workspaceId: string):
    Promise<void>"
  - "export async function createHostWorkspace(hostId: string, name?: string):
    Promise<void>"
  - "export async function detachRemoteHostSession(paneId: string):
    Promise<void>"
  - "export async function disconnectHost(hostId: string): Promise<void>"
  - "export async function forgetHost(hostId: string): Promise<void>"
  - "export async function hostShellChoices(hostId: string): Promise<Array<"
  - "export async function newHeadlessSession(name?: string, cwd?: string):
    Promise<string>"
  - "export async function openHostWorkspace(hostId: string, workspaceId:
    string): Promise<void>"
  - "export async function openSharedWorkspace(session: HostSession):
    Promise<void>"
  - "export async function refreshHostTopology( hostId: string, options?: {
    supersede?: boolean; onProgress?: HostForestProgressListener }, ):
    Promise<HostForestResult | null>"
  - "export async function refreshHosts(): Promise<void>"
  - "export async function renameHostWorkspace( hostId: string, workspaceId:
    string, name: string, ): Promise<void>"
  - "export async function retryHostTopology(hostId: string):
    Promise<HostForestResult | null>"
  - "export async function revokeSharedWorkspace(grantId: string): Promise<void>"
  - "export async function saveHostWorkspace( hostId: string, workspaceId:
    string, name: string, ): Promise<void>"
  - "export async function terminateSession(socket: string, target: string):
    Promise<void>"
  - "export function cancelHostTopologyRetry(hostId: string): void"
  - "export function collectAttachedRemotePanes( sessions: readonly
    Pick<HostSession, 'workspaceId' | 'remoteSessionId' | 'attached'>[], ):
    AttachedRemotePaneIndex"
  - "export function hasHostTopologyLink(hostId: string): boolean"
  - "export function hostShareDeviceName(hostId: string): string | undefined"
  - "export function isRemotePaneAttached( index: AttachedRemotePaneIndex,
    workspaceId: string, paneId: string, paneOccurrences: number, ): boolean"
  - "export function lanConnectionError( host: string, port: number, secure:
    boolean, detail?: string, category?: 'user' | 'parked' | 'channel', ):
    string"
  - "export function lanTrustUrl(host: string, port: number): string"
  - "export function registerHostTopologyLink(source: RegisteredHostLink): () =>
    void"
  - "export function remotePaneKey(workspaceId: string, paneId: string): string"
  - export interface AttachedRemotePaneIndex
  - export interface Host
  - export interface HostAttachRequest
  - export interface HostConnectProgress
  - export interface HostSession
  - export interface HostWorkspace
  - export interface NativeSessionInfo
  - export interface RegisteredHostLink
  - export type HostKind
  - export type HostStatus
verified_by:
  - TEST-OBS-SRC-LIB-ACTIONS-HOSTSESSIONDRAG-TEST-TS-fe959003
  - TEST-OBS-SRC-LIB-HOSTS-HOSTSESSIONISOLATION-TEST-TS-a2500470
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-CLOUDHOSTSTORE-TEST-TS-a2df9830
  - TEST-OBS-SRC-LIB-STORES-CLIPBOARDRESOLVE-TEST-TS-d8cab7c6
  - TEST-OBS-SRC-LIB-STORES-CONTEXTMENU-TEST-TS-c5d624d2
  - TEST-OBS-SRC-LIB-STORES-DOCKREGIONPICKER-TEST-TS-b7ce6df6
  - TEST-OBS-SRC-LIB-STORES-EDITORWINDOW-TEST-TS-965f4022
  - TEST-OBS-SRC-LIB-STORES-EXPLORERLAYOUT-TEST-TS-489203e2
  - TEST-OBS-SRC-LIB-STORES-FILEEDITOR-TEST-TS-396c0017
  - TEST-OBS-SRC-LIB-STORES-FILEEXPLORER-TEST-TS-8df44237
  - TEST-OBS-SRC-LIB-STORES-FILEWATCHERSYNC-TEST-TS-9e135a5d
  - TEST-OBS-SRC-LIB-STORES-FSEVENTS-TEST-TS-f628ded6
  - TEST-OBS-SRC-LIB-STORES-GITGUARDSTATS-TEST-TS-680ef77e
  - TEST-OBS-SRC-LIB-STORES-HOSTRECONNECT-TEST-TS-e82e61be
  - TEST-OBS-SRC-LIB-STORES-HOSTRECONNECTPRODUCT-TEST-TS-9598a61c
  - TEST-OBS-SRC-LIB-STORES-HOSTS-CONNECT-TEST-TS-3c065b9c
  - TEST-OBS-SRC-LIB-STORES-HOSTS-REFRESH-TEST-TS-57fb3707
  - TEST-OBS-SRC-LIB-STORES-HOSTSMUTATION-TEST-TS-ef74d67d
  - TEST-OBS-SRC-LIB-STORES-HOSTSOUTBOUND-TEST-TS-afc6c610
  - TEST-OBS-SRC-LIB-STORES-HOSTSOUTBOUNDPRODUCT-TEST-TS-c9cf71df
  - TEST-OBS-SRC-LIB-STORES-HOSTSPUBLIC-TEST-TS-b49d4adf
  - TEST-OBS-SRC-LIB-STORES-IMAGEPREVIEWVERSION-TEST-TS-c18c0477
  - TEST-OBS-SRC-LIB-STORES-PANEGITSTATUS-TEST-TS-73bc40e2
  - TEST-OBS-SRC-LIB-STORES-PANETREE-COVERAGE-TEST-TS-747ca055
  - TEST-OBS-SRC-LIB-STORES-PANETREE-TEST-TS-8fb828ce
  - TEST-OBS-SRC-LIB-STORES-PROCESSGUARDPOLICY-TEST-TS-a94798ee
  - TEST-OBS-SRC-LIB-STORES-PROJECT-TEST-TS-b97586fc
  - TEST-OBS-SRC-LIB-STORES-REMOTESTATUS-TEST-TS-a66e6e00
  - TEST-OBS-SRC-LIB-STORES-SCMCACHE-TEST-TS-69c519de
  - TEST-OBS-SRC-LIB-STORES-SEARCHSTATE-TEST-TS-7c629e13
  - TEST-OBS-SRC-LIB-STORES-SETTINGS-TEST-TS-ebb9f869
  - TEST-OBS-SRC-LIB-STORES-TERMINALHISTORY-TEST-TS-49edc8b5
  - TEST-OBS-SRC-LIB-STORES-TERMSETTINGS-TEST-TS-222ac7cd
  - TEST-OBS-SRC-LIB-STORES-THEMES-SLUG-TEST-TS-146943ed
  - TEST-OBS-SRC-LIB-STORES-THEMES-TEST-TS-8b9fb08d
---

# hosts.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.

## CHG-090 映射处置 — 测试引用

旧测试已随 CHG-070 源链迁出。保留原始测试映射及 Git 归档证据，移除现役失效引用。其余原有测试目标保留，不按名称猜测替代覆盖。

原始 test_targets

```json
[
  "src/lib/actions/hostSessionDrag.test.ts",
  "src/lib/hosts/hostSessionIsolation.test.ts",
  "src/lib/remote/cloud/cloudHostStore.test.ts",
  "src/lib/stores/clipboardResolve.test.ts",
  "src/lib/stores/contextMenu.test.ts",
  "src/lib/stores/dockRegionPicker.test.ts",
  "src/lib/stores/editorWindow.test.ts",
  "src/lib/stores/explorerLayout.test.ts",
  "src/lib/stores/fileEditor.test.ts",
  "src/lib/stores/fileExplorer.test.ts",
  "src/lib/stores/fileWatcherSync.test.ts",
  "src/lib/stores/fsEvents.test.ts",
  "src/lib/stores/gitGuardStats.test.ts",
  "src/lib/stores/hostReconnect.test.ts",
  "src/lib/stores/hostReconnectProduct.test.ts",
  "src/lib/stores/hosts.connect.test.ts",
  "src/lib/stores/hosts.refresh.test.ts",
  "src/lib/stores/hostsMutation.test.ts",
  "src/lib/stores/hostsOutbound.test.ts",
  "src/lib/stores/hostsOutboundProduct.test.ts",
  "src/lib/stores/hostsPublic.test.ts",
  "src/lib/stores/imagePreviewVersion.test.ts",
  "src/lib/stores/paneGitStatus.test.ts",
  "src/lib/stores/paneTree.coverage.test.ts",
  "src/lib/stores/paneTree.test.ts",
  "src/lib/stores/processGuardPolicy.test.ts",
  "src/lib/stores/project.test.ts",
  "src/lib/stores/remoteStatus.test.ts",
  "src/lib/stores/scmCache.test.ts",
  "src/lib/stores/searchState.test.ts",
  "src/lib/stores/settings.test.ts",
  "src/lib/stores/terminalHistory.test.ts",
  "src/lib/stores/termSettings.test.ts",
  "src/lib/stores/themes.slug.test.ts",
  "src/lib/stores/themes.test.ts"
]
```

`src/lib/stores/hostReconnect.test.ts` → `docs/archive/CHG-070/hostReconnect.test.ts`

`src/lib/stores/hostReconnectProduct.test.ts` → `docs/archive/CHG-070/hostReconnectProduct.test.ts`

`src/lib/stores/hostsOutbound.test.ts` → `docs/archive/CHG-070/hostsOutbound.test.ts`

`src/lib/stores/hostsOutboundProduct.test.ts` → `docs/archive/CHG-070/hostsOutboundProduct.test.ts`

## CHG-090 映射处置 — 导出快照

CHG-070 后 Host 输出泵、重连与进程操作归 Runtime，展示 stores 不再导出旧 owner 方法。 仅更新迁移观察的确定性导出快照，产品要求保留。按 SpecTree SOP 执行 interface L4-OBS-SRC-LIB-STORES-HOSTS-TS-74da5b22 --confirm 后重新批准和锁定。

旧声明保留如下。

```json
[
  "export async function acceptSharedWorkspace(grantId: string): Promise<void>",
  "export async function attachHostSession(request: HostAttachRequest): Promise<string | null>",
  "export async function attachRemoteHostSession( hostId: string, sessionId: string, remoteWorkspaceId?: string, ): Promise<string>",
  "export async function attachSession( socket: string, target: string, workspaceId?: string ): Promise<void>",
  "export async function attachSessionAt( socket: string, target: string, targetPaneId: string, region: AttachRegion ): Promise<void>",
  "export async function changeHostPaneShell( hostId: string, workspaceId: string, paneId: string, shellId: string, ): Promise<void>",
  "export async function closeHostPane(hostId: string, workspaceId: string, paneId: string): Promise<void>",
  "export async function closeHostWorkspace(hostId: string, workspaceId: string): Promise<void>",
  "export async function connectHost( kind: 'remote' | 'rdg', label: string, addr: string, token?: string, channel: 'lan' | 'public' = 'lan', ): Promise<void>",
  "export async function createHostPane(hostId: string, workspaceId: string): Promise<void>",
  "export async function createHostWorkspace(hostId: string, name?: string): Promise<void>",
  "export async function detachRemoteHostSession(paneId: string): Promise<void>",
  "export async function disconnectHost(hostId: string): Promise<void>",
  "export async function fetchForeignHistoryTail( hostId: string, sessionId: string, ): Promise<HistoryTailSnapshot | null>",
  "export async function fetchLiveBackpressure( hostId: string, ): Promise<LiveBackpressureDto | null>",
  "export async function fetchOutboundStats(hostId: string): Promise<OutboundStats | null>",
  "export async function forgetHost(hostId: string): Promise<void>",
  "export async function hostShellChoices(hostId: string): Promise<Array<",
  "export async function markHostPaneAgent( hostId: string, workspaceId: string, paneId: string, on: boolean, ): Promise<void>",
  "export async function newHeadlessSession(name?: string, cwd?: string): Promise<string>",
  "export async function openHostWorkspace(hostId: string, workspaceId: string): Promise<void>",
  "export async function openSharedWorkspace(session: HostSession): Promise<void>",
  "export async function pumpAllConnectedOutbound(): Promise<number>",
  "export async function pumpHostOutput(hostId: string): Promise<number>",
  "export async function refreshHostTopology( hostId: string, options?: { supersede?: boolean; onProgress?: HostForestProgressListener }, ): Promise<HostForestResult | null>",
  "export async function refreshHosts(): Promise<void>",
  "export async function renameHostWorkspace( hostId: string, workspaceId: string, name: string, ): Promise<void>",
  "export async function retryHostTopology(hostId: string): Promise<HostForestResult | null>",
  "export async function revokeSharedWorkspace(grantId: string): Promise<void>",
  "export async function saveHostWorkspace( hostId: string, workspaceId: string, name: string, ): Promise<void>",
  "export async function terminateSession(socket: string, target: string): Promise<void>",
  "export function attachSeedPlanForSession( hostId: string, sessionId: string, reattach: boolean, ): ReturnType<typeof planAttachSeed>",
  "export function cancelHostTopologyRetry(hostId: string): void",
  "export function collectAttachedRemotePanes( sessions: readonly Pick<HostSession, 'workspaceId' | 'remoteSessionId' | 'attached'>[], ): AttachedRemotePaneIndex",
  "export function hasHostTopologyLink(hostId: string): boolean",
  "export function historyBadgeForSession(hostId: string, sessionId: string): string",
  "export function hostOperatorAlert( hostId: string, reconnectAttempt: number, ): string | null",
  "export function hostShareDeviceName(hostId: string): string | undefined",
  "export function isRemotePaneAttached( index: AttachedRemotePaneIndex, workspaceId: string, paneId: string, paneOccurrences: number, ): boolean",
  "export function lanConnectionError( host: string, port: number, secure: boolean, detail?: string, category?: 'user' | 'parked' | 'channel', ): string",
  "export function lanTrustUrl(host: string, port: number): string",
  "export function noteLifecycleDetach(hostId: string, sessionId: string): void",
  "export function noteLifecycleFanout(hostId: string, bytes: number): void",
  "export function noteLifecycleSubscribe(hostId: string, sessionId: string): void",
  "export function noteOutboundReconnectAttempt(hostId: string): number",
  "export function notePumpBatch(hostId: string, byteLength: number, capHint = 256 * 1024): void",
  "export function pumpBadgeForHost(hostId: string): string",
  "export function registerHostTopologyLink(source: RegisteredHostLink): () => void",
  "export function remotePaneKey(workspaceId: string, paneId: string): string",
  "export function resetOutboundReconnectAttempt(hostId: string): void",
  "export interface AttachedRemotePaneIndex",
  "export interface Host",
  "export interface HostAttachRequest",
  "export interface HostConnectProgress",
  "export interface HostSession",
  "export interface HostWorkspace",
  "export interface LiveBackpressureDto",
  "export interface NativeSessionInfo",
  "export interface OutboundStats",
  "export interface RegisteredHostLink",
  "export type HostKind",
  "export type HostStatus"
]
```
