---
id: L4-OBS-SRC-SERVICE-WORKER-TS-0aba05b7
level: L4
parent: L3-OBS-SRC-25a66342
title: Remote 按需缓存与实时控制请求
status: LOCKED
origin: observed
migration_state: CONFIRMED
confidence: INFERRED
observed_source_hash: 818be4df993b9bce2ea80f7e8c6e71eff235432927f95f50ff567a75e0538727
code_targets:
  - archive/spa/src/service-worker.ts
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
  - archive/remote-shared/src/shared/hosts/foreignPaneStatus.test.ts
  - archive/remote-shared/src/shared/hosts/liveBackpressure.test.ts
  - archive/remote-shared/src/shared/hosts/livePumpPolicy.test.ts
  - archive/remote-shared/src/shared/hosts/outboundLifecycle.test.ts
  - archive/remote-shared/src/shared/hosts/outboundReconnect.test.ts
  - archive/remote-shared/src/shared/reconnectPolicy.test.ts
  - archive/remote-shared/src/shared/teammate/hitlAuditRemote.test.ts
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
  - archive/src-tauri/tests/win_manifest_boot.rs
  - archive/spa/src/lib/actions/hostSessionDrag.test.ts
  - archive/spa/src/lib/actions/overlayScroll.test.ts
  - archive/spa/src/lib/actions/paneDockDrag.test.ts
  - archive/spa/src/lib/components/customTheme.test.ts
  - archive/spa/src/lib/components/explorerPaste.test.ts
  - archive/spa/src/lib/components/GitGraph.test.ts
  - archive/spa/src/lib/components/inputBufferTracker.test.ts
  - archive/spa/src/lib/components/interactionContracts.test.ts
  - archive/spa/src/lib/components/SettingsPanel.test.ts
  - archive/spa/src/lib/components/SidebarLazyMount.test.ts
  - archive/spa/src/lib/components/SplitContainer.test.ts
  - archive/spa/src/lib/hosts/compositionHarness.test.ts
  - archive/spa/src/lib/hosts/foreignHistorySession.test.ts
  - archive/spa/src/lib/hosts/hostConnectFlow.test.ts
  - archive/spa/src/lib/hosts/hostControlSurface.test.ts
  - archive/spa/src/lib/hosts/hostForest.test.ts
  - archive/spa/src/lib/hosts/hostSessionIsolation.test.ts
  - archive/spa/src/lib/hosts/remotePaneBindings.test.ts
  - archive/spa/src/lib/lsp/lspClient.test.ts
  - archive/spa/src/lib/monaco/ridgeTheme.test.ts
  - archive/spa/src/lib/pure-logic-coverage.test.ts
  - archive/spa/src/lib/remote/cloud/cloudControllerBoot.integration.test.ts
  - archive/spa/src/lib/remote/cloud/cloudControllerBoot.test.ts
  - archive/spa/src/lib/remote/cloud/cloudHostStore.test.ts
  - archive/spa/src/lib/remote/cloud/sharedWorkspaceProjection.behavior.test.ts
  - archive/spa/src/lib/remote/cloud/sharedWorkspaceProjection.test.ts
  - archive/spa/src/lib/remote/remoteBootMode.test.ts
  - archive/spa/src/lib/remote/totpIdentitySync.test.ts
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
  - archive/spa/src/lib/teammate/agentCommuneModel.test.ts
  - archive/spa/src/lib/teammate/agentPaneHighlightSync.test.ts
  - archive/spa/src/lib/teammate/hitlAuditFilter.test.ts
  - archive/spa/src/lib/teammate/hitlAuditPanel.test.ts
  - archive/spa/src/lib/teammate/memberTasks.test.ts
  - archive/spa/src/lib/teammate/orchControlPlane.test.ts
  - archive/spa/src/lib/teammate/teammateGroups.test.ts
  - archive/spa/src/lib/teammate/teammateModel.test.ts
  - archive/spa/src/lib/teammate/workspaceMemory.test.ts
  - archive/spa/src/lib/terminal/desktopPaneResize.test.ts
  - archive/spa/src/lib/terminal/hostPorts.test.ts
  - archive/spa/src/lib/terminal/paneSizeSync.test.ts
  - archive/spa/src/lib/terminal/ptyWriteQueue.test.ts
  - archive/spa/src/lib/terminal/refreshEntrypoints.test.ts
  - archive/spa/src/lib/terminal/rendererBackend.test.ts
  - archive/spa/src/lib/transport/tauri.test.ts
  - archive/spa/src/lib/transport/tauriShim/bridge.test.ts
  - archive/spa/src/lib/transport/tauriShim/compatibility.test.ts
  - archive/spa/src/lib/transport/tauriShim/opener.test.ts
  - archive/spa/src/lib/transport/tauriShim/window.test.ts
  - archive/spa/src/lib/transport/ws.test.ts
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
  - archive/spa/src/remote/BottomTabBar.test.ts
  - archive/spa/src/remote/lib/clipboard.test.ts
  - archive/spa/src/remote/lib/cloudRemote.test.ts
  - archive/spa/src/remote/lib/generationGuard.test.ts
  - archive/spa/src/remote/lib/keyboardOffset.test.ts
  - archive/spa/src/remote/lib/listenerCleanup.test.ts
  - archive/spa/src/remote/lib/paneFeedScheduler.test.ts
  - archive/spa/src/remote/lib/paneLifecycle.test.ts
  - archive/spa/src/remote/lib/paneSwitchBuffer.test.ts
  - archive/spa/src/remote/lib/remoteGitActions.test.ts
  - archive/spa/src/remote/lib/RemoteGitPanel.test.ts
  - archive/spa/src/remote/lib/remoteQueries.test.ts
  - archive/spa/src/remote/lib/RemoteSidebar.test.ts
  - archive/spa/src/remote/lib/scrollbackWorker.test.ts
  - archive/spa/src/remote/lib/sidebarProvider.test.ts
  - archive/spa/src/remote/lib/SidebarTeamRoster.test.ts
  - archive/spa/src/remote/lib/teamRosterScope.test.ts
  - archive/spa/src/remote/lib/TerminalCanvas.test.ts
  - archive/spa/src/remote/lib/theme.test.ts
  - archive/spa/src/remote/lib/treeState.test.ts
  - archive/spa/src/remote/lib/WorkspaceTree.test.ts
  - archive/spa/src/remote/main.test.ts
  - archive/spa/src/remote/MainApp.test.ts
  - archive/spa/src/remote/pwaInstallScope.test.ts
  - archive/spa/src/remote/queryPolicy.test.ts
  - archive/spa/src/remote/runtimeMessagingScope.test.ts
  - archive/spa/src/service-worker.test.ts
  - archive/spa/src/shared/sidebar/gitRequestLifecycle.test.ts
  - archive/spa/src/shared/sidebar/sidebarRequestLifecycle.test.ts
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
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-HOSTS-FOREIGNPANESTATUS-TEST-TS-9fbe3344
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-HOSTS-LIVEBACKPRESSURE-TEST-TS-cfea6cb6
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-HOSTS-LIVEPUMPPOLICY-TEST-TS-1ed634a5
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-HOSTS-OUTBOUNDLIFECYCLE-TEST-TS-9e8e8887
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-HOSTS-OUTBOUNDRECONNECT-TEST-TS-1dd36e13
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-RECONNECTPOLICY-TEST-TS-3622e40f
  - TEST-OBS-PACKAGES-REMOTE-SRC-SHARED-TEAMMATE-HITLAUDITREMOTE-TEST-TS-27ed6157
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
  - TEST-OBS-SRC-TAURI-TESTS-WIN-MANIFEST-BOOT-RS-681c2eff
  - TEST-OBS-SRC-LIB-ACTIONS-HOSTSESSIONDRAG-TEST-TS-fe959003
  - TEST-OBS-SRC-LIB-ACTIONS-OVERLAYSCROLL-TEST-TS-9878339d
  - TEST-OBS-SRC-LIB-ACTIONS-PANEDOCKDRAG-TEST-TS-3c0ebf73
  - TEST-OBS-SRC-LIB-COMPONENTS-CUSTOMTHEME-TEST-TS-0b73284d
  - TEST-OBS-SRC-LIB-COMPONENTS-EXPLORERPASTE-TEST-TS-e29ef2f9
  - TEST-OBS-SRC-LIB-COMPONENTS-GITGRAPH-TEST-TS-69aabbd2
  - TEST-OBS-SRC-LIB-COMPONENTS-INPUTBUFFERTRACKER-TEST-TS-a37220a2
  - TEST-OBS-SRC-LIB-COMPONENTS-INTERACTIONCONTRACTS-TEST-TS-6ff9d90a
  - TEST-OBS-SRC-LIB-COMPONENTS-SETTINGSPANEL-TEST-TS-a77c4772
  - TEST-OBS-SRC-LIB-COMPONENTS-SIDEBARLAZYMOUNT-TEST-TS-a0bebf5d
  - TEST-OBS-SRC-LIB-COMPONENTS-SPLITCONTAINER-TEST-TS-1932765d
  - TEST-OBS-SRC-LIB-HOSTS-COMPOSITIONHARNESS-TEST-TS-911c519a
  - TEST-OBS-SRC-LIB-HOSTS-FOREIGNHISTORYSESSION-TEST-TS-0de097ce
  - TEST-OBS-SRC-LIB-HOSTS-HOSTCONNECTFLOW-TEST-TS-a765764d
  - TEST-OBS-SRC-LIB-HOSTS-HOSTCONTROLSURFACE-TEST-TS-3e384126
  - TEST-OBS-SRC-LIB-HOSTS-HOSTFOREST-TEST-TS-b3e38a29
  - TEST-OBS-SRC-LIB-HOSTS-HOSTSESSIONISOLATION-TEST-TS-a2500470
  - TEST-OBS-SRC-LIB-HOSTS-REMOTEPANEBINDINGS-TEST-TS-2377e089
  - TEST-OBS-SRC-LIB-LSP-LSPCLIENT-TEST-TS-bab87361
  - TEST-OBS-SRC-LIB-MONACO-RIDGETHEME-TEST-TS-3b597c0b
  - TEST-OBS-SRC-LIB-PURE-LOGIC-COVERAGE-TEST-TS-f70127cd
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-CLOUDCONTROLLERBOOT-INTEGRATION-TEST-TS-d930e02e
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-CLOUDCONTROLLERBOOT-TEST-TS-7f1c661a
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-CLOUDHOSTSTORE-TEST-TS-a2df9830
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-CLOUDHOSTTOPOLOGYLINK-TEST-TS-7c92f09e
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-SHAREDWORKSPACEPROJECTION-BEHAVIOR-TEST-TS-69e303c4
  - TEST-OBS-SRC-LIB-REMOTE-CLOUD-SHAREDWORKSPACEPROJECTION-TEST-TS-0dde9c6f
  - TEST-OBS-SRC-LIB-REMOTE-REMOTEBOOTMODE-TEST-TS-0c3742d1
  - TEST-OBS-SRC-LIB-REMOTE-TOTPIDENTITYSYNC-TEST-TS-a0141da8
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
  - TEST-OBS-SRC-LIB-TEAMMATE-AGENTCOMMUNEMODEL-TEST-TS-313d1942
  - TEST-OBS-SRC-LIB-TEAMMATE-AGENTPANEHIGHLIGHTSYNC-TEST-TS-68715b97
  - TEST-OBS-SRC-LIB-TEAMMATE-HITLAUDITFILTER-TEST-TS-1bebca23
  - TEST-OBS-SRC-LIB-TEAMMATE-HITLAUDITPANEL-TEST-TS-44e3a8b8
  - TEST-OBS-SRC-LIB-TEAMMATE-LAYOUTEVENT-TEST-TS-b130fa00
  - TEST-OBS-SRC-LIB-TEAMMATE-MEMBERTASKS-TEST-TS-0d803223
  - TEST-OBS-SRC-LIB-TEAMMATE-ORCHCONTROLPLANE-TEST-TS-71f485a7
  - TEST-OBS-SRC-LIB-TEAMMATE-TEAMMATEGROUPS-TEST-TS-e7ea1fa2
  - TEST-OBS-SRC-LIB-TEAMMATE-TEAMMATEMODEL-TEST-TS-99fea951
  - TEST-OBS-SRC-LIB-TEAMMATE-WORKSPACEMEMORY-TEST-TS-ac0bbd3e
  - TEST-OBS-SRC-LIB-TERMINAL-DESKTOPPANERESIZE-TEST-TS-38627314
  - TEST-OBS-SRC-LIB-TERMINAL-HOSTPORTS-TEST-TS-bed9ff49
  - TEST-OBS-SRC-LIB-TERMINAL-PANESIZESYNC-TEST-TS-8a1e46ba
  - TEST-OBS-SRC-LIB-TERMINAL-PTYRUNTIMESNAPSHOT-TEST-TS-a223e946
  - TEST-OBS-SRC-LIB-TERMINAL-PTYWRITEQUEUE-TEST-TS-b49b9e91
  - TEST-OBS-SRC-LIB-TERMINAL-REFRESHENTRYPOINTS-TEST-TS-dcf05e4d
  - TEST-OBS-SRC-LIB-TERMINAL-RENDERERBACKEND-TEST-TS-3fecf7c5
  - TEST-OBS-SRC-LIB-TRANSPORT-TAURI-TEST-TS-c25dafa7
  - TEST-OBS-SRC-LIB-TRANSPORT-TAURISHIM-BRIDGE-TEST-TS-77e048ec
  - TEST-OBS-SRC-LIB-TRANSPORT-TAURISHIM-COMPATIBILITY-TEST-TS-ca9e9ee4
  - TEST-OBS-SRC-LIB-TRANSPORT-TAURISHIM-OPENER-TEST-TS-4fc60727
  - TEST-OBS-SRC-LIB-TRANSPORT-TAURISHIM-WINDOW-TEST-TS-d57bdd41
  - TEST-OBS-SRC-LIB-TRANSPORT-WS-TEST-TS-fa7eff79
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
  - TEST-OBS-SRC-REMOTE-BOTTOMTABBAR-TEST-TS-fad01c6a
  - TEST-OBS-SRC-REMOTE-LIB-CLIPBOARD-TEST-TS-acf18327
  - TEST-OBS-SRC-REMOTE-LIB-CLOUDREMOTE-TEST-TS-8f8cb6d4
  - TEST-OBS-SRC-REMOTE-LIB-GENERATIONGUARD-TEST-TS-954c7584
  - TEST-OBS-SRC-REMOTE-LIB-KEYBOARDOFFSET-TEST-TS-aa391cba
  - TEST-OBS-SRC-REMOTE-LIB-LISTENERCLEANUP-TEST-TS-b750577c
  - TEST-OBS-SRC-REMOTE-LIB-PANEFEEDSCHEDULER-TEST-TS-6040ce95
  - TEST-OBS-SRC-REMOTE-LIB-PANELIFECYCLE-TEST-TS-b323d4f0
  - TEST-OBS-SRC-REMOTE-LIB-PANESWITCHBUFFER-TEST-TS-8eee2043
  - TEST-OBS-SRC-REMOTE-LIB-REMOTEGITACTIONS-TEST-TS-e28d50f2
  - TEST-OBS-SRC-REMOTE-LIB-REMOTEGITPANEL-TEST-TS-40e79e76
  - TEST-OBS-SRC-REMOTE-LIB-REMOTEQUERIES-TEST-TS-42897c52
  - TEST-OBS-SRC-REMOTE-LIB-REMOTESIDEBAR-TEST-TS-743bbf5b
  - TEST-OBS-SRC-REMOTE-LIB-SCROLLBACKWORKER-TEST-TS-a458774b
  - TEST-OBS-SRC-REMOTE-LIB-SIDEBARPROVIDER-TEST-TS-3032da1a
  - TEST-OBS-SRC-REMOTE-LIB-SIDEBARTEAMROSTER-TEST-TS-65740552
  - TEST-OBS-SRC-REMOTE-LIB-TEAMROSTERSCOPE-TEST-TS-a407e9aa
  - TEST-OBS-SRC-REMOTE-LIB-TERMINALCANVAS-TEST-TS-e83a9e51
  - TEST-OBS-SRC-REMOTE-LIB-THEME-TEST-TS-74f6feb0
  - TEST-OBS-SRC-REMOTE-LIB-TREESTATE-TEST-TS-bcbf35f8
  - TEST-OBS-SRC-REMOTE-LIB-WORKSPACETREE-TEST-TS-9753d5fd
  - TEST-OBS-SRC-REMOTE-MAIN-TEST-TS-d14db7b1
  - TEST-OBS-SRC-REMOTE-MAINAPP-TEST-TS-5cd570fc
  - TEST-OBS-SRC-REMOTE-PWAINSTALLSCOPE-TEST-TS-e8d7abb5
  - TEST-OBS-SRC-REMOTE-QUERYPOLICY-TEST-TS-a5d8de80
  - TEST-OBS-SRC-REMOTE-RUNTIMEMESSAGINGSCOPE-TEST-TS-e4055737
  - TEST-OBS-SRC-SERVICE-WORKER-TEST-TS-715224d5
  - TEST-OBS-SRC-SHARED-SIDEBAR-GITREQUESTLIFECYCLE-TEST-TS-6975b120
  - TEST-OBS-SRC-SHARED-SIDEBAR-SIDEBARREQUESTLIFECYCLE-TEST-TS-1c627569
---

# service-worker.ts

Remote PWA version changes invalidate only versioned application caches. They never request deletion of browser credentials, device identity, controller trust keys, session state, or other user data; LAN and Cloud authorization therefore survive refresh and asset upgrades.

## CHG-090 映射处置 — 测试引用

旧测试已随 CHG-070 源链迁出。保留原始测试映射及 Git 归档证据，移除现役失效引用。其余原有测试目标保留，不按名称猜测替代覆盖。

原始 test_targets

```json
[
  "packages/remote/src/shared/cloud/__cloudE2eHarness.test.ts",
  "packages/remote/src/shared/cloud/apiClient.refresh.test.ts",
  "packages/remote/src/shared/cloud/apiClient.test.ts",
  "packages/remote/src/shared/cloud/auth.test.ts",
  "packages/remote/src/shared/cloud/cloudHostBridge.test.ts",
  "packages/remote/src/shared/cloud/cloudHostPaneSource.test.ts",
  "packages/remote/src/shared/cloud/controllerCloudProvider.test.ts",
  "packages/remote/src/shared/cloud/controllerIdentity.test.ts",
  "packages/remote/src/shared/cloud/controllerInstanceId.test.ts",
  "packages/remote/src/shared/cloud/deviceTrust.test.ts",
  "packages/remote/src/shared/cloud/e2ee.test.ts",
  "packages/remote/src/shared/cloud/faultInjection.test.ts",
  "packages/remote/src/shared/cloud/keyBinding.test.ts",
  "packages/remote/src/shared/cloud/priorityFrameQueue.test.ts",
  "packages/remote/src/shared/cloud/remoteAllowlist.test.ts",
  "packages/remote/src/shared/cloud/ridgeCloudProvider.test.ts",
  "packages/remote/src/shared/cloud/signaling/conformance.test.ts",
  "packages/remote/src/shared/cloud/signaling/drift.test.ts",
  "packages/remote/src/shared/cloud/weakNetLab.test.ts",
  "packages/remote/src/shared/cloud/workspaceScope.test.ts",
  "packages/remote/src/shared/hosts/foreignPaneStatus.test.ts",
  "packages/remote/src/shared/hosts/liveBackpressure.test.ts",
  "packages/remote/src/shared/hosts/livePumpPolicy.test.ts",
  "packages/remote/src/shared/hosts/outboundLifecycle.test.ts",
  "packages/remote/src/shared/hosts/outboundReconnect.test.ts",
  "packages/remote/src/shared/reconnectPolicy.test.ts",
  "packages/remote/src/shared/teammate/hitlAuditRemote.test.ts",
  "packages/remote/src/shared/terminal/clipboardImage.test.ts",
  "packages/remote/src/shared/terminal/dropPaste.test.ts",
  "packages/remote/src/shared/terminal/fontDataService.test.ts",
  "packages/remote/src/shared/terminal/fontStack.test.ts",
  "packages/remote/src/shared/terminal/hostRemountPolicy.test.ts",
  "packages/remote/src/shared/terminal/imeAnchor.test.ts",
  "packages/remote/src/shared/terminal/imeDelta.test.ts",
  "packages/remote/src/shared/terminal/initialPaneFit.test.ts",
  "packages/remote/src/shared/terminal/linkAffordance.test.ts",
  "packages/remote/src/shared/terminal/linkOpenHost.test.ts",
  "packages/remote/src/shared/terminal/linkSpans.test.ts",
  "packages/remote/src/shared/terminal/manager.attach.test.ts",
  "packages/remote/src/shared/terminal/manager.test.ts",
  "packages/remote/src/shared/terminal/mobileCopy.test.ts",
  "packages/remote/src/shared/terminal/mobileTouchScroll.test.ts",
  "packages/remote/src/shared/terminal/mouseForwardPolicy.test.ts",
  "packages/remote/src/shared/terminal/paneDockResolve.test.ts",
  "packages/remote/src/shared/terminal/paneGeometry.test.ts",
  "packages/remote/src/shared/terminal/paneInputGate.test.ts",
  "packages/remote/src/shared/terminal/paneOrigin.test.ts",
  "packages/remote/src/shared/terminal/paneShell.test.ts",
  "packages/remote/src/shared/terminal/ptyBridge.test.ts",
  "packages/remote/src/shared/terminal/sentenceBuffer.test.ts",
  "packages/remote/src/shared/terminal/shellInputSnapshot.test.ts",
  "packages/remote/src/shared/terminal/terminalFeedPolicy.test.ts",
  "packages/remote/src/shared/terminal/terminalFocus.test.ts",
  "packages/remote/src/shared/terminal/terminalMemoryPolicy.test.ts",
  "packages/remote/src/shared/terminal/themeBridge.test.ts",
  "packages/remote/src/shared/terminal/tuiGate.test.ts",
  "packages/remote/src/shared/transport/capabilityContract.test.ts",
  "packages/remote/src/shared/transport/cloudChunk.test.ts",
  "packages/remote/src/shared/transport/cloudMux.test.ts",
  "packages/remote/src/shared/transport/cloudWebrtcAdapter.test.ts",
  "packages/remote/src/shared/transport/conformance.test.ts",
  "packages/remote/src/shared/transport/lanWsAdapter.test.ts",
  "packages/remote/src/shared/transport/matrixParity.test.ts",
  "packages/remote/src/shared/transport/paneRpcScheduler.test.ts",
  "packages/remote/src/shared/transport/protocolAdmission.test.ts",
  "packages/remote/src/shared/transport/protocolAdmissionProduct.test.ts",
  "packages/remote/src/shared/transport/random.test.ts",
  "packages/remote/src/shared/transport/remoteInvokeAdmit.test.ts",
  "packages/remote/src/shared/transport/remotePerfTrace.test.ts",
  "packages/remote/src/shared/transport/rpcClient.test.ts",
  "packages/remote/src/shared/transport/unknownText.test.ts",
  "packages/remote/src/shared/transport/wsRemote.behavior.test.ts",
  "packages/remote/src/shared/transport/wsRemotePending.test.ts",
  "packages/remote/src/shared/transport/wsRemoteRpcScheduler.test.ts",
  "packages/remote/src/shared/transport/wsRemoteUrl.test.ts",
  "src-tauri/tests/win_manifest_boot.rs",
  "src/lib/actions/hostSessionDrag.test.ts",
  "src/lib/actions/overlayScroll.test.ts",
  "src/lib/actions/paneDockDrag.test.ts",
  "src/lib/components/customTheme.test.ts",
  "src/lib/components/explorerPaste.test.ts",
  "src/lib/components/GitGraph.test.ts",
  "src/lib/components/inputBufferTracker.test.ts",
  "src/lib/components/interactionContracts.test.ts",
  "src/lib/components/SettingsPanel.test.ts",
  "src/lib/components/SidebarLazyMount.test.ts",
  "src/lib/components/SplitContainer.test.ts",
  "src/lib/hosts/compositionHarness.test.ts",
  "src/lib/hosts/foreignHistorySession.test.ts",
  "src/lib/hosts/hostConnectFlow.test.ts",
  "src/lib/hosts/hostControlSurface.test.ts",
  "src/lib/hosts/hostForest.test.ts",
  "src/lib/hosts/hostSessionIsolation.test.ts",
  "src/lib/hosts/remotePaneBindings.test.ts",
  "src/lib/lsp/lspClient.test.ts",
  "src/lib/monaco/ridgeTheme.test.ts",
  "src/lib/pure-logic-coverage.test.ts",
  "src/lib/remote/cloud/cloudControllerBoot.integration.test.ts",
  "src/lib/remote/cloud/cloudControllerBoot.test.ts",
  "src/lib/remote/cloud/cloudHostStore.test.ts",
  "src/lib/remote/cloud/cloudHostTopologyLink.test.ts",
  "src/lib/remote/cloud/sharedWorkspaceProjection.behavior.test.ts",
  "src/lib/remote/cloud/sharedWorkspaceProjection.test.ts",
  "src/lib/remote/remoteBootMode.test.ts",
  "src/lib/remote/totpIdentitySync.test.ts",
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
  "src/lib/stores/themes.test.ts",
  "src/lib/teammate/agentCommuneModel.test.ts",
  "src/lib/teammate/agentPaneHighlightSync.test.ts",
  "src/lib/teammate/hitlAuditFilter.test.ts",
  "src/lib/teammate/hitlAuditPanel.test.ts",
  "src/lib/teammate/layoutEvent.test.ts",
  "src/lib/teammate/memberTasks.test.ts",
  "src/lib/teammate/orchControlPlane.test.ts",
  "src/lib/teammate/teammateGroups.test.ts",
  "src/lib/teammate/teammateModel.test.ts",
  "src/lib/teammate/workspaceMemory.test.ts",
  "src/lib/terminal/desktopPaneResize.test.ts",
  "src/lib/terminal/hostPorts.test.ts",
  "src/lib/terminal/paneSizeSync.test.ts",
  "src/lib/terminal/ptyRuntimeSnapshot.test.ts",
  "src/lib/terminal/ptyWriteQueue.test.ts",
  "src/lib/terminal/refreshEntrypoints.test.ts",
  "src/lib/terminal/rendererBackend.test.ts",
  "src/lib/transport/tauri.test.ts",
  "src/lib/transport/tauriShim/bridge.test.ts",
  "src/lib/transport/tauriShim/compatibility.test.ts",
  "src/lib/transport/tauriShim/opener.test.ts",
  "src/lib/transport/tauriShim/window.test.ts",
  "src/lib/transport/ws.test.ts",
  "src/lib/utils/anchorRect.test.ts",
  "src/lib/utils/ansi.test.ts",
  "src/lib/utils/linkResolver.test.ts",
  "src/lib/utils/linkTrust.test.ts",
  "src/lib/utils/markdown.test.ts",
  "src/lib/utils/path.test.ts",
  "src/lib/utils/pathToken.test.ts",
  "src/lib/utils/pLimit.test.ts",
  "src/lib/utils/repeatedError.test.ts",
  "src/lib/utils/resizeThrottle.test.ts",
  "src/lib/utils/withTimeout.test.ts",
  "src/remote/BottomTabBar.test.ts",
  "src/remote/lib/clipboard.test.ts",
  "src/remote/lib/cloudRemote.test.ts",
  "src/remote/lib/generationGuard.test.ts",
  "src/remote/lib/keyboardOffset.test.ts",
  "src/remote/lib/listenerCleanup.test.ts",
  "src/remote/lib/paneFeedScheduler.test.ts",
  "src/remote/lib/paneLifecycle.test.ts",
  "src/remote/lib/paneSwitchBuffer.test.ts",
  "src/remote/lib/remoteGitActions.test.ts",
  "src/remote/lib/RemoteGitPanel.test.ts",
  "src/remote/lib/remoteQueries.test.ts",
  "src/remote/lib/RemoteSidebar.test.ts",
  "src/remote/lib/scrollbackWorker.test.ts",
  "src/remote/lib/sidebarProvider.test.ts",
  "src/remote/lib/SidebarTeamRoster.test.ts",
  "src/remote/lib/teamRosterScope.test.ts",
  "src/remote/lib/TerminalCanvas.test.ts",
  "src/remote/lib/theme.test.ts",
  "src/remote/lib/treeState.test.ts",
  "src/remote/lib/WorkspaceTree.test.ts",
  "src/remote/main.test.ts",
  "src/remote/MainApp.test.ts",
  "src/remote/pwaInstallScope.test.ts",
  "src/remote/queryPolicy.test.ts",
  "src/remote/runtimeMessagingScope.test.ts",
  "src/service-worker.test.ts",
  "src/shared/sidebar/gitRequestLifecycle.test.ts",
  "src/shared/sidebar/sidebarRequestLifecycle.test.ts"
]
```

`src/lib/remote/cloud/cloudHostTopologyLink.test.ts` → `docs/archive/CHG-070/frontend-cloud-topology/cloudHostTopologyLink.test.ts`

`src/lib/stores/hostReconnect.test.ts` → `docs/archive/CHG-070/hostReconnect.test.ts`

`src/lib/stores/hostReconnectProduct.test.ts` → `docs/archive/CHG-070/hostReconnectProduct.test.ts`

`src/lib/stores/hostsOutbound.test.ts` → `docs/archive/CHG-070/hostsOutbound.test.ts`

`src/lib/stores/hostsOutboundProduct.test.ts` → `docs/archive/CHG-070/hostsOutboundProduct.test.ts`

`src/lib/teammate/layoutEvent.test.ts` → `docs/archive/CHG-070/frontend-runtime-events/layoutEvent.test.ts`

`src/lib/terminal/ptyRuntimeSnapshot.test.ts` → `docs/archive/CHG-090/source/src/lib/terminal/ptyRuntimeSnapshot.test.ts`


## Remote 缓存与启动带宽

Service Worker 安装只预缓存既定最小壳层。激活不得主动拉取其余懒加载 JS、编辑器及字体资源；它们在实际使用时按不可变资源规则缓存，故未访问功能不会争抢信令、鉴权、终端启动和首屏带宽。API、设备鉴权、控制端点与发布指纹必须绕过 Service Worker 缓存，直接请求网络；离线失败不能回吐陈旧权限或连接状态。既有应用壳离线回退、版本化静态缓存和控制端身份保留继续有效。

验收：激活时不发起壳层之外的缓存下载；带查询参数的 API 与发布指纹请求不进入 respondWith/cache 路径；首次实际读取不可变资源后仍缓存并可离线命中。以 service-worker.test.ts 的生命周期事件与 fetch 行为验证，不以生成文件存在代替验收。
