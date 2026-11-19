---
id: L4-GUI-DIFF
level: L4
title: Diff 视图切片一入 egui：逐文件 hunk 行级对比渲染
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/diff_view.rs
  - packages/ridge-gui/tests/diff_view.rs
test_targets:
  - packages/ridge-gui/tests/diff_view.rs
acceptance_checks:
  - id: diff-view
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - diff_view
      - --
      - --test-threads=1
    description: 真 git fixture 仓已知改动：经 Kernel 取逐文件统一 diff，解析
      hunk/±行精确断言（内容逐字节），staged/工作树两态，行级渲染 smoke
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
    description: 编辑器回归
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

egui Diff 视图切片一：经 read_domain_git_diff_file（Kernel git 读面，staged/工作树两态）取逐文件统一 diff，客户端解析为 hunk/行级模型（+/-/上下文，逐字节保留），行级着色渲染；文件清单取自 git status 之 changes/staged。取数后台线程零 GUI 阻塞。行内细粒度对比、语法高亮联动、提交历史/多文件并排、编辑器内替换与 Monaco 级能力另立子节点，未验收不计对等。验收=diff-view（真仓已知改动断言）与十一回归 + lint/typecheck。
