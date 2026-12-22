---
id: L4-COMMUNE-TASK-RESULT-HIERARCHY
level: L4
title: Commune 任务结果信息层级与可追溯详情
status: LOCKED
lifecycle: ACTIVE
parent: L3-COMMUNE-PROTOCOL-MEMBERSHIP
code_targets:
  - archive/spa/src/lib/teammate/CommuneGroupTasks.svelte
  - archive/spa/src/lib/teammate/communeUiText.ts
test_targets:
  - scripts/commune-global-ui-acceptance.mjs
acceptance_checks:
  - id: commune-result-ui
    command:
      - node
      - scripts/commune-global-ui-acceptance.mjs
    description: 完整生产组件及真实 Kernel 回归，并验结果来源、可展开身份、触控、对比度与窄屏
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
  - L4-COMMUNE-GROUP-USABILITY
  - L4-COMMUNE-MOBILE-GROUP-NAVIGATION
---

# Commune 派发结果可读性

当前主线在私有 Kernel、真实 ACP fixture 和生产组件的完整 UI 验收 24 项通过，但实际 320px 截图暴露信息层级缺陷：两个同名成员的结果无来源标签；完整组任务、会话和子任务标识常驻首屏；弱化的目标与重复覆盖说明使任务卡过长。基线截图及真实结果保存在 artifacts/docs-mapping-integration/chg140/commune/。本轮落实已批准的 Commune 易用性、来源区分、整体设计一致和移动端层级要求，不重设协议、执行、持久化、审批或鉴权语义。

默认任务结果显示动作、时间/修订、成员可读来源、实际目标和原状态。来源必须对应任务中冻结的 workspaceId/paneId；只有当前成员精确来源仍匹配时才使用其可读工作区名，否则显示冻结来源的短标识。不能拿已移动或重新绑定的当前成员来源替换历史任务来源。完整组任务、工作区、窗格、会话、绑定代际及子任务标识集中在各任务的原生可展开记录详情，默认折叠、可键盘操作、可选择复制；展开只改变本地呈现，不发送、重试、取消或修改任务，也不泄露 lease。原目标全文、产物、原始记录入口及所有错误保持可达。

错误、未知、待审批/待审和不可核验提示不得隐藏、截断或改成成功；相同产物覆盖说明仅在所有成员文本完全一致时共享显示，不同文本仍归各自成员。目标与结果采用宿主前景色，元信息提高对比度和字号；保留宿主字体、表面、主题和状态色，不引入依赖或另造品牌主题。窄屏无横向溢出，详情摘要至少 44px 可触控，键盘焦点清楚；宽容器可用两列成员结果。组派发、幂等、绑定、断线恢复、拒绝与权限仍走现有链路。

扩展现有完整 Commune 验收并保留全部原断言。实际真实跨工作区同名成员任务中检查两种来源、折叠/键盘展开后完整冻结标识、状态与待审说明仍可见、展开不产生新的派发请求；320/390px 中英及桌面验证布局、44px 摘要、目标/元信息至少 4.5:1 代表性主题对比度和截图。禁止以测试替身或窄组件截图冒充真实手机、公网或 native WebView。执行 npm test、lint、typecheck、stc verify/complete。CHG-133/137 仍独立验收，本轮不触及正式 Runtime、用户终端或安装器。
