---
id: L4-LUCIDE-ICON-VECTORS
level: L4
title: lucide 矢量图标统一与协同面板抛光
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/lucide_icons.rs
  - packages/ridge-gui/src/ui_kit.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/commune_panel.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/ui_kit.rs
test_targets:
  - packages/ridge-gui/tests/ui_kit.rs
acceptance_checks:
  - id: lucide_vectors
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
    description: lucide 路径表 19 图标全覆盖 + SVG 展平器（弧/隐式重复/子路径）+ 全图标渲染无故障
---

图标规整（用户点名：所有 icon 不规整，求社区公共库）：以 lucide-svelte v1.0.1（ISC）为社区矢量源，从 iconNode 提取归一（rect/circle/line/polyline→path）落 lucide_icons.rs 路径表（19 图标 + chevron/ellipsis 字形，24 网格，多子路径以 | 连接，逐字保留社区几何）。ui_kit 新增 SVG 路径展平器 parse_svg_path/paint_svg_path：全指令（M/L/H/V/C/S/Q/T/A/Z 绝对+相对）、隐式重复、三次/二次贝塞尔采样、弧走端点参数化→中心参数化采样、端点圆帽模拟；paint_icon 经 lucide_name 查表改绘 lucide 几何，替换手绘 19 图标（Close/Plus/Minus/Settings/Search/Folder/GitBranch/Terminal/SplitRight/SplitDown/Diff/Doc/Commune/Hosts/Edit/Trash/Check/Refresh/Workspace 逐一映射）。协同面板抛光（用户：完善协同 agent's commune）：花名册成员行走 hover_row 统一行律、队长以 pill 徽记（弃 ★ 文本字形冒充图标，守矢量禁令）、角色弱化文本、pane 编号 keycap 右锚、协议绑定行 xs 弱化；i18n 补 commune.leader 键（中英）。测试：ui_kit 增 lucide 覆盖（每图标非空路径且 parse_svg_path 产出≥2 点几何、多子路径拆分、隐式 lineto、弧有限坐标）+ 既有渲染电池保持。暂缓（如实，不属本轮）：云 WebRTC 会话（ensure_online）、R6b 侧栏服务 wasm 化、Git 多仓、多列资源器、ACP 绑定、PWA。affects 按 CHG-070 先例于 apply 后补登记。
