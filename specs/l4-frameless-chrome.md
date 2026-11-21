---
id: L4-FRAMELESS-CHROME
level: L4
title: 无头窗自定义 header 与右键菜单
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/titlebar.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/workspace_tabs.rs
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/main.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/titlebar.rs
  - packages/ridge-gui/src/workspace_manager.rs
  - packages/ridge-gui/src/workspace_sidebar.rs
test_targets:
  - packages/ridge-gui/tests/titlebar.rs
acceptance_checks:
  - id: titlebar
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - titlebar
      - --
      - --test-threads=1
    description: 窗控映射与菜单项纯函数回归
---

decorations(false)+自定义 titlebar（拖拽/窗控/标签同居）；pane/资源器/标签右键菜单走既有动作通路。
