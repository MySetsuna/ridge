---
id: L4-TERM-CAPABILITY-RECOVERY
level: L4
title: 终端能力找回（甄别复刻）
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/input.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/term_events.rs
  - packages/ridge-term/src/selection.rs
  - packages/ridge-term/tests/protocol_smoke.rs
test_targets:
  - packages/ridge-gui/tests/term_events.rs
acceptance_checks:
  - id: term_events
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - term_events
      - --
      - --test-threads=1
    description: 事件路由/粘贴门控/选词/alt 滚动/模式复位纯测（含 CJK）
---

终端能力找回（用户指：ridge-term 协议/渲染/鼠标键盘能力不可丢；甄别复刻——原版非最佳处取正解，多语言环境专项验证）：(1) KernelEvent 路由——TitleChanged/IconNameChanged/CwdChanged/Bell 事件此前被 GUI 全部丢弃，现接通：OSC 标题入 pane 头（title-proc/title-sep/title-cwd 三色键终于接线）、OSC 7 cwd 归一（file:// 主机剥离、/C:/→C:/、CJK 路径保真——原版注明归一在 JS 层，现于 GUI 正解实现并测）、Bell=面板闪烁提示。(2) bracketed paste 门控——原版硬编码 wrap_paste(true) 系 bug，按 modes.bracketed_paste 真值门控。(3) 选词/选行/全选——采用核内 Selection（CJK 分词在核），双击=选词、三击=选行、菜单全选；甄别不复刻旧 Ctrl+A 抢占（终端语义下 Ctrl+A 归 PTY，全选走菜单）。(4) alt-screen 滚轮——未认领时按 xterm 惯例发方向键（alternate scroll 语义）；已认领走鼠标上报。(5) TUI 复位——Ctrl+Shift+R 向终端内核喂模式复位序列（仅清本地模式态，无 PTY 写入），救 TUI 崩溃后的输入。(6) pane 头右键增 Copy/Select All/Clear（clear_terminal_preserving_prompt）；Shift+PageUp/Down 翻页回卷。甄别不复刻：菜单快捷键标注未实装（旧版仅展示）、webview IME 补丁（egui 原生 IME）、OSC52（原版亦未接，安全面另行设计）。验收=term_events（事件/粘贴/选词/滚动/复位纯测，CJK 用例齐）。affects 按 CHG-070 先例于 apply 后补登记。
