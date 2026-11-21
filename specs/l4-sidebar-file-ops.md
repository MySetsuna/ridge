---
id: L4-SIDEBAR-FILE-OPS
level: L4
title: 侧边栏功能全量：资源器文件操作
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/explorer.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/tests/explorer.rs
test_targets:
  - packages/ridge-gui/tests/explorer.rs
acceptance_checks:
  - id: explorer_file_ops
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
    description: 文件操作契约纯测 + 内核真增删改回路
---

侧边栏功能全量一（勘察清单 B files 节）：资源器行右键升全——新建文件/文件夹（行内命名，Enter 提交/Esc 取消）、行内重命名、删除（confirm 闸先问后删，接 CHG-180 对话框）、剪切/复制/粘贴（应用内剪贴板缓冲 + 内核 copy_path/move_path）、在文件夹中搜索（跳搜索分区并带 include glob）。写操作全走 /v1/domain/commands 有限枚举（create_file/create_directory/rename_path/delete_path/copy_path/move_path——禁任意 argv），后台单飞、完成即刷新树；请求组装纯函数入测。真内核回路测：建文件/目录→树可见→重命名→剪切粘贴→删除→树净。暂缓（如实）：多选拖拽/OS 文件拖放（待拖拽系统轮）、Reveal in OS（待系统集成）、多列 per-cwd 资源器（待多根轮）。验收=explorer_file_ops。affects 按 CHG-070 先例于 apply 后补登记。
