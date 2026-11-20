---
id: L4-REMOTE-GIT-READ-ROOT-BOUNDARY
level: L4
title: Git 读取与发现遵守实际仓库根授权
status: LOCKED
lifecycle: ACTIVE
parent: L3-REMOTE-INTERACTION-RELIABILITY
code_targets:
  - packages/ridge-core/src/dispatch.rs
  - packages/ridge-kernel/tests/git_commands_runtime.rs
test_targets:
  - packages/ridge-core/src/dispatch.rs
  - packages/ridge-kernel/tests/git_commands_runtime.rs
acceptance_checks:
  - id: scoped-git-admission
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-core
      - --lib
      - scoped_git_reads
    description: 仓库根 admission 单测
  - id: scoped-git-runtime
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-kernel
      - --test
      - git_commands_runtime
      - --
      - --test-threads=1
    description: 内核命令通道 scoped Git 回归
---

有界 RootScope 下 Git 读、状态与仓库发现核对实际向上解析的仓库根；参数在 roots 内但仓库在 roots 外返回 outside_sandbox，不得借子目录读父仓库。共同 admission 约束各调用方；无界本机行为与授权根内子目录访问不变。
