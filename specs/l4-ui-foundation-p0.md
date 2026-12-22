---
id: L4-UI-FOUNDATION-P0
level: L4
title: UI 基础层 P0：结构基线体检
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/app.rs
test_targets:
  - packages/ridge-gui/tests/structure_health.rs
acceptance_checks:
  - id: structure-health
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - structure_health
      - --
      - --test-threads=1
    description: app.rs 行数与 RidgeApp 字段数基线体检：软阈值告警不阻断，硬上限阻断结构爆炸
---

## 范围

`packages/ridge-gui/src/app.rs` 的结构体量基线与 `packages/ridge-gui/tests/structure_health.rs` 体检测试，对应 `docs/architecture/95-ui-foundation.md` §6 P0。不改变任何运行时行为，不覆盖 P1–P6 的任何模块化改造。

## 行为/契约

体检测试读取 `app.rs` 全文：(1) 行数或 `pub struct RidgeApp` 字段数超过软阈值（3500 行 / 110 字段）时打印 `WARNING` 告警但测试仍通过，提示按报告 P6 拆分；(2) 超过硬上限（4500 行 / 150 字段）时断言失败，阻断结构爆炸；(3) 实际行数与字段数始终输出到测试日志作为基线记录。2026-12 基线实测 3288 行、92 字段。字段计数只统计 `pub struct RidgeApp` 体内形如 `name: Type` 的字段行，排除 `#[cfg]` 属性、注释与空行。

## 满意标准

- `cargo +stable test --locked -p ridge-gui --test structure_health` 通过并输出当前基线数值。
- 软阈值与硬上限之间的人工增长只产生告警日志，不使 CI 变红。
- 报告 P0 的另两项记录（141 测试清单、`perf-baseline.json`）已在报告 §2.5 与 CHG-190 存档，无需本节点重复断言。
