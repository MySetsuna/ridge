---
id: L4-POINTER-CANCEL-RELEASE
level: L4
title: 指针取消的按钮释放回路
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/input.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/tests/input_protocol.rs
test_targets:
  - packages/ridge-gui/tests/input_protocol.rs
acceptance_checks:
  - id: pointer_cancel
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - input_protocol
      - --
      - --test-threads=1
    description: 指针取消释放手势纯测回归
---

指针取消的按钮释放回路（交互契约 8 补全）：指针在按住状态下被取消（PointerGone/离开窗口）时，TUI 鼠标上报模式下必须补发按钮释放，否则应用侧粘滞按住（旧 manager.ts pointerCancelListener→force release 的语义）。PointerSnapshot 增 cancelled 位，report_gestures 在 cancelled 且有持键时合成释放手势；app 侧从 egui Event::PointerGone 采集该位。纯测：取消帧产生释放、正常帧不重复。验收=pointer_cancel。affects 按 CHG-070 先例于 apply 后补登记。
