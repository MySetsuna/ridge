---
id: L4-SETTINGS-CENTER
level: L4
title: 设置中心与自定义主题
status: DRAFT
lifecycle: PLANNED
parent: L3-EGUI-CLIENT-RUNTIME
code_targets:
  - packages/ridge-gui/src/settings.rs
  - packages/ridge-gui/src/theme_model.rs
  - packages/ridge-gui/src/settings_panel.rs
  - packages/ridge-gui/src/custom_theme_modal.rs
  - packages/ridge-gui/src/toggle.rs
  - packages/ridge-gui/src/app.rs
  - packages/ridge-gui/src/term_view.rs
  - packages/ridge-gui/src/editor.rs
  - packages/ridge-gui/src/lib.rs
  - packages/ridge-gui/tests/settings_center.rs
  - packages/ridge-gui/tests/settings_store.rs
test_targets:
  - packages/ridge-gui/tests/settings_center.rs
  - packages/ridge-gui/tests/settings_store.rs
acceptance_checks:
  - id: settings_center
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
    description: 主题模型映射/表单组装/栅格与 cwd 判定纯函数回归
  - id: settings_store
    command:
      - cargo
      - +stable
      - test
      - --locked
      - -p
      - ridge-gui
      - --test
      - settings_store
      - --
      - --test-threads=1
    description: 设置持久化 schema v2 前向兼容回归
---

设置中心（旧 SettingsPanel.svelte + CustomThemeModal.svelte 全量复刻，可优化）：模态面板左栏分区导航（外观/字体/终端），右栏表单。外观=主题卡片网格（预览色条+在用徽记+自定义主题编辑/删除+新建卡片）与自定义主题编辑器（命名/明暗基底/基于已有主题/18 核心色分组取色+16 ANSI 进阶区+alpha 键/实时预览/保存即启用）。主题即时应用：dark→Visuals::dark、light→Visuals::light、custom→按色键映射重建 Visuals（bg/bg-raised/surface/border/fg/fg-muted/accent 等）并经 Theme::apply_partial 落终端 palette（term-bg/tui-bg/fg/ansi 16 色）。字体区：终端字号滑杆（cell_metrics(字号) 重网格+共享 GpuContext set_font_config 全 pane 即时重栅格化）、编辑器字号（FontId::monospace 逐件生效）、回滚行数（新 pane 生效，如实标注）。终端区：默认 cwd（absolute 且在 FS root 内方生效，否则回退当前目录——纯函数 effective_spawn_cwd）。Toggle 为可复用开关件。持久化 schema v2：主题/自定义主题/字号/回滚/cwd 全量入 settings.json，未知字段前向保留，v1 文件平滑载入。暂缓（如实不装）：shell 覆盖（待 HostCommand 携 program 的契约轮）、IME 模式（egui 原生 IME）、remote/智能体/调试区（待多主机与 Commune 轮）、主题背景图与 loader 色（待纹理管线）。
