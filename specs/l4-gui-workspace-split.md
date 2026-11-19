---
id: L4-GUI-WORKSPACE-SPLIT
level: L4
title: 工作区/分屏壳入 egui：split 布局、多 pane、输入归属与生命周期
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/workspace.rs
  - packages/ridge-gui/tests/workspace_layout.rs
  - packages/ridge-client/src/events.rs
  - packages/ridge-client/src/host_link.rs
test_targets:
  - packages/ridge-gui/tests/workspace_layout.rs
acceptance_checks:
  - id: workspace-layout
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - workspace_layout
      - --
      - --test-threads=1
    description: split 树布局/拖拽/聚焦数学断言 + 双真 pane 生命周期（spawn/close）与 rapid A→B→A
      输入归属互斥、切 pane 清 pending/IME
  - id: selection-roundtrip
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - selection_roundtrip
      - --
      - --test-threads=1
    description: 选区回归
  - id: terminal-input
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - terminal_input
      - --
      - --test-threads=1
    description: 输入回归
  - id: visible-frame
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - visible_frame
      - --
      - --test-threads=1
    description: 渲染回归
  - id: host-connection
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-client
      - --test
      - host_connection
      - --
      - --test-threads=1
    description: Host 回归
  - id: gui-entry-build
    command:
      - cargo
      - +stable
      - build
      - --locked
      - -p
      - ridge-gui
    description: 入口编译回归
  - id: lint
    command:
      - npm
      - run
      - lint
    description: 仓库 lint
  - id: typecheck
    command:
      - npm
      - run
      - typecheck
    description: 仓库类型检查
---

egui 工作区壳：split 树（水平/垂直分割、可拖拽分隔条、比例持久于会话内）管理多终端 pane；每 pane 一 TermView（真 PTY pane，PaneKey 归属），聚焦 pane 唯一持有键盘/IME 输入流，rapid A→B→A 切换清旧 pending input、订阅回调与 IME anchor（目标 §四）。pane 生命周期：新建经 create_independent_terminal 真链路，关闭走 HostCommand::DestroyPane（Kernel 真销毁，detach 语义不变——UI 关闭仍不毁会话）。HostLink 命令面补 DestroyPane 保序派发。验收=workspace-layout（布局数学 + 双真 pane 生命周期 + rapid A→B→A 归属互斥）与五回归 + lint/typecheck。移动端滑动/模式互斥、布局持久化 schema、多宿主合流（共享 SurfaceHost 优化）另立子节点。
