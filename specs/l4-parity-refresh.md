---
id: L4-PARITY-REFRESH
level: L4
title: 对照矩阵刷新与终验
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - artifacts/ui-parity-report.md
acceptance_checks:
  - id: final_regression
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --
      - --test-threads=1
    description: 全量对照回归（各表面证据套件全绿）
---

对照矩阵刷新与终验（R7）：artifacts/ui-parity-report.md 更新至当前态——R1 矢量设计系统/CHG-186-198 各轮落点入表，暂缓项重挂归属（侧栏服务 wasm 化=R6b kernel client 浏览器化轮、pane Bot/ACP 绑定、多仓并列、多列资源器、共享工作区、PWA 发布）。验收=ridge-gui 全电池（终验聚合证据）。
