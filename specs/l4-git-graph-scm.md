---
id: L4-GIT-GRAPH-SCM
level: L4
title: Git 图与暂存交互
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/git_graph.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/git_graph.rs
  - packages/ridge-gui/tests/git_panel.rs
test_targets:
  - packages/ridge-gui/tests/git_graph.rs
  - packages/ridge-gui/tests/git_panel.rs
acceptance_checks:
  - id: git_graph
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - git_graph
      - --
      - --test-threads=1
    description: 图谱 lane 布局纯算法回归（旧 GitGraph.test.ts 移植）
  - id: git_panel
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
    description: git 面读写回路（内核真仓读 + stage/commit 真回路）
---

Git 图与暂存交互（旧 GitGraph.svelte + gitGraphLayout.ts + SourceControl 暂存/提交/分支核）：git_graph.rs 移植 layoutGraph 纯算法（lane 分配/GC 内槽复用/竖线延续/合并腿三次贝塞尔/expandedHash 行高累积/8 色 lane 调色板），输出 egui 图元（点/竖线/曲线），移植 GitGraph.test.ts 全部断言为确定性纯测。git_panel.rs 深化：GitSnapshot 增 commits（read_domain_git_commits），面板增提交框（message+amend+Commit）、逐文件 [stage]/[unstage]、分支 [checkout]，与历史图谱（点线+subject/author/date/refs 行）；写走 mutate_domain_git 有限枚举（stage/unstage/commit/checkout，禁任意 argv），后台单飞、完成即刷新。请求组装为纯函数（kebab-case operation 契约）入测。真仓集成测：内核起真实 fixture 仓 → mutate stage → status 现 staged → mutate commit → 仓净且 commits 现新 subject。暂缓（如实）：discard/clean-untracked（破坏性，待确认交互）、stash 操作 UI、commit 详情内联展开（布局已支持 expandedHash，视图待 DiffEditor 轮）。
