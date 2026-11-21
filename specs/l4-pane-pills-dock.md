---
id: L4-PANE-PILLS-DOCK
level: L4
title: Pane 丸与 dock 拖放
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/workspace.rs
  - packages/ridge-gui/src/pane_pills.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/pane_dock.rs
test_targets:
  - packages/ridge-gui/tests/pane_dock.rs
acceptance_checks:
  - id: pane_dock
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - pane_dock
      - --
      - --test-threads=1
    description: dock 拖放 move_pane/落区判定与 pane 丸菜单纯模型回归
---

Pane 丸与 dock 拖放（旧 PaneGitPill.svelte + SplitContainer 拖放复刻）：pane 头增 git 丸（分支+差异计数，点击下拉=分支列表 checkout/打开 SCM/刷新，写走既有 mutate_domain_git 通路；数据源自当前仓状态快照，per-pane 多仓随多主机轮落地——如实注记）。dock 拖放=pane 头拖拽（click_and_drag）→ 目标 pane 四缘/中心落区高亮（zone_for 纯函数：边缘 25% 带=同向重分栏、中心=两位互换）→ Layout::move_pane(from,to,zone) 纯重排（边缘=摘除后于目标处分缝、中心=叶位互换，槽位 id 稳定保 pane 归属）→ 既有 origin/grid 跟随自动回流。暂缓（如实）：PaneDiffPill 独立丸（差异计数已并入 git 丸）、PaneRepoSwitcher/PaneShellSwitcher（待多根与 HostCommand 携 program 契约）、agent 来源徽记（待 Commune 深化）。验收=pane_dock（move_pane 几何/落区/丸菜单纯测）。affects 按 CHG-070 先例于 apply 后补登记。
