---
id: L4-COMMUNE-DISPATCH-HISTORY
level: L4
title: Commune 拓扑派发与历史交互面
status: LOCKED
lifecycle: ACTIVE
parent: L3-COMMUNE-PROTOCOL-MEMBERSHIP
code_targets:
  - packages/ridge-gui/src/commune_topology.rs
  - packages/ridge-gui/src/commune_history.rs
  - packages/ridge-gui/src/commune_panel.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/commune_panel.rs
  - packages/ridge-gui/src/app.rs
test_targets:
  - packages/ridge-gui/tests/commune_panel.rs
  - packages/ridge-gui/src/app.rs
acceptance_checks:
  - id: commune-dispatch-history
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
    description: 真 kernel 拓扑/派发/历史交互面回归
---

get_teammate_topology 双 scope 投影 groups/roster/groupTasks；send_agent_message 全契约接线、拒答与校验如实呈现；workspace memory 文档读取列示。
