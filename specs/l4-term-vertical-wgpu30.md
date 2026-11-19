---
id: L4-TERM-VERTICAL-WGPU30
level: L4
title: 终端纵向闭环：ridge-term 渲染栈 wgpu30 升级与 egui 呈现宿主
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-term/Cargo.toml
  - packages/ridge-term/src/presentation.rs
  - packages/ridge-term/src/render/mod.rs
  - packages/ridge-term/src/render/renderer.rs
  - packages/ridge-term/src/render/gpu_context.rs
  - packages/ridge-term/src/render/glyph_atlas.rs
  - packages/ridge-term/src/render/glyph_rasterizer.rs
  - packages/ridge-term/src/render/gpu_limits.rs
  - packages/ridge-term/src/render/backend.rs
  - packages/ridge-term/src/render/surface_host.rs
  - packages/ridge-term/src/render/wallpaper.rs
  - packages/ridge-term/src/render/webgpu.rs
  - packages/ridge-term/src/render/shaders/cell.wgsl
  - packages/ridge-term/src/render/shaders/wallpaper.wgsl
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/main.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/tests/visible_frame.rs
test_targets:
  - packages/ridge-gui/tests/visible_frame.rs
acceptance_checks:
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
    description: 真 PTY 输出经 VT 核心→RenderView→wgpu30
      单栈离屏渲染，像素读回证明标记字形上屏（VISIBLE_FRAME），并存 PNG 证据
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
    description: 既有 Host 连接回归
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

终端纵向闭环第一段：ridge-term 渲染栈 wgpu 23 明确升级至 wgpu 30（与 egui-wgpu 0.37 同栈，禁止 GPU 对象混用），保留 VT/grid/cursor/Unicode、Host snapshot/delta/history、RenderTerminal/RenderView、字体与 WGSL 算法（cell.wgsl/wallpaper.wgsl）语义不变；重构 GPU 宿主——每窗口/canvas 单一呈现宿主，native 侧直接使用 eframe 的 Device/Queue/目标格式（egui PaintCallback 内联绘制），禁止二次 configure/acquire/present，保留持久离屏纹理与 damage 策略，prepare/paint 分工，per-pane uniform/instance 独立，atlas 淘汰考虑在途引用。0 尺寸不非法 configure、不发 0 行 0 列；GPU 恢复不重建 PTY、不重复执行命令；catch_unwind 不作为 WASM abort 恢复保证。

验收：真 PTY（PTY_EXECUTION）输出经 ridge-term 解析进 Terminal，PresentationSource/RenderView 链路（CLIENT_MODEL）进入 wgpu30 管线离屏渲染，像素读回证明标记字形真实上屏（VISIBLE_FRAME，PNG 证据留存；scrollback/文本树不计入）。ridge-gui 终端面板消费同一 RenderView 路径，滚动/选择/IME/移动端与浏览器绑定（webgpu.rs wasm 面）后续分段迁移并如实标注未测。
