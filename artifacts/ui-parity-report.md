# Ridge UI 对照验收矩阵（旧栈 → 全 Rust 新壳）

> CHG-181（BUILD-f45c36871afd）· 对照基线：tauri 期 `src/lib/components/` 40+ 组件与
> `src/routes/+page.svelte` 壳 · 新壳：`packages/ridge-gui`（egui + wgpu，渲染核复用
> ridge-term）。状态三态：**复刻**（功能对等落地）、**优化**（对等且有改进）、
> **暂缓**（如实未装，注明归属轮）。证据指针为窄证据测试套件或 CHG 号。

## 布局与工作区

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| RidgePane | 复刻 | pane 头+终端体（draw_pane_body 同源） | CHG-169/178, tests/desktop_parity.rs |
| SplitContainer | 优化 | workspace.rs 分栏树+拖拽钳 64px+去抖 resize | CHG-146/171, tests/workspace_layout.rs |
| WorkspaceTabs | 复刻 | 标签切/双击改名/×关/＋/徽记/右键 | CHG-169/172, tests/workspace_manager.rs |
| WorkspaceSidebar | 复刻 | 清单切/改名/save/关 | CHG-169 |
| ContextMenu | 复刻 | pane 头/资源器行/标签右键菜单 | CHG-172, tests/titlebar.rs |
| 无头窗自定义 header | 复刻 | titlebar 拖拽/窗控/标签同居 | CHG-172, tests/titlebar.rs |
| dock 拖放 | 复刻 | move_pane 边缘重分栏/中心互换 | CHG-177, tests/pane_dock.rs |

## 资源器

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| Explorer / FileTree | 复刻 | fs.list 分页树/懒展开/load more/gitignore 灰显 | CHG-170, tests/explorer.rs |
| QuickOpen | 复刻 | 模糊过滤弹层（Ctrl+P） | CHG-170, tests/quick_open.rs |
| explorerPaste | 暂缓 | 粘贴写盘走 fs 写路由轮 | — |

## 编辑器

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| FileEditor / EditorWindow | 复刻 | syntect 高亮多行编辑/查找替换 | tests/editor_roundtrip.rs, editor_replace.rs |
| DiffEditorModal | 复刻 | diff_view 行内 diff 底色 | CHG-166, tests/diff_view.rs |
| MarkdownPreview | 复刻 | markdown_view 渲染 | tests/markdown_view.rs |
| 崩溃恢复 | 优化 | editor_recovery 原子存档+净退清档 | CHG-168, tests/editor_recovery.rs |
| ImagePreviewOverlay | 暂缓 | 待纹理管线轮 | — |

## Git / SCM

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| SourceControl（暂存/提交/分支） | 复刻 | 逐文件 stage/unstage、提交框+amend、checkout | CHG-174, tests/git_panel.rs（真仓回路） |
| GitGraph | 复刻 | gitGraphLayout 全量移植（lane/贝塞尔/色板） | CHG-174, tests/git_graph.rs（8 断言移植） |
| PaneGitPill | 复刻 | 分支+差异丸、checkout 下拉、打开 SCM | CHG-177, tests/pane_dock.rs |
| PaneDiffPill | 优化 | 差异计数并入 git 丸 | CHG-177 |
| PaneRepoSwitcher / PaneShellSwitcher | 暂缓 | 待多根语义与 HostCommand 携 program 契约 | — |

## 搜索

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| SearchSidebar | 复刻 | 查询/替换/三开关/双 glob/无效 glob 红显/按文件分组 | CHG-175, tests/search_view.rs（真回路含替换） |
| SearchModal | 优化 | 同面板 text/filename 双模承接（Ctrl+Shift+F） | CHG-175 |

## 设置

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| SettingsPanel | 复刻 | 外观/语言/字体/终端四分区 | CHG-173/176, tests/settings_center.rs |
| CustomThemeModal + customTheme | 复刻 | 34 色键/六分组/alpha/实时预览/CRUD | CHG-173, tests/settings_center.rs |
| LangSwitch | 复刻 | zh/en 分段切换+持久化 | CHG-176, tests/i18n.rs |
| Toggle | 暂缓 | 待 remote/agents 分区（有真调用方再立件） | — |
| 字体/回滚/默认 cwd | 复刻 | live 重网格重栅格/新 pane 生效/沙箱钳制 | CHG-173, tests/settings_store.rs |

## 多主机

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| HostsPanel | 复刻 | 主机清单/四态徽记/会话 attach-detach/移除 confirm 闸 | CHG-179/180, tests/multi_host.rs（真注册表回路） |
| HostConnectDialog | 复刻 | 加主机表单→upsert 全量 HostRecord | CHG-179, tests/multi_host.rs |
| SharedWorkspaceSurface / DockRegionPicker | 暂缓 | 待共享工作区语义轮 | — |

## 交互件

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| RidgeDialog | 复刻 | alert/confirm 状态机（先问后删） | CHG-180, tests/dialog_toast.rs |
| WindToast | 复刻 | info/success/error 右下堆叠+3s 自动消隐 | CHG-180, tests/dialog_toast.rs |
| DevIssueDialog | 暂缓 | 开发期工具，非产品面 | — |
| SidebarPluginRegion | 暂缓 | 插件区语义待定 | — |

## 移动端 / i18n

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| 移动壳（MainApp/TopBar） | 复刻 | <640px 底部导航+单列分区+pane 切换行 | CHG-178, tests/mobile_layout.rs |
| 移动端远控附加（更新提示/条件保存/agent 徽记） | 暂缓 | 待远控 Web 发布轮与 Commune 深化 | — |
| i18n（$lib/i18n） | 复刻 | zh/en 双目录+占位符对等+t_fmt | CHG-176, tests/i18n.rs |

## 基础链路（用户实测修复项）

| 项 | 状态 | 证据 |
| --- | --- | --- |
| pane 接 PTY / 内核守卫全生命周期 | 修复 | CHG-168, tests/desktop_parity.rs |
| resize 支持且不断流（去抖+钳制） | 修复 | CHG-171, tests/desktop_parity.rs |
| CJK 字形（方框问号） | 修复 | CHG-171, tests/term_glyph.rs |
| 新工作区接 PTY（纪元归属） | 修复 | CHG-171, tests/desktop_parity.rs |
| 渲染核复用 ridge-term（单 GpuContext/帧库） | 复刻 | CHG-158, tests/render_composite.rs |

## 聚合回归

全量证据套件：`cargo test -p ridge-gui -- --test-threads=1`（38 套）；
仓库闸门：`npm test`（2299）、`npm run lint` / `npm run typecheck`（0 err）；
wasm 双构建 `cargo check -p ridge-gui --target wasm32-unknown-unknown` 绿。

**对照实测指引**：新壳 `./target/debug/ridge-gui.exe`（无头窗，zh 默认）；
旧栈并行可跑（`npm run dev` / tauri dev）逐面对照。暂缓项均有归属轮，
未装死控件、未假绿。
