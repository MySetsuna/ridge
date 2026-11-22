# Ridge UI 对照验收矩阵（旧栈 → 全 Rust 新壳）

> CHG-181 初版 · **CHG-199 刷新**（BUILD-adc5e1a6a353）· 对照基线：tauri 期
> `src/lib/components/` 40+ 组件与 `src/routes/+page.svelte` 壳 · 新壳：
> `packages/ridge-gui`（egui + wgpu，渲染核复用 ridge-term）。状态三态：
> **复刻**（功能对等落地）、**优化**（对等且有改进）、**暂缓**（如实未装，
> 注明归属轮）。

## 刷新轮入表（CHG-184–198）

| 轮 | 落点 | 状态 |
| --- | --- | --- |
| CHG-184/185 设计系统 | Tailwind 真值令牌、19 线形图标、悬停/密度/空态 | 优化 |
| CHG-186 终端能力 | KernelEvent 路由（OSC 标题三色/cwd 归一/Bell）、bracketed 门控、选词（CJK 根修）、alt 滚动、TUI 复位、Ctrl+Shift+C 等 | 复刻+甄别 |
| CHG-187 布局骨架 | 活动栏 52px+侧栏 288px 缩塌持久化+页头归一+五分区 | 复刻 |
| CHG-188 资源器文件操作 | 增删改/剪贴/定位搜索（真内核回路） | 复刻 |
| CHG-189 交互契约 | 菜单真快键（修旧假提示）、全右键、拖拽重排、git 同步条 | 优化 |
| CHG-190 编辑器/比较器自研 | Myers 差分（破 1500 截断）、行号槽/括号/当前行、并排 diff/词级高亮 | 优化 |
| CHG-192/193 矢量图标 | 文本字形清零、24 网格矢量笔画、键帽 | 优化 |
| CHG-194 Git 二 | 分支新建/批量暂存/丢弃确认/储藏面/图谱查找/提交菜单全量 | 复刻 |
| CHG-195 资源器二 | 键盘导航/多选/拖放（文件夹 move、pane 粘贴） | 复刻 |
| CHG-196 接入落区 | DockRegionPicker 四向+attach 落位 pane | 复刻 |
| CHG-197 Commune 二 | 未读徽记回传标签、历史面 i18n | 复刻 |
| CHG-198 wasm HostLink | ?kernel= → CoopLink(FetchKernelTransport)，诚实断开兜底 | 复刻 |

## 布局与工作区

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| RidgePane / SplitContainer | 优化 | 分栏树+64px 钳+去抖+dock 拖放+zoom+焦点遍历 | tests/pane_dock.rs, layout_shell.rs |
| WorkspaceTabs | 优化 | 切/改名/Save/关闭/拖拽重排/徽记 | tests/workspace_manager.rs |
| ContextMenu / 无头窗 header | 复刻 | 三面右键+真快键提示、拖拽/窗控 | tests/titlebar.rs |

## 资源器 / 编辑器

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| Explorer/FileTree | 复刻 | 树/分页/增删改/剪贴/键盘导航/多选/拖放 | tests/explorer.rs（真内核） |
| FileEditor | 优化 | syntect+行号槽+括号+当前行+崩溃恢复 | tests/editor_tabs.rs |
| DiffEditorModal | 优化 | 并排双列+词级高亮（自研 Myers） | tests/diff_engine.rs |

## Git / SCM

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| SourceControl | 复刻 | 暂存/提交/分支/批量钮/储藏/丢弃确认 | tests/git_panel.rs（真仓） |
| GitGraph | 复刻 | lane 图谱+查找条+提交菜单全量（tag/reset/cherry-pick 等） | tests/git_graph.rs, git_panel.rs |

## 搜索 / 设置 / 多主机 / 交互件

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| SearchSidebar/Modal | 复刻 | 三开关/双 glob/分组/替换（真回路） | tests/search_view.rs |
| SettingsPanel/CustomTheme/LangSwitch | 复刻 | 四分区+34 色键编辑器+双语目录 | tests/settings_center.rs, i18n.rs |
| HostsPanel/HostConnect/DockRegionPicker | 复刻 | 清单/upsert/落区接入/确认闸 | tests/multi_host.rs（真注册表） |
| RidgeDialog/WindToast | 复刻 | confirm 闸+图标轻提示 | tests/dialog_toast.rs |

## 移动端 / Web

| 旧表面 | 状态 | 新对等 | 证据 |
| --- | --- | --- | --- |
| 移动壳 | 复刻 | <640px 底栏图标导航+单列+pane 芯片 | tests/mobile_layout.rs |
| Remote Web/PWA | 部分 | wasm HostLink 传输切片已通（?kernel=）；侧栏服务 wasm 化待 R6b | tests/web_target.rs |

## 暂缓清单（归属轮）

| 项 | 归属 |
| --- | --- |
| 侧栏服务 wasm 化（explorer/git/search/hosts 浏览器化） | R6b：kernel client 浏览器化轮 |
| pane Bot 纽/成员管理/连接对话框 | ACP 会话绑定轮 |
| Git 多仓并列、图谱节点拖拽、两 commit 比较 | R2b |
| 资源器多列/pane 芯片/工作区分组头/Reveal/OS 文件拖入 | R3b/系统集成轮 |
| 共享工作区面（SharedWorkspaceSurface） | 共享语义轮 |
| PWA 打包发布、远控更新/条件保存提示 | Web 发布轮 |
| 主题背景图/壳牌 program 切换 | 纹理管线/program 契约轮 |

## 聚合回归（CHG-199 终验）

全量证据套件：`cargo test -p ridge-gui -- --test-threads=1`（45 套）；
wasm 双构建绿；仓库闸门 npm test/lint/typecheck 绿（CHG-182 归档保真）。
