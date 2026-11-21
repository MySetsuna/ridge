---
id: L4-I18N-LANGSWITCH
level: L4
title: 界面多语言与语言切换
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/i18n.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/src/settings.rs
  - packages/ridge-gui/src/settings_panel.rs
  - packages/ridge-gui/src/titlebar.rs
  - packages/ridge-gui/src/workspace_tabs.rs
  - packages/ridge-gui/src/workspace_sidebar.rs
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/quick_open.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/search_view.rs
  - packages/ridge-gui/src/custom_theme_modal.rs
  - packages/ridge-gui/src/editor.rs
  - packages/ridge-gui/src/commune_panel.rs
  - packages/ridge-gui/src/diff_view.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/i18n.rs
  - packages/ridge-gui/tests/titlebar.rs
  - packages/ridge-gui/tests/search_view.rs
test_targets:
  - packages/ridge-gui/tests/i18n.rs
  - packages/ridge-gui/tests/titlebar.rs
acceptance_checks:
  - id: i18n
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - i18n
      - --
      - --test-threads=1
    description: 双语目录键集/占位符对齐与 t/t_fmt 语义回归
  - id: titlebar
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - titlebar
      - --
      - --test-threads=1
    description: 菜单键契约回归（标签改 i18n 键后精确断言）
---

界面多语言（旧 LangSwitch.svelte + $lib/i18n 复刻）：i18n.rs 为语言引擎（Locale{Zh,En} 全局档、t(key) 兜底回键永不 panic、t_fmt(key,vars) 作 {var} 插值、unknown key 回落原文），i18n_catalog.rs 为 zh/en 双目录（键集全等、占位符对等）。设置中心增 Language 分区（中文/English 分段切换器，即旧 LangSwitch 形），settings.json 增 lang 字段持久化（缺省 zh，与旧产品默认一致）。全 chrome 文案入目录：标题栏/右键菜单、工作区标签与侧栏、资源器、快速打开、Git 面、搜索面、设置中心与自定义主题编辑器、编辑器、Commune 面、Diff 面、工具栏。菜单模型改携 i18n 键（draw 时 t() 译），titlebar 测改断言键。深层诊断串（连接/pane 就绪/错误格式串）按旧目录注释留英文原文不入目录。验收=i18n（目录对齐+t/t_fmt 纯测）+ titlebar（菜单键契约）。affects 按 CHG-070 先例于 apply 后补登记。
