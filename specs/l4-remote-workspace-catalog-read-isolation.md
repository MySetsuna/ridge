---
id: L4-REMOTE-WORKSPACE-CATALOG-READ-ISOLATION
level: L4
title: Remote 工作区目录读取代次与真实失败恢复
status: LOCKED
lifecycle: ACTIVE
parent: L3-REMOTE-INTERACTION-RELIABILITY
code_targets:
  - archive/spa/src/remote/lib/WorkspaceTree.svelte
  - archive/spa/src/remote/lib/cloudRemote.ts
test_targets:
  - archive/spa/src/remote/lib/cloudRemote.test.ts
  - scripts/remote-workspace-navigation-acceptance.mjs
  - scripts/remote-create-navigation-acceptance.mjs
acceptance_checks:
  - id: workspace-catalog-and-navigation
    command:
      - node
      - scripts/remote-workspace-navigation-acceptance.mjs
    description: 真实 LAN/Cloud 目录读取、拒绝恢复、旧回包隔离及 CHG-138 全量工作区回归
  - id: pane-navigation-regression
    command:
      - node
      - scripts/remote-create-navigation-acceptance.mjs
    description: 完整 CHG-136 两传输 46 场回归
  - id: mobile-build
    command:
      - pnpm
      - exec
      - vite
      - build
      - --config
      - vite.remote.config.js
      - --outDir
      - ../../artifacts/chg139/production-mobile
    description: 隔离移动生产构建，保留现有 remote-dist
  - id: mobile-pwa
    command:
      - node
      - --input-type=module
      - -e
      - process.env.RIDGE_REMOTE_DIST='artifacts/chg139/production-mobile';
        await import('./scripts/verify-remote-pwa-build.mjs')
    description: 检查本轮隔离 PWA 产物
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
  - L4-REMOTE-WORKSPACE-OPERATION-NAVIGATION-FENCE
---

# Remote 工作区目录读取隔离与真实错误恢复

沿用 L2-REMOTE-MOBILE-SEMANTIC-V2 的主机作用域、连接代次与 Query 权威契约。原函数受控复现确认：已保存工作区关闭再打开后，旧成功覆盖新目录，旧失败及 finally 覆盖新错误和加载状态；连接替换后，旧保存目录和旧工作区展开结果仍可写入当前视图。Cloud 的保存目录读取还把 RPC 失败转为空目录。这些证据不冒充浏览器、Kernel 或公网验收。

保存目录请求冻结原连接与连接代次；每次显式打开、关闭再打开均有独立请求身份。仅最新、仍打开、仍挂载且连接相符的请求可提交列表、错误及加载结束。旧 finally 不得终止新请求的等待。更换连接或同一连接断开、重连时使旧请求失效，清除旧主机目录和错误，关闭旧目录面板；后续正常重开可重新读取。不能因同主机 pane 选择或无变化的状态通知而清空有效目录。

同一主机当前目录读取失败须呈现真实错误并保留最后一次有效列表，不能显示成成功的空目录。Cloud 与 LAN 均传播真实读取失败；正常确实为空的目录仍显示原空态。显式再打开/重试使用当前连接重新读取；不得自动打开文件、新建工作区或新建 PTY。

工作区展开读取冻结原连接和 workspaceId，Query key 仍使用该连接的会话与工作区。保留同一传输内旧 LAN 请求的串行约束；连接或代次变化时旧读取不得阻塞新连接，也不得更新新视图或污染新代次 Query 数据。旧 Query 取消/旧结果拒绝不得被误报为当前业务失败；保留相同主机的有效 Query 缓存，当前真实失败仍保留已确认 pane 并显示对应错误。视图 Map 仅投影当前连接的权威 Query，不新增持久化来源。

先保留原函数失败，再用生产组件及真实隔离 LAN、Cloud 分别验关闭再打开、旧成功/失败与旧 finally、新连接和真实重连、正常空目录、真实目录拒绝与恢复、过期展开结果及新连接即时读取。读取延迟仅包裹真实回复，不能伪造路径或 pane。权限拒绝仅修改测试私有临时目录的目录枚举 ACL，并在 finally 恢复原 ACL；验证完整私有目录边界，禁止触及正式 Kernel、用户目录或工作区。检查原 PTY PID/身份和目录读取期间无创建副作用。

复用 CHG-138 的完整工作区实际入口验收，保留 CHG-136 两传输回归。执行 npm test、lint、typecheck、隔离移动生产构建与 PWA 检查，stc verify/complete 闭环。本机 Cloud 账号/信令、隔离功能 fixture 与 test-only non-breakaway 不能证明物理手机、公网或原生保活。CHG-133/137 继续由原会话验收，不覆盖其代码、运行进程或发布状态。

原有移除工作区回归直接启动私有 cmd 后立即分屏，已在独立 Kernel 保留首次 CWD 观察/分屏被沙箱拒绝的真实记录。该启动期问题单独留给 CHG-133 验收，不宣称由本轮修复。回归样本须先有界观察同一父终端的真实 cwd 已等于其声明的私有目录，再进入创建/移除步骤；不伪造路径、不扩大 roots、不重建 PTY，超时保留原因并失败。原有创建、丢回包、权限、移除及重连断言完整保留。
