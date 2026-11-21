---
id: L4-DIALOG-TOAST
level: L4
title: 对话框与轻提示
status: LOCKED
lifecycle: ACTIVE
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/dialog_toast.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/i18n_catalog.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/dialog_toast.rs
test_targets:
  - packages/ridge-gui/tests/dialog_toast.rs
acceptance_checks:
  - id: dialog_toast
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - dialog_toast
      - --
      - --test-threads=1
    description: 对话框状态机/轻提示队列纯模型回归
---

对话框与轻提示（旧 RidgeDialog.svelte + WindToast.svelte 复刻）：dialog_toast.rs 提供 alert/confirm 模态状态机（确认/取消/Esc=取消、结果回执）与轻提示队列（info/success/error 三型、右下角堆叠、到期自动消隐、纯时间线模型可测）。真调用方接线：多主机移除走 confirm 闸（破坏性操作先问，取消即中止）、写操作完成（主机 upsert/remove/attach-detach、git checkout）推 toast 回执。i18n 文案入目录。暂缓（如实）：RidgeDialog 通用表单变体（现需 alert/confirm 两型即够）、toast 点击动作/持久化。验收=dialog_toast（状态机/队列纯测）。affects 按 CHG-070 先例于 apply 后补登记。
