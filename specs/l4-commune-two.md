---
id: L4-COMMUNE-TWO
level: L4
title: Commune 二：未读徽记与历史面收口
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/commune_history.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/commune_panel.rs
test_targets:
  - packages/ridge-gui/tests/commune_panel.rs
acceptance_checks:
  - id: commune_two
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - commune_panel
      - --
      - --test-threads=1
    description: 历史计数/未读信号纯测 + 既有花名册回路
---

Commune 二（R5 真件收口）：(1) 历史面 i18n 补漏（workspace history/loading/空态文案入目录，含计数标题——契约 7 无图标化保持）。(2) 未读徽记——history_count(document) 纯计数；历史增长且用户未驻 Agents 分区时，向承载该历史的工作区标签 mark_unread（旧 communeUnreadWorkspaces 语义）。暂缓（如实，待 ACP 绑定轮）：pane 头 Bot 纽与成员管理（register_commune_member/release_teammate_agent 需 agent 会话绑定）、连接对话框、花名册 cwd（旧远程花名册专属）。验收=commune_two。affects 按 CHG-070 先例于 apply 后补登记。
