---
id: L4-DESKTOP-FIXTURE-GLYPH-PTY
level: L4
title: 修复工：CJK 字形回退、新工作区 PTY、resize 断流
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/workspace_manager.rs
  - packages/ridge-gui/tests/desktop_parity.rs
  - packages/ridge-gui/tests/term_glyph.rs
  - packages/ridge-gui/src/test_support.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/workspace.rs
  - packages/ridge-gui/tests/workspace_layout.rs
test_targets:
  - packages/ridge-gui/tests/desktop_parity.rs
  - packages/ridge-gui/tests/term_glyph.rs
  - packages/ridge-gui/tests/workspace_layout.rs
acceptance_checks:
  - id: term-glyph
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - term_glyph
      - --
      - --test-threads=1
    description: CJK 字形回退成像回归
  - id: desktop-parity
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - desktop_parity
      - --
      - --test-threads=1
    description: 快重存活/新区 spawn 归属回归
---

CJK 字体注册+回退实证；新工作区空槽 spawn+pending 纪元归属；快重 resize 复现定因修。
