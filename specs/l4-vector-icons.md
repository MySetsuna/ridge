---
id: L4-VECTOR-ICONS
level: L4
title: 设计系统 v2：矢量图标与工业风质感
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/ui_kit.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/quick_open.rs
  - packages/ridge-gui/src/workspace_tabs.rs
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/custom_theme_modal.rs
  - packages/ridge-gui/tests/ui_kit.rs
test_targets:
  - packages/ridge-gui/tests/ui_kit.rs
acceptance_checks:
  - id: vector_icons
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - ui_kit
      - --
      - --test-threads=1
    description: 矢量字形件与图标覆盖纯测
---

设计系统 v2（用户指令：图标一律矢量、禁文本字形；贴近 Apple 工业风简约）：ui_kit 增矢量字形件——paint_dot（状态点）、paint_chevron（树展开箭头，圆角笔帽）、paint_ellipsis（菜单点）、keycap（键帽胶囊，键盘提示非裸字形）；图标笔画统一 24 网格 1.6px 圆角帽。全文本字形点位替换：pane 状态点/标题坠饰、标签存勾与未读点/新建与关闭钮、资源器 ▸▾、移动 pane 芯片 ⋯、快速打开键帽、git 分支当前标；预览样件（主题预览光标块）与排版标点（标题 · ）甄别保留。验收=vector_icons。affects 按 CHG-070 先例于 apply 后补登记。
