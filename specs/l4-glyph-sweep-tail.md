---
id: L4-GLYPH-SWEEP-TAIL
level: L4
title: 字形清尾：残余关闭钮矢量化
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/workspace_sidebar.rs
acceptance_checks:
  - id: glyph_sweep_tail
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - workspace_manager
      - --
      - --test-threads=1
    description: 工作区模型回归（钮件替换不得扰模型）
---

字形清尾（CHG-192 扫尾）：编辑器标签关闭钮与工作区行关闭钮残余文本 × 一律改矢量 Close 图标钮，图标零文本字形收口。验收=glyph_sweep_tail。affects 按 CHG-070 先例于 apply 后补登记。
