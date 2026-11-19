---
id: L4-GUI-SETTINGS-THEME
level: L4
title: 设置持久化（schema/原子/备份/回退）与主题/键绑定入 egui
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/settings.rs
  - packages/ridge-gui/tests/settings_store.rs
test_targets:
  - packages/ridge-gui/tests/settings_store.rs
acceptance_checks:
  - id: settings-store
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - settings_store
      - --
      - --test-threads=1
    description: schema 版本化读写、临时文件+rename 原子更新、变更前 .bak
      备份、损坏文件回退备份且不毁原数据、未知字段保留；主题与键绑定映射生效断言
  - id: git-panel
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - git_panel
      - --
      - --test-threads=1
    description: Git 面板回归
  - id: workspace-layout
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - workspace_layout
      - --
      - --test-threads=1
    description: 工作区回归
  - id: terminal-input
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - terminal_input
      - --
      - --test-threads=1
    description: 输入回归
  - id: visible-frame
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - visible_frame
      - --
      - --test-threads=1
    description: 渲染回归
  - id: host-connection
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-client
      - --test
      - host_connection
      - --
      - --test-threads=1
    description: Host 回归
  - id: gui-entry-build
    command:
      - cargo
      - +stable
      - build
      - --locked
      - -p
      - ridge-gui
    description: 入口编译回归
  - id: lint
    command:
      - npm
      - run
      - lint
    description: 仓库 lint
  - id: typecheck
    command:
      - npm
      - run
      - typecheck
    description: 仓库类型检查
---

egui 设置层：版本化 JSON 设置库（schema 版本字段、未知字段前向保留），原子更新（同目录临时文件+rename），每次覆盖前写 .bak 备份，解析失败回退备份并保留损坏原件（.corrupt-<ts>），绝不以清空冒充迁移成功（目标 §五）。主题（dark/light/终端调色板映射至 ridge-term Theme）与键绑定表（动作→按键，输入翻译层消费）经该库持久化，运行时热切换。老 Web 设置数据的导入/迁移映射另立子节点。验收=settings-store（含回退/原子/备份断言）与八回归 + lint/typecheck。
