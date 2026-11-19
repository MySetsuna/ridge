---
id: L4-GUI-MARKDOWN
level: L4
title: Markdown 预览面板入 egui：真渲染管线（标题/样式/代码块/列表/链接）
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/markdown_view.rs
  - packages/ridge-gui/tests/markdown_view.rs
test_targets:
  - packages/ridge-gui/tests/markdown_view.rs
acceptance_checks:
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
    description: 真 pulldown-cmark 解析：标题层级/粗斜体/行内代码/围栏代码块（保语言标签与原字节）/有序无序列表嵌套/链接/引用块之
      AST 精确断言 + egui 渲染 smoke（构造即渲染无 panic）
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

egui Markdown 预览面板：pulldown-cmark 真解析为块级 AST（标题层级、粗斜体、行内代码、围栏代码块保语言标签与原文、有序/无序列表含嵌套、链接、引用块），egui 逐块真渲染（非 TextEdit/截图 mock，目标 §五）。预览随聚焦 pane 之工作目录/文件打开；文件监视与实时重载、表格/脚注/任务列表扩展、Mermaid 图渲染引擎迁移另立子节点（Mermaid 未迁移前如实标注，不计入对等）。验收=markdown-view（AST 精确断言+渲染 smoke）与九回归 + lint/typecheck。
