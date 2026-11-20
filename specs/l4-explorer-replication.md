---
id: L4-EXPLORER-REPLICATION
level: L4
title: 资源器复刻：文件树与快开
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/quick_open.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/explorer.rs
  - packages/ridge-gui/tests/quick_open.rs
test_targets:
  - packages/ridge-gui/tests/explorer.rs
  - packages/ridge-gui/tests/quick_open.rs
acceptance_checks:
  - id: explorer
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - explorer
      - --
      - --test-threads=1
    description: 真 kernel 分页列目录/折叠语义回归
  - id: quick-open
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - quick_open
      - --
      - --test-threads=1
    description: 模糊过滤排序纯函数回归
---

fs.list 分页文件树（惰性加载/load-more/gitignore 灰显）+ 模糊快开弹层；改名多选悬停展开后轮。
