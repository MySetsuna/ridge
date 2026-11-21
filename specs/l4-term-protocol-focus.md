---
id: L4-TERM-PROTOCOL-FOCUS
level: L4
title: 终端输入协议对等与 pane 焦点管理
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/input.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/workspace.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/input_protocol.rs
  - packages/ridge-gui/tests/shape_glyph.rs
  - Cargo.toml
  - Cargo.lock
test_targets:
  - packages/ridge-gui/tests/input_protocol.rs
  - packages/ridge-gui/tests/shape_glyph.rs
acceptance_checks:
  - id: input_protocol
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - input_protocol
      - --
      - --test-threads=1
    description: 鼠标上报/焦点事件/焦面遍历纯模型回归
  - id: shape_glyph
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - shape_glyph
      - --
      - --test-threads=1
    description: 多字号字形整形回归（盒线连续/大字号不裁切）
---

终端输入协议对等与 pane 焦点管理（用户实测缺口补强）：(1) 鼠标上报——接核内 encode_mouse（SGR/urxvt/UTF8/X10 全模态），指针按/放/拖/滚按 Modes（?9/?1000/?1002/?1003）路由至光标下 pane 的 PTY（独立于键盘焦点流），未认领时保留本地选择/历史滚动（既有语义）；单元格坐标换算复用 selection::cell_at。(2) 焦点事件——?1004 认领时 pane 焦点切换发 \x1b[O/\x1b[I、窗口失/得焦向聚焦 pane 发之（核内 modes.mouse_focus 契约注释对齐）。(3) pane 焦点管理——Ctrl+Shift+方向键几何邻接遍历（workspace.rs 纯 neighbor 函数）、双击 pane 头 zoom/还原（单视图最大化，布局快照保全）、焦点环比照。(4) 形状回归——多字号（8/14/20/32×dpr）盒线与 CJK 字形连续性/不裁切断言（钉住字号缩放后的整形与图集槽容量边界）。验收=input_protocol+shape_glyph。affects 按 CHG-070 先例于 apply 后补登记。
