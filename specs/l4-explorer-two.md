---
id: L4-EXPLORER-TWO
level: L4
title: 资源器全量二：键盘导航/多选/拖放
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/explorer_ops.rs
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/explorer.rs
  - packages/ridge-gui/src/lib.rs
test_targets:
  - packages/ridge-gui/tests/explorer.rs
acceptance_checks:
  - id: explorer_two
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - explorer
      - --
      - --test-threads=1
    description: 导航/多选/拖放负载纯测 + 既有真内核回路
---

资源器全量二（R3）+职责拆分（651 行越限）：fs 操作模型（FsAction/fs_request/InlineEdit/join_child/服务写通道）拆入 explorer_ops.rs。(1) 键盘导航——行游标 + ↑↓/Home/End 遍历、Enter 打开/展开、行游标高亮（旧根键盘协调器语义）。(2) 多选——Ctrl 点逐选/Shift 点段选、选集批量剪切/删除（既有 Fs 通路）。(3) 拖放——拖行负载 DragPayload；落文件夹=move（内核 move_path）、落终端 pane=空格连绝对路径 bracketed 粘贴入该 pane PTY（旧 ghost/落 pane 语义）。暂缓（如实）：Reveal in OS（待系统集成）、多列 per-cwd（待多根轮）、OS 文件拖入窗口。验收=explorer_two。affects 按 CHG-070 先例于 apply 后补登记。
