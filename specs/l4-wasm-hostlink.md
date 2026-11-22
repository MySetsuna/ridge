---
id: L4-WASM-HOSTLINK
level: L4
title: wasm HostLink 传输切片
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/web.rs
  - packages/ridge-gui/tests/web_target.rs
test_targets:
  - packages/ridge-gui/tests/web_target.rs
acceptance_checks:
  - id: wasm_hostlink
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
    description: PWA 壳/入口门控断言 + 传输接线文件级断言
---

wasm HostLink 传输切片（R6a，CHG-157 二片）：web.rs 启动时读页面查询 ?kernel=<url>，有则以 CoopLink(FetchKernelTransport) 建真链路（web-smoke 已证该适配器走浏览器 fetch 对真内核闭环），无则保持 DisconnectedLink 诚实断开。kernel_url_from 纯查询解析。文件级断言：web.rs 含 FetchKernelTransport/CoopLink 接线且 DisconnectedLink 兜底保留、入口门控（native probe/kernel 服务不入 wasm）不破。暂缓（如实）：侧栏服务（explorer/git 等）的 wasm 化需 kernel client 浏览器化（独立轮）、PWA 打包发布（Web 发布轮）。验收=wasm_hostlink。affects 按 CHG-070 先例于 apply 后补登记。
