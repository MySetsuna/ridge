---
id: L4-WEB-LINK-RECOVERY
level: L4
title: 浏览器链路断线重连与租约恢复
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-kernel/src/client.rs
  - packages/ridge-client/src/transport.rs
  - packages/ridge-client/tests/reconnect_recovery.rs
  - packages/ridge-client/tests/attach_recovery.rs
test_targets:
  - packages/ridge-kernel/src/client.rs
  - packages/ridge-client/tests/reconnect_recovery.rs
  - packages/ridge-client/tests/attach_recovery.rs
acceptance_checks:
  - id: link-recovery
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-client
      - --test
      - reconnect_recovery
      - --
      - --test-threads=1
    description: 有界重连/精确续传/诚实终态单测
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
    description: 协作链路全故事回归
  - id: web-smoke
    command:
      - node
      - scripts/web-smoke.mjs
    description: 浏览器端到端回归（真 fetch×真 kernel）
---

poll/attach 传输失败进入有界恢复：同 PaneKey 携 after_seq 精确续流，成功静默，穷尽或 pane 真死发 PaneClosed+Fault 各一次；永不重建进程。契约层 attach 增 after_seq、poll 携最新 seq（additive），fetch 帧序透传。
