---
id: L4-EDITOR-DIFF-ENGINE
level: L4
title: 编辑器与比较器自研
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/diff_engine.rs
  - packages/ridge-gui/src/editor.rs
  - packages/ridge-gui/src/diff_view.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/diff_engine.rs
  - packages/ridge-gui/src/app.rs
test_targets:
  - packages/ridge-gui/tests/diff_engine.rs
acceptance_checks:
  - id: diff_engine
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - diff_engine
      - --
      - --test-threads=1
    description: Myers 差分/词级差分/括号配对纯测（含 CJK 与超 LCS 截断规模）
---

编辑器与比较器自研（用户指令：无合用公共件则自行实现）：(1) diff_engine.rs——Myers 行差分（O(ND)，无旧 LCS 1500 行截断）+行态推导（Added/Changed/Deleted 且替换成对）+词级 intraline 差分（CJK 按字符、拉丁按词）；纯函数全覆盖测（相等/插/删/替换对/2000 行规模/CJK）。(2) 编辑器 chrome 自研——行号槽（无换行布局行高精确对齐，自有 ScrollArea 同滚）、括号配对高亮（光标处括号双向定位，layouter 底色）、当前行高亮；TextEdit 保编辑内核（IME/撤销/选区语义不丢）。(3) 并排比较器——diff_view 升双列（左右各自行号槽+行对齐+行内词级高亮），DiffEditorModal 语义对齐；旧行态改走 diff_engine 同源。验收=diff_engine。affects 按 CHG-070 先例于 apply 后补登记。
