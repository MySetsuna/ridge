---
id: L4-GUI-EDITOR
level: L4
title: 编辑器切片一入 egui：打开/编辑/脏追踪/条件保存
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/editor.rs
  - packages/ridge-gui/tests/editor_roundtrip.rs
test_targets:
  - packages/ridge-gui/tests/editor_roundtrip.rs
acceptance_checks:
  - id: editor-roundtrip
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - editor_roundtrip
      - --
      - --test-threads=1
    description: 真 Kernel fs 面：打开读文+SHA 基线、编辑保存落盘、外部并发修改触发 FILE_CONFLICT
      显式报错不吞、二进制识别拒绝编辑、保存走 write_file_if_unchanged 条件语义
  - id: markdown-view
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - markdown_view
      - --
      - --test-threads=1
    description: Markdown 回归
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
    description: 搜索回归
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

egui 编辑器切片一：文件打开（read_file_for_editor，5MB 上限+二进制识别拒编）、多行编辑、脏追踪、条件保存（write_file_if_unchanged：以读取内容 SHA-256 为前置，外部并发修改显式 FILE_CONFLICT 报错不吞不覆盖）。读写经命令封套走 Kernel fs 面（与 CLI/Remote 同链路），取数/保存一次性后台线程零 GUI 阻塞。语法高亮、编辑器内搜索替换、Diff 联动、多标签与 Monaco 级编辑能力另立子节点，未验收不计对等。验收=editor-roundtrip 与十回归 + lint/typecheck。
