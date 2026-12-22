---
id: L4-OLD-STACK-ARCHIVE
level: L4
title: 旧栈归档
status: DRAFT
lifecycle: PLANNED
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - archive/**
  - src/**
  - src-tauri/**
  - packages/remote/**
  - packages/rg-split/**
  - tests/**
  - archive/wdio.conf.ts
  - archive/wdio.frame.conf.ts
  - archive/wdio.perf.conf.ts
  - vitest.config.ts
  - svelte.config.js
  - tsconfig.json
  - package.json
  - .gitignore
  - vite.config.js
  - vite.remote.config.js
  - scripts/**
  - pnpm-workspace.yaml
  - pnpm-lock.yaml
acceptance_checks:
  - id: legacy_gates
    command:
      - npm
      - test
    description: 归档后旧栈测试套件全绿（vitest 2299 + stc-walker）
  - id: legacy_check
    command:
      - npm
      - run
      - lint
    description: 归档后 svelte-check 0 err（typecheck 同命令）
test_targets: []
---

旧栈归档（archived, never deleted）：tauri 期技术栈整体迁入 archive/ —— src-tauri→archive/src-tauri、Svelte SPA（含 src/remote 手机壳与 src/shared）→archive/spa、统一远控包 packages/remote→archive/remote-shared、Svelte 分栏件 packages/rg-split→archive/rg-split、wdio/Playwright e2e（tests/）与 wdio 配置→archive/。闸门原样保真：vitest.config.ts（include/alias 重定向归档路径）、svelte.config.js（kit.files.src 重定向，svelte-kit sync/svelte-check 继续在归档码上跑）、tsconfig 排除项重定向；npm test/lint/typecheck 三闸语义不变（AGENTS.md 不动）。scripts/ 旧栈工具（构建/发布/e2e/验收脚本）路径字面重定向至归档位置，stc-walker 测试夹具同步。Rust 新栈（packages/ridge-*）零改动。验收=旧套件全绿+归档码 svelte-check 0 err。
