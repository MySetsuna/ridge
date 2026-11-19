---
id: L4-GUI-SEARCH
level: L4
title: scrollback 搜索入 egui 终端面板：查找/计数/跳转/高亮
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/search_bar.rs
  - packages/ridge-gui/tests/search_highlight.rs
test_targets:
  - packages/ridge-gui/tests/search_highlight.rs
acceptance_checks:
  - id: search-highlight
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - search_highlight
      - --
      - --test-threads=1
    description: 真 scrollback 文本：查询计数精确、next/prev 环绕遍历、跳转偏移把命中带进视口、活动命中映射为选区高亮、清空复位
  - id: settings-store
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - settings_store
      - --
      - --test-threads=1
    description: 设置回归
  - id: git-panel
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - git_panel
      - --
      - --test-threads=1
    description: Git 回归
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
    description: 工作区回归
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

egui 终端面板 scrollback 搜索：查询框驱动 ridge-term 既有 SearchState（大小写敏感可选），精确命中计数与 next/prev 环绕遍历；跳转经 desired_scroll_offset_for 把命中带进视口；活动命中经 match_to_viewport_range 映射为既有选区 overlay 高亮；清空即复位视图。搜索归属聚焦 pane，切 pane 清查询（输入归属规则 §四）。替换（编辑器侧）另属编辑器节点。验收=search-highlight 与九回归 + lint/typecheck。
