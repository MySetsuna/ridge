---
id: L4-WEB-WASM-ENTRY
level: L4
title: Web/PWA 入口骨架：wasm32 双目标贯通、WebRunner 胶水、manifest/SW 占位
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-client/Cargo.toml
  - packages/ridge-gui/src/diff_view.rs
  - packages/ridge-term/src/render/gpu_context.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/main.rs
  - packages/ridge-gui/src/web.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/commune_panel.rs
  - packages/ridge-gui/src/editor.rs
  - packages/ridge-gui/web/index.html
  - packages/ridge-gui/web/manifest.webmanifest
  - packages/ridge-gui/web/sw.js
  - packages/ridge-client/src/lib.rs
  - packages/ridge-client/src/probe.rs
  - packages/ridge-client/src/host_link.rs
  - packages/ridge-gui/tests/web_target.rs
test_targets:
  - packages/ridge-gui/tests/web_target.rs
acceptance_checks:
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
    description: wasm32 目标全量编译贯通（ridge-client/ridge-gui 双目标、原生专属面按目标门控）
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
    description: manifest/SW/入口占位同一绑定断言 + 门控结构断言（原生探针不入 wasm）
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
    description: 原生入口编译回归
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

Web/PWA 入口骨架（目标 §二/§五）：wasm32-unknown-unknown 双目标贯通——ridge-gui 增 cdylib 出口与 wasm_bindgen 启动胶水（eframe WebRunner），原生专属面（Kernel fs/roster 服务、进程内探针、线程取数）按目标门控并在 web 构建显式降级为不可用提示（不 mock 成可用）；HostLink 增 disconnected 构造供 web 入口诚实呈现未接通态，web 传输（fetch/WS）与真连接下一切片。PWA 壳：index.html/manifest.webmanifest/sw.js 同一 manifest 绑定占位（打包/版本绑定验证随 bundle 轮）。验收=web-target-build（wasm 全量编译）+ web-target（绑定/门控断言）与十七回归 + lint/typecheck。
