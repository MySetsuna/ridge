---
id: L4-LAYOUT-REPLICATION
level: L4
title: 布局复刻：工作区标签/侧栏与 pane 头
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/workspace_manager.rs
  - packages/ridge-gui/src/workspace_tabs.rs
  - packages/ridge-gui/src/workspace_sidebar.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/workspace_manager.rs
test_targets:
  - packages/ridge-gui/tests/workspace_manager.rs
acceptance_checks:
  - id: workspace-manager
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - workspace_manager
      - --
      - --test-threads=1
    description: 多工作区隔离与标签操作回归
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
    description: 分栏比例几何回归
---

WorkspaceManager 多工作区模型（每区独立 pane 树/焦点）+ 标签栏/侧栏视图 + pane 头铬饰；dock 拖拽与徽记数据源后轮接。
