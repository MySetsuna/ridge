---
id: L4-WEB-ASSEMBLY
level: L4
title: Web 装配轮：wasm-pack 装配、浏览器实测闭环、LinkPort 三链路统一
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-client/Cargo.toml
  - packages/ridge-gui/src/web.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-client/src/lib.rs
  - packages/ridge-client/src/transport.rs
  - packages/ridge-gui/web/index.html
  - scripts/web-smoke.mjs
  - packages/ridge-gui/tests/web_target.rs
test_targets:
  - packages/ridge-client/tests/transport_coop.rs
  - packages/ridge-gui/tests/web_target.rs
acceptance_checks:
  - id: web-smoke
    command:
      - node
      - scripts/web-smoke.mjs
    description: 浏览器实测闭环：wasm-pack 装配→spawn 真 kernel→playwright Chromium 打开装配页→wasm
      内同步协作泵走完整双标记主机故事→断言 SMOKE PASS（真 fetch 适配+真 kernel）
  - id: transport-coop
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-client
      - --test
      - transport_coop
      - --
      - --test-threads=1
    description: 协作泵语义回归
  - id: acceptance-matrix2
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - acceptance_matrix2
      - --
      - --test-threads=1
    description: 矩阵二回归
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
    description: Mermaid 回归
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
    description: 矩阵一回归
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

Web 装配轮（远程 web 替换之完成段）：LinkPort 抽象统一三链路（线程 HostLink/协作泵/诚实断链），RidgeApp 单端口化；wasm-pack 装配 ridge-gui cdylib 为 web 包；playwright Chromium 实测闭环——spawn 真 kernel、静态服装配页、浏览器内 wasm 同步协作泵走完整主机故事（握手→spawn→标记命令→输出断言→销毁），fetch 适配×真 kernel 全链验证。PWA 版本绑定与离线壳细化随发布轮。验收=web-smoke（真浏览器实测）与二十五回归 + 构建 + lint/typecheck。
