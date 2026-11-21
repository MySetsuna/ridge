---
id: L4-MOBILE-LAYOUT
level: L4
title: 移动端响应式布局壳
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/mobile.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/mobile_layout.rs
test_targets:
  - packages/ridge-gui/tests/mobile_layout.rs
acceptance_checks:
  - id: mobile_layout
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - mobile_layout
      - --
      - --test-threads=1
    description: 布局档判定/分区路由纯模型回归
---

移动端响应式布局壳（旧 src/remote/* 手机壳复刻）：mobile.rs 为纯模型——layout_mode(width)（<640px=Mobile）与 MobileSection{Terminal,Explorer,Git,Search,Settings} 分区路由。Mobile 档：底部导航条（五分区、44px 触控目标、i18n 文案）+单列全屏分区切换（终端=聚焦 pane 全屏+紧凑 pane/工作区切换行，点按即聚焦；资源器/Git/搜索=各自全屏面；设置=设置中心弹层）；分栏拖拽条/侧栏/双栏 dock 在 Mobile 档隐藏（单栏语义，pane 间以切换行导航）。Desktop 档布局与既有完全一致（回归不得变）。暂缓（如实）：PWA service worker 打包（随 Web 发布轮）、智能体徽记/标记（待 Commune 深化）、shell 切换（待 HostCommand 携 program 契约）、远控更新/条件保存提示（待远控 Web 轮）。验收=mobile_layout（布局档/分区路由纯测）。affects 按 CHG-070 先例于 apply 后补登记。
