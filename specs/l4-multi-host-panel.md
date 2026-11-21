---
id: L4-MULTI-HOST-PANEL
level: L4
title: 多主机注册表面板
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/hosts_panel.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/multi_host.rs
test_targets:
  - packages/ridge-gui/tests/multi_host.rs
acceptance_checks:
  - id: multi_host
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - multi_host
      - --
      - --test-threads=1
    description: 主机 upsert/remove 请求契约与内核真注册表回路
---

多主机注册表面板（旧 HostsPanel.svelte + HostConnectDialog.svelte 核复刻）：hosts_panel.rs 走 /v1/domain/remote-hosts 内核面——主机清单（label/kind/addr/status 徽记/detail/会话列表）、会话 [attach]/[detach]（既有 attach_domain_remote_host_session 通路）、加主机表单（HostConnectDialog 核：id/label/addr/kind，upsert 全量 HostRecord 报文）、移除主机（DELETE 路由，request_json 直调）。写操作后台单飞、完成即刷新；请求组装纯函数入测。状态徽记四态（connecting/connected/disconnected/error）i18n。暂缓（如实）：SharedWorkspaceSurface/dock region 共享工作区（待共享工作区语义轮）、主机凭据/TOTP 注入（kernel 侧信任面，禁经 UI 直传）、会话实连代理（attach 仅内核注册表转移，传输适配归内核）。验收=multi_host（请求契约纯测+真内核 upsert→清单→attach 校验→remove 回路）。affects 按 CHG-070 先例于 apply 后补登记。
