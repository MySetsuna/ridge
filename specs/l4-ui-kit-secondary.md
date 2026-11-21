---
id: L4-UI-KIT-SECONDARY
level: L4
title: UX 对齐二：次级表面质感
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/ui_kit.rs
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/search_view.rs
  - packages/ridge-gui/src/quick_open.rs
  - packages/ridge-gui/src/workspace_sidebar.rs
  - packages/ridge-gui/src/settings_panel.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/ui_kit.rs
  - packages/ridge-gui/src/i18n_catalog.rs
test_targets:
  - packages/ridge-gui/tests/ui_kit.rs
acceptance_checks:
  - id: ui_kit_secondary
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
    description: ui_kit 二轮件（行/空态/加载）纯测回归
---

UX 对齐二（次级表面质感，续用户 UX 对齐之判）：ui_kit 增 hover_row（surface 悬停行容器）与 Minus 图标（暂/反暂配对）。资源器行=悬停填充+目录/文件图标+层级缩进节奏；Git 面=行悬停+暂/反暂图标钮（Plus/Minus）+分支行徽记；搜索结果行=悬停+行号行预览节奏；快速打开=选中行 accent 高亮+↑↓/Enter 键位提示行；空态/加载态全铺（empty_state+egui Spinner：资源器空、非仓、无结果、加载中）；移动底栏图标+文字双行钮；设置导航激活态=accent 左条。验收=ui_kit 二轮件纯测。affects 按 CHG-070 先例于 apply 后补登记。
