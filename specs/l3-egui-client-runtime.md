---
id: L3-EGUI-CLIENT-RUNTIME
level: L3
title: Rust+egui 客户端运行时：工程骨架、共享客户端与 Host 连接证据
status: LOCKED
lifecycle: ACTIVE
parent: L2-UNIFIED-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-client/Cargo.toml
  - packages/ridge-client/src/lib.rs
  - packages/ridge-client/src/ids.rs
  - packages/ridge-client/src/events.rs
  - packages/ridge-client/src/host_link.rs
  - packages/ridge-client/src/probe.rs
  - packages/ridge-client/tests/host_connection.rs
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/main.rs
test_targets:
  - packages/ridge-client/tests/host_connection.rs
acceptance_checks:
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
    description: 真实独占 Kernel 冷启动：共享客户端建 workspace/PTY、执行标记命令，断言 PTY_EXECUTION 输出与有序
      CLIENT_MODEL 事件，detach 后会话不灭
  - id: gui-entry-build
    command:
      - cargo
      - +stable
      - build
      - --locked
      - -p
      - ridge-gui
    description: 新原生 egui 入口编译（eframe 0.37 / wgpu 30 单一 GPU 栈）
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

Ridge 重写为纯 Rust 栈（egui/eframe 0.37、wgpu 30）自本轮立骨：新增共享客户端 packages/ridge-client 与 egui UI crate packages/ridge-gui，含原生薄入口 ridge-gui 与 Headless 连接探针 probe（--self-check）。Kernel/KernelHost 独占 PTY、工作区、历史与 Host 业务状态；新 GUI 仅是客户端，关闭 UI 默认 detach，不销毁会话与 PTY。

ridge-client 定义强类型 ID（WorkspaceId/PaneId/PaneKey、RuntimeEpoch、SubscriptionGeneration、GpuGeneration），裸 PaneId 与组合键分离；HostLink 以单一后台线程持有连接与输出租约（attach/poll/resync），经条数与字节双限的有界通道向 UI 单一写入投递 typed events；命令带 CommandId 并保序派发；任务具取消、shutdown/join 与 owner；输出缺帧走 resync 快照语义。禁止锁内 await、GUI 阻塞 I/O、每帧 clone 全历史、无主后台任务。egui 多 pass 不得重复副作用；切 pane 后旧 pending input、订阅回调与 IME anchor 不得影响新 pane。

首轮验收即 Host 连接证据：真实独占 Kernel 实例冷启动，经共享客户端建立 workspace/PTY、执行标记命令（PTY_EXECUTION）、收有序 typed events（CLIENT_MODEL）、detach 后会话不灭。像素上屏（VISIBLE_FRAME）由终端纵向闭环节点验收；scrollback 与文本树不计入上屏。egui-wgpu 0.37 与 wgpu 30 为唯一 GPU 栈；ridge-term 现有 wgpu 23 迁移属终端纵向节点，迁移完成前禁止与 egui GPU 对象混用。Web/PWA 薄入口、终端栅格化、IME/移动端与功能对等另立子节点，未验收前不得计入对等。
