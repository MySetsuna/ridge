---
id: L4-OLD-STACK-PARITY
level: L4
title: 旧栈对照验收矩阵
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - artifacts/ui-parity-report.md
acceptance_checks:
  - id: parity_regression
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --
      - --test-threads=1
    description: 旧栈对照全量回归（各表面证据套件全绿）
---

旧栈对照验收矩阵（tauri 期 40+ 组件 → 新壳逐项对账）：artifacts/ui-parity-report.md 全量罗列每个旧表面的对等状态（复刻/优化/暂缓+缘由+证据指针：测试套件或 CHG 号），覆盖布局/资源器/编辑器/Git/搜索/设置/多主机/交互件/移动端/i18n 各域，并列明暂缓项的落地归属轮（共享工作区语义、program 契约、Commune 深化、Web 发布等）。验收=ridge-gui 全电池绿（对照回归聚合证据；各表面的窄证据套件逐项收录于矩阵）。
