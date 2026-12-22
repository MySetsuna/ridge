---
id: L4-REMOTE-WORKSPACE-OPERATION-NAVIGATION-FENCE
level: L4
title: Remote 工作区操作与迟到回包隔离
status: LOCKED
lifecycle: ACTIVE
parent: L3-REMOTE-INTERACTION-RELIABILITY
code_targets:
  - archive/spa/src/remote/lib/WorkspaceTree.svelte
  - archive/spa/src/remote/MainApp.svelte
test_targets:
  - scripts/remote-workspace-navigation-acceptance.mjs
acceptance_checks:
  - id: remote-workspace-navigation
    command:
      - node
      - scripts/remote-workspace-navigation-acceptance.mjs
    description: 生产组件与真实隔离 LAN/Cloud 工作区创建、打开、切换、关闭及代次隔离
  - id: remote-create-navigation-regression
    command:
      - node
      - scripts/remote-create-navigation-acceptance.mjs
    description: 完整保留 CHG-136 两传输 46 场验收
  - id: mobile-build
    command:
      - pnpm
      - exec
      - vite
      - build
      - --config
      - vite.remote.config.js
      - --outDir
      - ../../artifacts/chg138/production-mobile
    description: 隔离移动生产构建，保留原 remote-dist
  - id: mobile-pwa
    command:
      - node
      - --input-type=module
      - -e
      - process.env.RIDGE_REMOTE_DIST='artifacts/chg138/production-mobile';
        await import('./scripts/verify-remote-pwa-build.mjs')
    description: 检查本次隔离 PWA 产物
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
depends_on:
  - L2-REMOTE-MOBILE-SEMANTIC-V2
  - L4-REMOTE-CREATE-PANE-NAVIGATION-FENCE
---

# Remote 工作区操作与导航代次隔离

落实 L2-REMOTE-MOBILE-SEMANTIC-V2 已批准的导航 generation fence。现有 WorkspaceTree.newWorkspace、openSavedFile、switchWorkspace、selectPaneInWorkspace、closeWorkspace 与 closePaneRow 在异步完成后读取可变连接、选择或更新当前 UI。原函数受控复现已确认新建工作区会覆盖后续选择、向替换连接切换旧工作区、显示旧错误；该证据不冒充浏览器或真实 Kernel 验收。

各操作开始时冻结真实连接身份、导航代次及所需完整 PaneRef；后续请求只使用原连接。每次 await 后，在继续切换、选择、关闭面板、更新错误或触发当前页面刷新前，确认组件仍挂载、连接未替换且保持原连接代次、选择意图未变化。切换请求本身已提交时不自动补偿或重放；仅丢弃迟到的 UI 结果。用户再次明确选择同一 pane 与 A→B→A 均使旧意图失效。相同元数据刷新不改变导航意图。

已成功创建、打开或关闭的工作区按原连接的 Query key 失效，保持原主机权威拓扑，不删除成功创建的对象，不在新连接或其他工作区补建、补关或自动重试。新工作区复用宿主默认 pane，不额外创建 PTY。正常当前上下文成功仍进入目标，真实业务失败保留原因、释放等待状态；旧失败不得污染新页面。closePaneRow 使用原 workspaceId+paneId；不得用回包时的活动工作区关闭或重排其他终端。保留既有权限、cwd、会话及独立终端语义。

先保存修复前失败，再以生产组件和真实隔离 LAN、Cloud 传输分别验正常成功、创建与切换两个 await 阶段的延迟、后续选择及同 pane 显式选择、A→B→A、连接替换、真实断连重连、卸载、业务失败和重复点击。打开文件使用实际保存的隔离 .ridge，关闭只操作测试私有对象；核对原 PTY PID/身份保留及单次创建。测试注入仅延迟真实结果或显式驱动生命周期，不伪造主机返回值。隔离 Cloud 账号/信令、本机传输及允许 non-breakaway 的功能 fixture 不证明公网、物理手机或原生保活。

本轮在自有独立 worktree 实施，与 CHG-133、CHG-137 分开；不改原生恢复、安装保护或运行中的 GUI/Kernel。执行既有 CHG-136 完整回归、新工作区操作验收、npm test、lint、typecheck、隔离移动生产构建及 PWA 检查，经 stc verify、complete 闭环。原生恢复与 MSI 完成前仍保留其未验收状态。

真实 LAN 复现进一步确认 MainApp 的工作区推送会按 host active 覆盖有效本地选择。元数据刷新与推送须保留仍存在的当前工作区及 pane，仅在初始恢复或当前工作区已被权威拓扑移除时选择合法回退；未关联当前选择意图的 switch 回包不得强制导航。保持现有缺省 panes 与显式空列表区别，刷新冻结原连接和 Query key，不能用旧主机结果更新新连接。
