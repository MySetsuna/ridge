---
id: L4-EDITOR-RECOVERY-DIFF
level: L4
title: 编辑器多标签崩溃恢复与行内 Diff
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/editor.rs
  - packages/ridge-gui/src/editor_tabs.rs
  - packages/ridge-gui/src/editor_recovery.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/tests/editor_recovery.rs
  - packages/ridge-gui/tests/editor_tabs.rs
  - packages/ridge-gui/src/main.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/workspace.rs
  - packages/ridge-gui/tests/desktop_parity.rs
  - packages/ridge-client/src/probe.rs
  - packages/ridge-gui/tests/editor_replace.rs
  - packages/ridge-gui/src/lib.rs
test_targets:
  - packages/ridge-gui/tests/editor_recovery.rs
  - packages/ridge-gui/tests/editor_tabs.rs
  - packages/ridge-gui/tests/desktop_parity.rs
acceptance_checks:
  - id: editor-recovery
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - editor_recovery
      - --
      - --test-threads=1
    description: 恢复存储往返/损坏保全/清空回归
  - id: inline-diff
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
    description: 行内增改标注与删除计数回归
  - id: desktop-parity
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - desktop_parity
      - --
      - --test-threads=1
    description: 内核守卫存活与 rect 驱动 resize 派发回归（用户桌面对实测暴露，并入本节点）
---

标签状态原子持久化+启动恢复（防丢不省）；行级 LCS 增/改行 layouter 底色标注、删除行计数、净文零标。 并入（用户桌面对实测暴露）：内核守卫至退出（修 pane 全死）；term leaf 按 rect 派发 Resize 同步视图网格。 并入（用户桌面对实测暴露）：内核守卫至退出（修 pane 全死）；spawn cwd 须在内核 FS root 内（修 outside_sandbox 拒建）：boot_inprocess_roots 分离数据目录与 FS root，run_gui 根=用户 cwd；term leaf 按 rect 派发 Resize 同步视图网格。
