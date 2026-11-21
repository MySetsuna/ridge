---
id: L4-INTERACTION-CONTRACTS
level: L4
title: 交互契约对齐
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/workspace_tabs.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/interaction_contract.rs
  - packages/ridge-gui/tests/git_panel.rs
test_targets:
  - packages/ridge-gui/tests/interaction_contract.rs
  - packages/ridge-gui/tests/git_panel.rs
acceptance_checks:
  - id: interaction_contracts
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - interaction_contract
      - --
      - --test-threads=1
    description: 菜单集/热键/快键提示纯契约回归
  - id: git_panel_ops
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
    description: git 写枚举扩充（fetch/pull/push/sync）契约与真回路
---

交互契约对齐（勘察清单 C 九契约甄别落地）：(1) 终端右键补 Copy CWD/Copy CWD(rel)（pane_meta.cwd 接线）、pane 头右键同补；(2) 分栏器右键=横/竖分；(3) 侧栏右键=Files/Search/Git 切换；(4) 标签右键增 Save（既有 Save 通路）+标签拖拽重排（manager.reorder）；(5) git 图右键=Open SCM/Fetch/Pull/Push/Sync——GitAction 枚举扩四型走既有 mutate 通路（真断言：mutate_request 契约+真仓 fetch）；(6) commit 行右键=复制短/全长 hash+checkout(detached)；(7) Windows Ctrl+C=有选区复制、否则中断透传（甄别正解）；(8) Ctrl+Shift+P=快速打开同义；(9) 菜单快键提示=显示 keymap 真值（修正旧版仅展示不实装之弊）。甄别不复刻并注记：Tab 聚焦收敛（egui 模型天然无焦点漂移，键盘恒路由聚焦 pane）、F5 拦截（桌面壳无页面刷新语义）、菜单 Paste 项（egui 不暴露剪贴板读）、Share/远程项（待远控轮）。验收=interaction_contracts+git_panel_ops。affects 按 CHG-070 先例于 apply 后补登记。
