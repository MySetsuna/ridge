---
id: L4-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-PROTOCOLADMISSION-TS-74e028fa
level: L4
parent: L3-OBS-PACKAGES-REMOTE-SRC-SHARED-TRANSPORT-a4b7a712
title: protocolAdmission.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/remote-shared/src/shared/transport/protocolAdmission.ts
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
  - "export function admitDesktopMethod(method: string): AdmitResult"
  - "export function admitRemoteMethod(method: string): AdmitResult"
  - "export function canonicalizeMethod(method: string): string"
  - "export function forbiddenPresent(allowlist: string[], forbidden: readonly
    string[]): string[]"
  - "export function isDesktopPrivileged(method: string): boolean"
  - "export function isValidMethodName(method: string): boolean"
  - "export function methodCategory( method: string, ): 'desktop_host' |
    'teammate' | 'workspace' | 'terminal' | 'other'"
  - "export function missingRequired(allowlist: string[], required: readonly
    string[]): string[]"
  - "export function remoteMayInvoke(method: string, isRemoteController:
    boolean): boolean"
  - "export function validateTeammateHostsBoundary(allowlist: string[]):"
  - export type AdmitResult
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

# protocolAdmission.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
