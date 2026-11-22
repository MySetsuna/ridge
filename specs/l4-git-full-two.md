---
id: L4-GIT-FULL-TWO
level: L4
title: Git 全量二：分支/全量暂存/丢弃/储藏/图谱查找/提交菜单
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/git_menus.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/git_panel.rs
  - packages/ridge-gui/src/lib.rs
test_targets:
  - packages/ridge-gui/tests/git_panel.rs
acceptance_checks:
  - id: git_full_two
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
    description: 菜单/查找/新建分支纯契约 + 既有真仓回路
---

Git 全量二（R2）：(1) 分支新建——分支行内 + 输入框，Checkout{create}。(2) 组头全量钮——Staged 全反暂/Changes 全暂+全弃（确认闸）/Untracked 全暂+全删（确认闸）；逐文件 Discard（确认闸）。(3) 储藏面——StashPush + 列表 Apply/Pop/Drop（Drop 确认）。(4) 图谱查找条——文本过滤+匹配计数+上下跳+无匹配态。(5) commit 右键扩——自 commit 建分支（Checkout create+base）、cherry-pick、revert、建 tag（命名输入）、Reset 软/混/硬子菜单（确认闸）。写全走 mutate 有限枚举；破坏性一律经 app 对话框先问后行（CHG-180 通路）。git_menus.rs 承纯模型（菜单表/查找态/分支草稿）控文件规模。暂缓（如实）：多仓并列扫描（待 R2b/多根）、比较两 commit、图谱节点拖拽。验收=git_full_two。affects 按 CHG-070 先例于 apply 后补登记。
