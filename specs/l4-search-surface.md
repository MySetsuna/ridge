---
id: L4-SEARCH-SURFACE
level: L4
title: 全局搜索与替换
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/search_service.rs
  - packages/ridge-gui/src/search_view.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/settings.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/search_view.rs
test_targets:
  - packages/ridge-gui/tests/search_view.rs
acceptance_checks:
  - id: search_view
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - search_view
      - --
      - --test-threads=1
    description: 搜索请求契约/结果分组纯模型 + 内核真搜索替换回路
---

全局搜索与替换（旧 SearchSidebar.svelte + SearchModal.svelte 复刻）：搜索面板（右栏）含查询框/替换框、大小写/正则/全词三开关、include/exclude globs（经 text_search_diagnostics 红显无效 glob）、text/filename 双模、结果按文件分组（行号+行预览+匹配数）、点击行开编辑器（既有 open_editor_path 通路）、勾选文件 replace_in_files（ReplaceStats 回显）。请求组装为纯函数入测。后端走 /v1/domain/commands 同一 WS 命令契约（text_search/filename_search/replace_in_files/text_search_diagnostics），后台单飞不阻塞 UI。快捷键 Ctrl+Shift+F（keymap toggle_search 默认项）。真集成测：内核+fixture 树 → 三开关选项搜索 → 分组模型断言 → 勾选替换（真改盘）→ 复搜见替换串、ReplaceStats 计数吻合。暂缓（如实）：跨多根 fan-out（现单沙箱根）、搜索中进度/取消（maxResults 截断即止）、SearchModal 独立弹层（同一面板双模承接，Ctrl+Shift+F 直达）。
