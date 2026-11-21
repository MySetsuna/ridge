---
id: L4-UI-KIT-PARITY
level: L4
title: UX 对齐：视觉语言与组件质感
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/ui_kit.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/workspace_tabs.rs
  - packages/ridge-gui/src/dialog_toast.rs
  - packages/ridge-gui/src/settings_panel.rs
  - packages/ridge-gui/src/custom_theme_modal.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/ui_kit.rs
test_targets:
  - packages/ridge-gui/tests/ui_kit.rs
acceptance_checks:
  - id: ui_kit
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
    description: 设计令牌/图标集/样式应用纯测回归
---

UX 对齐一（用户实测：体验未对齐，功能对等≠质感对等）：ui_kit.rs 为 tauri 期视觉语言的 egui 移植——设计令牌取自旧 Tailwind 表面真值（11px 主文字/10-13px 字阶、4/6/8/12px 节奏、rounded-lg 8px 与 pill 全圆、surface 悬停填充、150ms 过渡、backdrop-blur 玻璃层语义），apply_style 统一作用于 egui Style/Visuals（指针光标全局、圆角、字阶、行距、交互尺寸）；手绘图标集（Icon 枚举+painter 线形图标：关/加/设置/搜索/资源器/分支/终端/分栏/差异/文档/协同/主机/编辑/删/勾）替代裸字按钮；组件helper：card/primary_button/icon_button/pill/section_label/empty_state/dim_backdrop。主表面重铺：工具栏→图标+tooltip 条、pane 头→状态点+图标钮+悬停态、标签→圆角 pill+悬停关、对话框/轻提示→卡片化+图标+遮罩层、设置卡/主题卡→悬停显影（animate_bool 150ms 过渡语义）。验收=ui_kit（令牌真值/图标覆盖/样式落地纯测）。affects 按 CHG-070 先例于 apply 后补登记。
