---
id: L4-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-WSREMOTE-TS-7bf1c73c
level: L4
parent: L3-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-a4b7a712
title: wsRemote.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/remote-shared/src/shared/transport/wsRemote.ts
test_targets:
  - archive/remote-shared/src/shared/transport/capabilityContract.test.ts
  - archive/remote-shared/src/shared/transport/cloudChunk.test.ts
  - archive/remote-shared/src/shared/transport/cloudMux.test.ts
  - archive/remote-shared/src/shared/transport/cloudWebrtcAdapter.test.ts
  - archive/remote-shared/src/shared/transport/conformance.test.ts
  - archive/remote-shared/src/shared/transport/lanWsAdapter.test.ts
  - archive/remote-shared/src/shared/transport/matrixParity.test.ts
  - archive/remote-shared/src/shared/transport/paneRpcScheduler.test.ts
  - archive/remote-shared/src/shared/transport/protocolAdmission.test.ts
  - archive/remote-shared/src/shared/transport/protocolAdmissionProduct.test.ts
  - archive/remote-shared/src/shared/transport/random.test.ts
  - archive/remote-shared/src/shared/transport/remoteInvokeAdmit.test.ts
  - archive/remote-shared/src/shared/transport/remotePerfTrace.test.ts
  - archive/remote-shared/src/shared/transport/rpcClient.test.ts
  - archive/remote-shared/src/shared/transport/unknownText.test.ts
  - archive/remote-shared/src/shared/transport/wsRemote.behavior.test.ts
  - archive/remote-shared/src/shared/transport/wsRemotePending.test.ts
  - archive/remote-shared/src/shared/transport/wsRemoteRpcScheduler.test.ts
  - archive/remote-shared/src/shared/transport/wsRemoteUrl.test.ts
public_interface:
  - export class RemoteConnection
  - "export function classifyFailure(code?: string, closeCode?: number):
    ConnectionFailure"
  - "export function pendingKey(responseType: string, reqId: unknown): string"
  - "export function remoteWebSocketUrl(input: { host: string; port: number;
    auth: string; authType: 'code' | 'token'; device: string; secure: boolean;
    }): string"
  - export interface AgentHistoryReply
  - export interface AgentMessageReceipt
  - export interface AgentMessageTarget
  - export interface ConnectionFailure
  - export interface FileEntry
  - export interface GitStatus
  - export interface HitlPendingItem
  - export interface OrchestrationHealth
  - export interface PaneInfo
  - export interface PendingScrollbackPage
  - export interface RemoteLink
  - export interface RemoteShellInfo
  - export interface SavedWorkspaceFile
  - export interface TeammateGroup
  - export interface TeammateRosterMember
  - export interface TeammateTopology
  - export interface ThemeSnapshot
  - export interface WorkspaceInfo
  - export type ConnectionFailureCategory
  - export type ConnectionState
  - export type HitlResolveOutcome
  - export type MetaListener
  - export type PtyResizeListener
  - export type RawByteListener
  - export type TerminalFrameListener
  - export type ThemeListener
  - export type WsMessage
verified_by:
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-CAPABILITYCONTRACT-TEST-TS-b0bfbedf
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-CLOUDCHUNK-TEST-TS-cd20cdb9
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-CLOUDMUX-TEST-TS-2d7e0111
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-CLOUDWEBRTCADAPTER-TEST-TS-8470c932
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-CONFORMANCE-TEST-TS-6908b6ac
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-LANWSADAPTER-TEST-TS-a2b9af4c
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-MATRIXPARITY-TEST-TS-d457ef87
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-PANERPCSCHEDULER-TEST-TS-ad772920
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-PROTOCOLADMISSION-TEST-TS-535b3e0d
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-PROTOCOLADMISSIONPRODUCT-TEST-TS-1940534e
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-RANDOM-TEST-TS-d885afcc
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-REMOTEINVOKEADMIT-TEST-TS-d1037371
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-REMOTEPERFTRACE-TEST-TS-a6430a11
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-RPCCLIENT-TEST-TS-605f379d
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-UNKNOWNTEXT-TEST-TS-ffdcdbcf
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-WSREMOTE-BEHAVIOR-TEST-TS-8b7a590c
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-WSREMOTEPENDING-TEST-TS-ee9c7d29
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-WSREMOTERPCSCHEDULER-TEST-TS-04be1fed
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-WSREMOTEURL-TEST-TS-a219c8e6
---

# wsRemote.ts

LAN and cloud links share the PendingScrollbackPage atomic commit contract. Cursor validation, synchronous kernel mutation, cursor advancement, and in-flight release occur as one non-interleavable operation; stale, duplicate, failed, or discarded pages cannot alter cursor state.
