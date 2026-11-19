---
id: L4-GUI-GIT-PANEL
level: L4
title: Git/SCM 面板入 egui：状态/分支/差异摘要只读面板
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - Cargo.toml
  - Cargo.lock
  - packages/ridge-gui/Cargo.toml
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/main.rs
  - packages/ridge-gui/src/git_panel.rs
  - packages/ridge-gui/tests/git_panel.rs
test_targets:
  - packages/ridge-gui/tests/git_panel.rs
acceptance_checks:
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
    description: 真 Kernel + 真 git fixture
      仓（init/commit/脏文件/分支）：面板取状态/分支/差异摘要，断言脏文件、分支名、摘要计数；刷新走后台线程不阻塞 GUI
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

egui Git/SCM 只读面板：经 ridge_kernel::client 既有 git 读取面（read_domain_git_status/branches/stashes/diff_summary）取仓状态、分支、stash 与差异摘要，于侧栏呈现；取数经一次性后台线程+有界回传，GUI 零阻塞 I/O（目标 §四）。随聚焦 pane 之工作目录刷新，仓外显式空态。写操作（stage/commit/checkout/stash）与历史/逐文件 diff 视图另立子节点，未验收不计对等。验收=git-panel（真 git fixture 仓断言）与六回归 + lint/typecheck。
