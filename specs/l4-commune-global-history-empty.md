---
id: L4-COMMUNE-GLOBAL-HISTORY-EMPTY
level: L4
title: Commune 空态符合全局聚合口径
status: LOCKED
lifecycle: ACTIVE
parent: L3-REMOTE-INTERACTION-RELIABILITY
code_targets:
  - packages/ridge-gui/src/commune_panel.rs
  - packages/ridge-gui/tests/commune_panel.rs
test_targets:
  - packages/ridge-gui/tests/commune_panel.rs
acceptance_checks:
  - id: commune-empty-global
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
    description: 全局空态口径回归
---

成员、编组与历史聚合所有工作区；空态文案明确全局口径（all workspaces），不得误称只属当前工作区。本轮不改查询接口、协议与持久化。
