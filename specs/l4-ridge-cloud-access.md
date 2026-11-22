---
id: L4-RIDGE-CLOUD-ACCESS
level: L4
title: ridge-cloud 接入：账号与设备面
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/cloud_panel.rs
  - packages/ridge-gui/src/hosts_panel.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/multi_host.rs
  - packages/ridge-gui/src/lib.rs
test_targets:
  - packages/ridge-gui/tests/multi_host.rs
acceptance_checks:
  - id: ridge_cloud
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
    description: 云请求契约/响应解析纯测 + 内核 cloud_http 边界真回路
---

ridge-cloud 接入（用户首务：remote 连接/云接入缺如）：cloud_panel.rs 走内核 cloud_http 代理（9527127.xyz 白名单）实现旧 apiClient 契约——POST /auth/login（email/password→token+user）、GET /me、POST /me/checkin、GET /devices（DeviceDto 含 online）；账号卡（登录/签到/登出）+ 设备清单（在线徽记）+ 设备一键登记为远端主机（remote-hosts upsert，kind=Remote，addr={id}.9527127.xyz 公网入口）。token 落 %LOCALAPPDATA%/ridge-gui/cloud-auth.json（仓外，绝不入库）。请求组装/响应解析/设备→主机映射纯测；真内核回路测 cloud_http 域名白名单边界（越域拒）。暂缓（如实）：WebRTC 会话建立（cloud manager ensure_online 接入，下一轮）、共享工作区面（workspace-shares 契约族）。验收=ridge_cloud。affects 按 CHG-070 先例于 apply 后补登记。
