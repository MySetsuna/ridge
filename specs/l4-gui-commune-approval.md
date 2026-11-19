---
id: L4-GUI-COMMUNE-APPROVAL
level: L4
title: Commune 任务/审批交互面：HITL 决策/执行拒绝/编排健康入 egui
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/commune_panel.rs
  - packages/ridge-gui/tests/acceptance_matrix.rs
  - packages/ridge-gui/tests/commune_approval.rs
test_targets:
  - packages/ridge-gui/tests/commune_approval.rs
acceptance_checks:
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
    description: 真 Kernel commune 面：HITL 开关往返、决策列表显式空态、执行拒绝登记/列表/驱逐往返、编排健康读取，全部经命令封套
      commune::dispatch 同链路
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

Commune 任务/审批交互面切片一（只迁不增，CHG-070 语义源）：HITL 审批决策列表（list_hitl_decisions，显式空态）+ HITL 开关（get/set_hitl_enabled）+ 执行拒绝登记/列表/驱逐（report/list_execution_rejections_local/dismiss）+ 编排健康（get_orchestration_health）——全部经命令封套 commune::dispatch 与 CLI/Remote 同链路，后台线程取数零 GUI 阻塞。任务派发/编组/历史/A2A 交互后续切片。验收=commune-approval（真 Kernel 往返断言）与二十回归 + 构建 + lint/typecheck。
