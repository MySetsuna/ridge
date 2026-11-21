---
id: L4-WEB-PWA-SHELL
level: L4
title: PWA 版本绑定与离线应用壳
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/web/version.js
  - packages/ridge-gui/web/sw.js
  - packages/ridge-gui/web/index.html
  - packages/ridge-gui/src/web.rs
  - packages/ridge-gui/tests/web_target.rs
  - scripts/web-smoke.mjs
test_targets:
  - packages/ridge-gui/tests/web_target.rs
acceptance_checks:
  - id: pwa-shell
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - web_target
      - --
      - --test-threads=1
    description: 版本单源绑定与离线回退形态回归
  - id: web-smoke
    command:
      - node
      - scripts/web-smoke.mjs
    description: 浏览器端到端（含离线重载段）
---

缓存名绑版本单源（version.js），激活原子切换清旧；导航回退缓存壳，未命中 503 显式；离线重载实测 wasm bundle 可运行。
