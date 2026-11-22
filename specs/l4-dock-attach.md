---
id: L4-DOCK-ATTACH
level: L4
title: 接入流程与 Dock 落区选择
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/hosts_panel.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/multi_host.rs
test_targets:
  - packages/ridge-gui/tests/multi_host.rs
acceptance_checks:
  - id: dock_attach
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - multi_host
      - --
      - --test-threads=1
    description: 落区模型/接入流纯测 + 既有注册表真回路
---

接入流程与 Dock 落区选择（R4，旧 DockRegionPicker/HostsPanel 接入流复刻）：会话 [接入] 不再直连——进入落区选择态（居中四向拾取器：左/右/上/下，取消可退），选定后 (a) 走 attach_domain_remote_host_session 真挂接、(b) 以 move_pane 语义在聚焦 pane 该向侧分出落位 pane（复用 dock 拖放几何），(c) toast 回执。落区模型（四向映射分栏轴/侧）纯测。会话拖拽直落区（ghost 拖到拾取器）并入同流。暂缓（如实）：接入进度浮层（upsert 即时，真传输进度待 R6）、共享工作区面、pane 头来源徽记（待 R5 一并）。验收=dock_attach。affects 按 CHG-070 先例于 apply 后补登记。
