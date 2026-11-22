---
id: L4-PAINT-LAYOUT-FIXES
level: L4
title: 布局与绘序修复：零缝分栏/缩放/浮层/背景注入
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/workspace.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/theme_model.rs
  - packages/ridge-gui/tests/workspace_layout.rs
  - packages/ridge-gui/tests/settings_center.rs
test_targets:
  - packages/ridge-gui/tests/workspace_layout.rs
acceptance_checks:
  - id: paint_layout
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - workspace_layout
      - --
      - --test-threads=1
    description: 零缝几何/命中带/行态纯测回归
---

布局与绘序修复（用户六报，逐根因）：(1) pane 间距——split_rect 原留 4px 缝，改零缝邻接（用户：pane 之间不要有间隔）；(2) 多分栏 resize 失灵——原 raw 指针命中，改边缘命中带 interact 拖拽语义（Sense::drag 真 widget，8px 带），可靠于嵌套分栏；(3) 侧栏 resize 失灵——滚动区 auto_shrink 撑满宽（原内容窄则面板缩回，拖不动）；(4)(5) 拖拽预选区与 active 边框被终端图覆盖——叠绘序改 pane 循环后统一浮绘；(6) pane 背景注入——内建暗色终端板去绿（旧 #071009 绿黑与 UI 观感不符），改中性暗板与 UI 铬一致，暗/亮/自定义基底同源。验收=paint_layout。affects 按 CHG-070 先例于 apply 后补登记。
