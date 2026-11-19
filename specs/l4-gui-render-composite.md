---
id: L4-GUI-RENDER-COMPOSITE
level: L4
title: SurfaceHost 合流：单 GpuContext/单帧面多 pane 合成 + 性能快照
status: DRAFT
lifecycle: PLANNED
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-term/src/render/webgpu.rs
  - packages/ridge-term/src/render/surface_host.rs
  - packages/ridge-term/src/render/gpu_context.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/term_host.rs
  - packages/ridge-gui/tests/render_composite.rs
test_targets:
  - packages/ridge-gui/tests/render_composite.rs
acceptance_checks:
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
    description: 单 GpuContext/单 SurfaceHost 承载双 pane：两真 PTY 标记分别上屏于各自 viewport
      偏移（像素读回定位断言），共享上下文构造计数=1，帧时间快照记录有界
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
    description: web 目标回归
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
    description: wasm 双目标回归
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

多 pane 渲染合流（目标 §三/§四，灭 R2）：单一 GpuContext + 单一 SurfaceHost 离屏帧面承载多 pane——各 pane 独立 WebGpuPaneBackend/FrameMetrics/viewport 偏移（既有 set_viewport_offset 路径），每帧单 begin_frame 合成一次 end_frame（一张 egui 图像出帧）；per-pane uniform/instance 独立、atlas 共享、淘汰保在途引用。会话内性能快照：N pane 合成帧时间/上下文构造计数记录（大基线矩阵另属性能轮）。验收=render-composite（双真 PTY 标记分别像素定位于各自偏移 + 上下文计数=1 + 帧时有界）与十九回归 + wasm 回归 + lint/typecheck。
