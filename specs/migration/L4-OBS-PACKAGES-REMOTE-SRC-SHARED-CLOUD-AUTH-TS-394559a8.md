---
id: L4-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-AUTH-TS-394559a8
level: L4
parent: L3-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-52c9de8f
title: auth.ts
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/remote-shared/src/shared/cloud/auth.ts
test_targets:
  - archive/remote-shared/src/shared/cloud/__cloudE2eHarness.test.ts
  - archive/remote-shared/src/shared/cloud/apiClient.refresh.test.ts
  - archive/remote-shared/src/shared/cloud/apiClient.test.ts
  - archive/remote-shared/src/shared/cloud/auth.test.ts
  - archive/remote-shared/src/shared/cloud/cloudHostBridge.test.ts
  - archive/remote-shared/src/shared/cloud/cloudHostPaneSource.test.ts
  - archive/remote-shared/src/shared/cloud/controllerCloudProvider.test.ts
  - archive/remote-shared/src/shared/cloud/controllerIdentity.test.ts
  - archive/remote-shared/src/shared/cloud/controllerInstanceId.test.ts
  - archive/remote-shared/src/shared/cloud/deviceTrust.test.ts
  - archive/remote-shared/src/shared/cloud/e2ee.test.ts
  - archive/remote-shared/src/shared/cloud/faultInjection.test.ts
  - archive/remote-shared/src/shared/cloud/keyBinding.test.ts
  - archive/remote-shared/src/shared/cloud/priorityFrameQueue.test.ts
  - archive/remote-shared/src/shared/cloud/remoteAllowlist.test.ts
  - archive/remote-shared/src/shared/cloud/ridgeCloudProvider.test.ts
  - archive/remote-shared/src/shared/cloud/signaling/conformance.test.ts
  - archive/remote-shared/src/shared/cloud/signaling/drift.test.ts
  - archive/remote-shared/src/shared/cloud/weakNetLab.test.ts
  - archive/remote-shared/src/shared/cloud/workspaceScope.test.ts
public_interface:
  - "export async function activateKey(key: string, username?: string):
    Promise<CloudAuthState>"
  - "export async function activateThisDevice( deviceName: string, onProgress?:
    (p: DeviceActivationProgress)"
  - "export async function bootstrapFromCookie(): Promise<boolean>"
  - "export async function checkin(): Promise<CheckinResult>"
  - "export async function forgotPassword(email: string): Promise<void>"
  - "export async function login(email: string, password: string):
    Promise<CloudAuthState>"
  - "export async function loginViaBrowser(opts: BrowserLoginOptions = {}):
    Promise<CloudAuthState>"
  - "export async function refreshMe(): Promise<CloudAuthState>"
  - "export async function resetPassword(email: string, code: string, password:
    string): Promise<CloudAuthState>"
  - "export function hasActiveTime(state: CloudAuthState): boolean"
  - "export function hasCheckedInToday(state: CloudAuthState): boolean"
  - "export function isLoggedIn(state: CloudAuthState): boolean"
  - "export function isPremium(state: CloudAuthState): boolean"
  - "export function logout(): void"
  - "export function publicEntryDomain(state: CloudAuthState): string | null"
  - "export function refreshAccess(): Promise<boolean>"
  - "export function snapshot(): CloudAuthState"
  - export interface BrowserLoginOptions
  - export interface BrowserLoginProgress
  - export interface CloudAuthState
  - export interface DeviceActivationProgress
verified_by:
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-CLOUDE2EHARNESS-TEST-TS-369a5af1
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-APICLIENT-REFRESH-TEST-TS-ae2beee9
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-APICLIENT-TEST-TS-54ddea70
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-AUTH-TEST-TS-8907fcc2
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-CLOUDHOSTBRIDGE-TEST-TS-731be498
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-CLOUDHOSTPANESOURCE-TEST-TS-5698aba6
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-CONTROLLERCLOUDPROVIDER-TEST-TS-fa839b23
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-CONTROLLERIDENTITY-TEST-TS-dd543ad2
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-CONTROLLERINSTANCEID-TEST-TS-471305fa
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-DEVICETRUST-TEST-TS-356a0744
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-E2EE-TEST-TS-81cb1212
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-FAULTINJECTION-TEST-TS-7005e479
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-KEYBINDING-TEST-TS-3c0d052f
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-PRIORITYFRAMEQUEUE-TEST-TS-8e7fa935
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-REMOTEALLOWLIST-TEST-TS-ad14903f
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-RIDGECLOUDPROVIDER-TEST-TS-149b31d2
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-SIGNALING-CONFORMANCE-TEST-TS-50aa4f26
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-SIGNALING-DRIFT-TEST-TS-52f30651
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-WEAKNETLAB-TEST-TS-e7298069
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-CLOUD-WORKSPACESCOPE-TEST-TS-184beaf5
---

# auth.ts

Observed from the existing project. Confirm intended behavior, targets, and interfaces before baseline.
