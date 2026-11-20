---
id: L4-TERMINAL-INITIALIZATION-RECOVERY
level: L4
title: 终端初始化失败可恢复且不重建运行进程
status: LOCKED
lifecycle: ACTIVE
parent: L3-TERMINAL-VISUAL-INPUT-REPAIR
code_targets:
  - packages/ridge-kernel/src/client.rs
  - packages/ridge-client/src/transport.rs
  - packages/ridge-client/tests/attach_recovery.rs
test_targets:
  - packages/ridge-kernel/src/client.rs
  - packages/ridge-client/tests/attach_recovery.rs
acceptance_checks:
  - id: font-deadline
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-kernel
      - --lib
      - font_manifest_can_finish_after_the_ordinary_command_read_deadline
    description: 字体清单读时限回归（真实 socket 超默认时限）
  - id: attach-recovery
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-client
      - --test
      - attach_recovery
      - --
      - --test-threads=1
    description: 有界附着重试回归（flaky attach 三败一成/全败）
---

只读 load_terminal_font_faces 使用 35 秒有限读时限，普通命令维持默认。传输层 create 成功后 attach 有界重试（≤3），保持工作区/pane/PTY 身份，不重建运行进程；穷尽返回显式失败。重复触发复用创建身份（内核幂等），丢弃链路停止附着。
