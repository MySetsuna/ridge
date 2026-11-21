---
id: L4-LAYOUT-SHELL
level: L4
title: 布局骨架重构：活动栏与侧边栏
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/settings.rs
  - packages/ridge-gui/src/ui_kit.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/layout_shell.rs
test_targets:
  - packages/ridge-gui/tests/layout_shell.rs
acceptance_checks:
  - id: layout_shell
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - layout_shell
      - --
      - --test-threads=1
    description: 布局档/侧栏宽度钳制/分区路由纯模型回归
---

布局骨架重构（旧壳区域图复刻，勘察清单 A 节）：(1) 活动栏——左缘常驻 52px 图标轨：Files/Search/Git/Agents/Hosts 五钮切侧栏分区、底簇 Settings；tooltip 走 i18n。(2) 侧边栏容器——默认 288px、上限 80% 视宽、右缘 8px 拖拽握把（accent 悬停/拖拽、<20px 自动塌缩、双击开合、方向键 ±16/Shift±64），宽/塌缩持久化 settings.json（ridge-sidebar-width 语义）。(3) 分区内容——既有 explorer/search/git/hosts/commune 五 draw 面改为侧栏分区（悬置切换，保留状态），原右栏独立面板退出历史舞台（md/diff/ed 仍为覆盖层）。(4) 页头归一——标题栏=工作区标签+分栏钮+窗控；工具栏行裁撤（功能归活动栏/侧栏/快捷键）。(5) 热键——Ctrl+B 开合侧栏、Ctrl+Shift+F→搜索分区。（6) 偏差注记：诊断状态条保留于底缘（旧壳无状态栏，信息在 pane 头）——如实注明。验收=layout_shell（分区模型/宽度钳制/塌缩纯测）。affects 按 CHG-070 先例于 apply 后补登记。
