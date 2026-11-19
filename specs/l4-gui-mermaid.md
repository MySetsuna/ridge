---
id: L4-GUI-MERMAID
level: L4
title: Mermaid 子集渲染入 egui：flowchart 解析/分层布局/画线渲染
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/markdown_view.rs
  - packages/ridge-gui/src/mermaid_view.rs
  - packages/ridge-gui/tests/mermaid_view.rs
test_targets:
  - packages/ridge-gui/tests/mermaid_view.rs
acceptance_checks:
  - id: mermaid-view
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - mermaid_view
      - --
      - --test-threads=1
    description: flowchart 子集解析精确断言（方向/节点标签/边/边标签/多父层层数）+ 分层布局无重叠断言 + egui 画线渲染
      smoke；不支持语法显式降级为代码块+说明（不冒充渲染）
  - id: commune-approval
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - commune_approval
      - --
      - --test-threads=1
    description: 审批回归
  - id: perf-baseline
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - perf_baseline
      - --
      - --test-threads=1
      - --nocapture
    description: 性能回归
  - id: render-composite
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - render_composite
      - --
      - --test-threads=1
    description: 合流回归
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
  - id: web-target
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - web_target
      - --
      - --test-threads=1
    description: web 回归
  - id: commune-panel
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - commune_panel
      - --
      - --test-threads=1
    description: Commune 回归
  - id: editor-tabs
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - editor_tabs
      - --
      - --test-threads=1
    description: 标签回归
  - id: editor-replace
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - editor_replace
      - --
      - --test-threads=1
    description: 高亮/替换回归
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
  - id: acceptance-matrix
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - acceptance_matrix
      - --
      - --test-threads=1
    description: 验收矩阵回归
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
    description: Diff 回归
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
  - id: web-target-build
    command:
      - cargo
      - +stable
      - build
      - --locked
      - -p
      - ridge-gui
      - --target
      - wasm32-unknown-unknown
    description: wasm 回归
  - id: gui-entry-build
    command:
      - cargo
      - +stable
      - build
      - --locked
      - -p
      - ridge-gui
    description: 原生构建回归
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

Mermaid 子集真渲染（目标 §五 Markdown/Mermaid，非 mock）：flowchart 子集（graph TD/TB/LR/RL、节点 A[label]、边 A-->B / A---B / A-.->B、边标签 |text|、subgraph 块）解析为图模型→BFS 分层布局（层内不重叠、同层等距）→egui painter 真画线（圆角节点框+标签+箭头/虚线/边标签）。markdown_view 集成：```mermaid 围栏块改渲染图；不支持语法显式降级为代码块+说明文字（如实标注，不冒充渲染）。sequence/类图等其他图种、样式主题另立子节点。验收=mermaid-view（解析/布局精确断言+渲染 smoke+降级断言）与二十一回归 + 构建 + lint/typecheck。
