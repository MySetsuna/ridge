---
id: L4-TERM-PANEL-INPUT
level: L4
title: 终端纵向闭环二段：键盘/IME 输入闭环、光标与滚动进 egui 终端面板
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/input.rs
  - packages/ridge-gui/tests/terminal_input.rs
  - packages/ridge-term/src/input.rs
  - packages/ridge-term/src/input_sequence.rs
test_targets:
  - packages/ridge-gui/tests/terminal_input.rs
acceptance_checks:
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
    description: egui 键盘事件经 ridge-term 输入编码→HostLink stdin→真 PTY
      执行→输出回流，断言回显与命令结果；IME preedit 本地、commit 单次、输入归属唯一 pane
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
    description: VISIBLE_FRAME 回归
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
    description: Host 连接回归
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

egui 终端面板输入闭环：键盘/功能键/修饰键经 ridge-term 输入编码（input/input_sequence 既有算法）产生 PTY 字节流，经 HostLink WriteStdin 保序送入唯一活动 pane；输入归属明确，切 pane 清旧 pending input 与 IME anchor。IME preedit 本地呈现、commit 单次入流（目标 §四/§五）。光标呈现（含焦点态）与鼠标滚轮滚动（scrollback 偏移 + ScrollOp 快路径）进面板；0 尺寸/空 pane 不发流。验收：terminal-input 端到端（键盘→编码→真 PTY→回流断言、IME 单次 commit、pane 归属互斥），visible-frame/host-connection/gui-entry-build 回归与 lint/typecheck。选区、触摸、移动端模式互斥与历史 overlay 明细另立子节点，未验收不计对等。
