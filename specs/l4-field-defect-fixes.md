---
id: L4-FIELD-DEFECT-FIXES
level: L4
title: 实测缺陷修复：状态/主题/git/编辑器/输入隔离
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/main.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/tests/settings_center.rs
  - packages/ridge-gui/tests/desktop_parity.rs
test_targets:
  - packages/ridge-gui/tests/settings_center.rs
acceptance_checks:
  - id: field_fixes
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - settings_center
      - --
      - --test-threads=1
    description: 根解析/主题映射纯测回归（含既有全套）
---

实测缺陷修复（用户五报，逐根因）：(1) 状态处理——内核 data_dir 原为随机 TEMP 目录（每次启动状态尽失），改稳定 %LOCALAPPDATA%/ridge-gui/data；(2) 主题注入——终端主题/字号在宿主诞生时即注入（原仅设置变更后才注入，开机即默认）；(3) git 未接入——GitService/资源器根原指向 TEMP/current_dir（快捷方式启动=安装目录），改统一工作区根解析 resolve_fs_root（default_cwd→current_dir），应用持根、git/资源器同源；(4) 点文件不开编辑器——open_editor_path 未置 show_ed，补置；(5) 输入隔离——侧栏输入与终端键流互串（TextEdit 后事件仍喂 PTY），按 wants_keyboard_input 闸断：文本编辑聚焦时键流只归编辑器，失焦归 PTY。纯测：resolve_fs_root 三段优先级。验收=field_fixes。affects 按 CHG-070 先例于 apply 后补登记。
