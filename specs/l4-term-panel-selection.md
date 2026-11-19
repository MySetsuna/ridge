---
id: L4-TERM-PANEL-SELECTION
level: L4
title: 终端纵向闭环三段：选区/复制与历史 overlay 进 egui 终端面板
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/selection.rs
  - packages/ridge-gui/tests/selection_roundtrip.rs
  - packages/ridge-term/src/selection.rs
test_targets:
  - packages/ridge-gui/tests/selection_roundtrip.rs
acceptance_checks:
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
    description: 鼠标拖选→ridge-term 选区 Range→渲染 overlay→文本复制回流断言；历史 overlay 滚动视图呈现既有
      scrollback 内容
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
    description: 输入闭环回归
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
    description: VISIBLE_FRAME 回归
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
    description: Host 连接回归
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

egui 终端面板选区与历史视图：鼠标拖选映射单元格坐标为 ridge-term 既有选区 Range，渲染 selection overlay（既有合成路径），文本提取复制经 egui 剪贴板回流；滚轮历史视图呈现既有 scrollback 语义行（HistoryOverlay 路径，hit-testing 留 Kernel）。移动滚回底部即恢复实时流。选区与鼠标模式互斥之移动端细则另立子节点。验收：selection-roundtrip（拖选→Range→overlay→复制文本断言 + 历史视图内容断言）与四回归 + lint/typecheck。
