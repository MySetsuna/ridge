# UI 基础层地基重构建议（ridge-gui / egui）

本文件是 CHG-204 产出的现状评估与模块化设计建议报告，描述 `packages/ridge-gui` 的工具系统、点击系统、窗口 resize 系统现状，借鉴 Svelte/React 的单向数据流、批量提交与聚合事件思想，给出接口化、模块化的地基重构路线。它是**建议与路线图**，不是权威契约；权威需求仍以根目录 [specs](../../specs/) 为准，落地须逐阶段走 SpecTree 变更流程。

## 1. 范围与方法

- **范围**：仅 `packages/ridge-gui`（egui Rust 桌面壳）。聚焦三套“工具系统”：面板/活动栏切换、命令与快捷键、`ui_kit` 控件库；以及点击/上下文菜单、窗口与 resize 两条横切链路。
- **方法**：对 `app.rs`、`titlebar.rs`、`settings.rs`、`main.rs`、`workspace*.rs` 做静态盘点（file:line 可复核），识别耦合点与重复路径，再对照 Svelte（runes 单向数据流、`$state`/`$derived` 批量刷新）与 React（声明式注册、聚合事件、受控状态）的设计思想提出目标架构。
- **不覆盖**：kernel、协议、Remote 生命周期等运行时语义；这些已有 10/20/30 号导览文件负责。

## 2. 现状盘点

### 2.1 命令与快捷键系统

- `RidgeApp`（`app.rs:202` 起）已膨胀到 **3287 行文件中的巨型结构体**，热点配置与执行全部内联在 `ui()`（`app.rs:2245` 起，约 1040 行）里。
- 可配置快捷键只有 **5 条**：默认键位在 `settings.rs:50-55`（`split_horizontal` / `split_vertical` / `close_pane` / `toggle_git` / `toggle_search`），消费循环在 `app.rs:2257-2279`，`match action` 字符串分发。
- 但 `ui()` 内另有**约 10 段硬编码按键**绕过 keymap：`Ctrl+B`（`app.rs:2298`）、`Ctrl+F`（`app.rs:2302`）、`Ctrl+Shift+C`（`app.rs:2309`）、`Ctrl+C`（`app.rs:2328`）、`Ctrl+P`/`Ctrl+Shift+P`（`app.rs:2336-2339`）、`Shift+PageUp/PageDown`（`app.rs:2348`、`app.rs:2358`）、`Ctrl+Shift+R`（`app.rs:2368`）、`COMMAND+P`（`app.rs:2530`）等。两套路径无法统一重绑定，也无法统一做“终端聚焦时禁用”的上下文门控。
- 动作类型分散：`BodyAction`（`app.rs:62`，8 个变体）只服务终端右键菜单；面板切换靠 `SidebarSection` 枚举 + 字符串动作名；没有一个统一的 `CommandId → run()` 注册表。
- 菜单快捷键显示已有正确地基：`menu_item_label`（`app.rs` 附近，CHG-189）按真实 keymap 拼接提示，但提示数据源仍是 `settings.keymap` 的 5 条子集。

### 2.2 面板/活动栏工具系统

- 侧栏由 `open_sidebar(section)`（`app.rs:1585-1633`）打开，但它**混入了服务生命周期副作用**：按 section 现场 `git.refresh()`、`hosts_service.refresh()`，甚至惰性构造 `CommuneService`/`TopologyService`/`HistoryService`（`app.rs:1601-1630`）。UI 切换动作直接拥有服务创建权，是典型的方向倒置（UI → 服务构造），违背“服务由 kernel/启动期拥有、UI 只发意图”的既有分层。
- 面板可见性散落为 `show_*` 布尔字段：**6 个死字段**（`show_git`、`show_search_panel`、`show_hosts`、`show_commune`、`show_ws_sidebar`、`show_explorer`，`app.rs:225`、`248`、`255`、`305`、`342`、`348` —— 仅声明与两处初始化，全仓无读取）；活字段（`show_search`/`show_md`/`show_ed`/`show_diff`/`show_quick_open`）各自在 `ui()` 不同段落里读改，没有单一状态源。
- 新增一个面板需要同时改：字段、初始化、`open_sidebar` 分支、渲染分支、可能还有键位与菜单 —— 5 处以上同步修改。

### 2.3 点击与上下文菜单系统

- 全仓 `context_menu` 调用各自为政，每个菜单项手动 `ui.close()`：`app.rs:1068-1091`（终端体，6 次 `close`）、`app.rs:2623-2627`、`app.rs:2905-2912`、`app.rs:3110-3134`、`app.rs:3233-3241`。
- **合成热点复制**：splitter 右键菜单用 `Rect::from_center_size(pos, 28×28)` 造一个临时 interact 点（`app.rs:2902-2916` 与 `app.rs:3224-3242` 两份几乎相同的实现），菜单逻辑（split right / split down + `close`）重复三处。
- ESC 关闭散落：如 `app.rs:2648` 单独 `key_pressed(Escape)` 处理，与 `egui` 自身的菜单栈、各 `ui.close()` 之间没有统一的“顶层遮罩/点外关闭”协议。
- 点击系统没有栈概念：谁是“当前活动浮层”（菜单、quick open、diff 覆盖层）由各处布尔字段隐式表达，互斥关系靠约定不靠类型。

### 2.4 窗口与 resize 系统

- 无边框窗口在 `main.rs:95` `with_decorations(false)`；自绘标题栏 `titlebar.rs`：
  - 窗口拖拽：`titlebar.rs:74-81`，`Sense::click_and_drag` + `ViewportCommand::StartDrag`。
  - 窗口控件：`titlebar.rs:85-93` 仍是**文字字符按钮** `✕` / `▢` / `—`（非图标、无 hover 态、无无障碍标签）。
  - **没有双击最大化**：`double_clicked` 全仓只用于 tab/pane（`app.rs:1038`、`app.rs:3064`、`workspace_sidebar.rs:65`、`workspace_tabs.rs:73`），标题栏空白区无此逻辑。
- **无边框窗口没有边缘 resize**：全仓无 `StartResize`/`ViewportCommand::StartResize`，8 个窗口边缘/四角的 hit 区与光标形态完全缺失 —— 无边框窗口在 OS 层不提供装饰 resize，用户目前**无法通过拖边改变窗口大小**（只能最大化或恢复）。这是当前最实质的功能缺口。
- 内部布局 resize 双输入路径并存：
  - legacy 路径：`splitter_at` 命中 + 直接 `drag_splitter`（`app.rs:2899-2921`，依赖全局 pointer 位置）。
  - 新路径（CHG-201）：每 pane 内缘 `Sense::drag` 热区（`app.rs:3191-3220`），拖动时再反查 `splitter_at`。
  两套都在跑，语义（命中判定、拖动起点）不完全一致，且每帧为每个 pane 造 2 个 interact。
- 窗口状态（最大化/还原几何）由 `ViewportCommand` 即时命令驱动，无统一 `WindowCoordinator` 记录“还原矩形 → 最大化 → 捕捉窗口”等状态机。

### 2.5 `ui_kit` 控件库与已有地基

- `ui_kit.rs` 已提供图标、按钮、风格（`apply_style`，`app.rs:2255`）、`menu_item_label` 等复用件；`i18n::t` 统一文案。
- **值得保留的正面资产**：
  - `PaneFramePlan`（`app.rs:53`，构建于 `app.rs:848`，`term_postlude` 消费于 `app.rs:1129`，在 `app.rs:3186-3188` 汇聚 resizes/stdin/menu）——一帧内先收集、后执行的雏形，正是“批量提交”的现有落点。
  - `drain_events`（`app.rs:2104`、`app.rs:2248`）与 `poll_services`（`app.rs:1225`、`app.rs:1335`、`app.rs:2694`）：事件与服务轮询已有明确节拍。
  - 防抖/节流既有约定（150ms/400ms/2s 三档，见 `settings`/服务层）。
  - 测试地基：**141 个测试**（87 个含测试的文件），另有 `artifacts/perf-baseline.json` 性能基线。

### 2.6 数据流现状小结

当前是**双向、内联、即席**的数据流：`ui()` 一边读状态一边改状态，副作用（服务刷新、构造、设置落盘 `settings_dirty_at`）散在读改路径上。Svelte/React 的经验表明：渲染期间的同步副作用 + 隐式共享可变状态，是复杂度与帧时间随 UI 规模超线性增长的主因。

## 3. 耦合诊断

| # | 症状 | 证据 | 后果 |
| --- | --- | --- | --- |
| D1 | God file / God struct | `app.rs` 3287 行；`RidgeApp` 上百字段（含 6 死字段） | 任何面板/键位改动都要动核心文件，冲突与回归面大 |
| D2 | `ui()` 巨型函数 | `app.rs:2245` 起约 1040 行、20+ 职责 | 热键、菜单、布局、服务轮询交织，难以单测 |
| D3 | 快捷键双轨制 | keymap 5 条（`app.rs:2257`）+ ~10 段硬编码 | 无法统一重绑定/门控，设置页与实际不符 |
| D4 | UI 拥有服务构造权 | `open_sidebar` `app.rs:1601-1630` | 分层倒置，面板切换行为不可测试 |
| D5 | 菜单/关闭逻辑复制 | 3 处 splitter 菜单、5 处 `ui.close()` | 行为漂移（一处修、两处忘） |
| D6 | resize 双路径 | `app.rs:2899` legacy vs `app.rs:3191` CHG-201 | 命中/手感不一致，后续改一处破一处 |
| D7 | 窗口边缘 resize 缺失 | 全仓无 `StartResize`；`main.rs:95` 无边框 | 基本可用性缺口（见 D7 修复属 P1） |
| D8 | 隐式浮层互斥 | 各 `show_*` 布尔 + 分散 ESC | 浮层叠放/点外关闭无统一协议 |

## 4. 设计原则（借鉴 Svelte / React）

1. **单向数据流**：UI 只发意图（`Intent`/`Command`），状态变更集中在 store，渲染只读派生值。对应 Svelte runes 的 `$state → $derived`、React 的 `setState` 单一来源。
2. **声明式注册**：面板、命令、快捷键、右键菜单项均为**注册表条目**（`register_panel` / `register_command`），新增功能 = 注册 + 实现，不改核心 match。借鉴 React 组件注册与 VS Code `contributes`。
3. **批量提交（batching）**：一帧内收集意图，帧末统一提交一次（复用并推广 `PaneFramePlan`），避免渲染中途改状态导致的半帧不一致与重复刷新。
4. **聚合事件（event aggregation）**：点击、ESC、点外、拖拽统一进入“输入/浮层栈”仲裁，而不是每个 widget 自己 `close()`。借鉴 React 合成事件与 Svelte 的事件转发。
5. **副作用外置**：服务刷新、构造、落盘只发生在 intent 的 reducer/executor 中，渲染路径零副作用（对应 `$effect` 只在声明处运行）。
6. **可测性优先**：状态机与注册表是纯数据/纯函数，可在无 egui context 下单测；渲染层保持薄。

## 5. 目标架构：`src/foundation/` 六模块

```
packages/ridge-gui/src/foundation/
├── mod.rs        # 对外门面，装配顺序固定
├── command.rs    # 命令注册表 + 快捷键绑定 + 上下文门控
├── tool.rs       # 面板/活动栏注册表（声明式）
├── overlay.rs    # 浮层栈：菜单/quick open/ESC/点外关闭仲裁
├── drag.rs       # 通用拖拽控制器（splitter、slider、窗口移动共用）
├── resize.rs     # 尺寸协调器：内部 split + 窗口边缘 resize
└── frame.rs      # FrameQueue：本帧意图收集 → 帧末批量提交
```

接口草图（示意，落地时按仓库风格调整）：

```rust
// command.rs —— 命令即数据
pub struct CommandDef {
    pub id: &'static str,               // "app.split_horizontal"
    pub title_key: &'static str,        // i18n key
    pub default_binding: Option<Hotkey>,
    pub when: fn(&AppContext) -> bool,  // 终端聚焦/面板存在性等门控
    pub run: fn(&mut AppContext, &mut IntentSink),
}

pub struct CommandRegistry { defs: Vec<CommandDef>, bindings: BTreeMap<Hotkey, CommandId> }
impl CommandRegistry {
    pub fn register(&mut self, def: CommandDef);
    pub fn poll_input(&mut self, input: &egui::InputState, ctx: &AppContext, sink: &mut IntentSink);
    pub fn label_for(&self, id: &str) -> Option<String>; // 菜单真实快捷键提示
}

// tool.rs —— 面板即注册项，不再有 show_* 字段
pub struct PanelDef {
    pub id: PanelId,                    // Explorer / Git / Search / Hosts / Agents …
    pub icon: ui_kit::Icon,
    pub default_section: bool,
    pub on_show: fn(&mut AppContext),   // 只发意图，不构造服务
    pub render: fn(&mut egui::Ui, &mut AppContext),
}
pub struct PanelRegistry { defs: Vec<PanelDef>, active: Option<PanelId> }

// overlay.rs —— 浮层栈替代散落布尔
pub struct OverlayStack { stack: Vec<OverlayId> }
impl OverlayStack {
    pub fn push(&mut self, id: OverlayId);
    pub fn on_escape(&mut self);        // 关顶层
    pub fn on_pointer_outside(&mut self, pos: Pos2, hit: &dyn Fn(OverlayId) -> bool);
    pub fn is_open(&self, id: OverlayId) -> bool;
}
// context_menu 统一经 overlay::menu(id, ui, |items| …)，内部负责 close 语义

// drag.rs —— 单一拖拽状态机，替代 legacy + CHG-201 双路径
pub enum DragKind { Splitter(PathId), WindowMove, Edge(EdgeHit) }
pub struct DragController { active: Option<DragKind>, origin: Pos2 }
impl DragController {
    pub fn begin(&mut self, kind: DragKind, pos: Pos2);
    pub fn update(&mut self, pos: Pos2, sink: &mut IntentSink);
    pub fn end(&mut self);
}

// resize.rs —— 内部与窗口边缘统一
pub struct ResizeCoordinator { /* splitter 几何、窗口边缘 hit 区、捕捉状态 */ }
impl ResizeCoordinator {
    pub fn window_edge_hits(&self, rect: Rect, cursor: Pos2) -> Option<(EdgeHit, CursorIcon)>;
    pub fn start_window_resize(&self, ctx: &egui::Context, edge: EdgeHit); // → ViewportCommand::StartResize
    pub fn apply_split(&mut self, path: &PathId, delta: f32);
}

// frame.rs —— 批量提交（推广 PaneFramePlan）
pub struct FrameQueue { intents: Vec<Intent> }
impl FrameQueue {
    pub fn push(&mut self, intent: Intent);      // 渲染期只收集
    pub fn flush(&mut self, app: &mut AppContext); // 帧末统一执行、统一落盘节流
}
```

`RidgeApp` 相应收敛为：`foundation` 六件套 + kernel/服务句柄 + 少量真正的视图态（滚动位置、选中项）；`show_*` 字段全部由 `PanelRegistry.active` 取代。

## 6. 路线图（P0–P6，每阶段一个 CHG）

| 阶段 | 内容 | 关键验收 | 风险 |
| --- | --- | --- | --- |
| **P0 基线固化** | 记录当前 141 测试与 perf-baseline；补 `app.rs` 结构体检测试（行数/字段数上限告警，不阻断） | `npm test`/`lint`/`typecheck` 全绿；基线入档 | 无行为变更 |
| **P1 命令注册表** | 新建 `foundation/command.rs`；5 条 keymap + ~10 段硬编码热键全部迁入注册表；`menu_item_label` 改读注册表 | 所有现有快捷键行为不变；新增“键位可重绑”用例；硬编码 `consume_key` 归零（除输入框内） | 需梳理每条硬键的上下文门控 |
| **P2 面板注册化** | `foundation/tool.rs`；删除 6 个死 `show_*`；`open_sidebar` 拆成“切换意图 + 服务 executor”，UI 不再构造服务 | 面板增删只改注册表一处；服务惰性构造有单测 | 触及 AGENTS 分层约定，需在 CHG 里写明 |
| **P3 浮层与点击栈** | `foundation/overlay.rs`；5 处 `context_menu`、3 处 splitter 菜单、ESC 逻辑统一；菜单项不再手写 `ui.close()` | 点外关闭/ESC 层级有表驱动测试 | 视觉回归，需手动过一遍全部菜单 |
| **P4 拖拽与 resize 合一** | `foundation/drag.rs` + `resize.rs`；删除 legacy splitter 路径（`app.rs:2899-2921`）；**补窗口 8 边缘 `StartResize`、光标形态、双击标题栏最大化** | 嵌套分屏手感不回退；无边框窗口可拖边缩放（新功能） | 平台差异（Win/macOS hit 区） |
| **P5 FrameQueue 批量提交** | `foundation/frame.rs` 推广 `PaneFramePlan`：渲染期零副作用，`flush` 统一执行 + `settings_dirty_at` 节流 | 同场景帧时间不劣于 perf-baseline；中途状态一致性测试 | 需逐条搬移副作用，改动面最大 |
| **P6 God struct 拆片** | `RidgeApp` 按域拆为 6–8 个 state slice（panel/overlay/hotkey/window/services/view/…），`ui()` 拆为每域一个 `fn` | 文件行数与字段数体检转绿；`ui()` 单函数 < 200 行 | 纯重构，靠 P1–P5 的测试网兜底 |

依赖关系：P1、P2 可并行；P3 依赖 P1（菜单项走命令）；P4 依赖 P3（边缘 hit 与浮层仲裁）；P5 依赖 P1–P4（意图已有统一载体）；P6 收尾。

## 7. 性能与扩展性清单

性能（以 `artifacts/perf-baseline.json` 为基线，每阶段对比）：

- [ ] `ui()` 内热键轮询 O(热键数) 不随面板数增长（P1 后）。
- [ ] 每 pane 每帧 2 个 `interact` 热区收敛为 `ResizeCoordinator` 单点命中计算（P4）。
- [ ] 渲染路径零服务刷新、零设置写入；`settings_dirty_at` 节流只在 `flush`（P5）。
- [ ] 无死字段、无每帧字符串拼接（`menu_item_label` 缓存，P1）。
- [ ] 拖拽期间仅重算受影响 pane 几何（`PaneFramePlan` 已有 resizes 通道，P4/P5 强化）。

扩展性（“新增 X 要改几处”）：

- [ ] 新增面板：1 处注册（P2 后），现状 ≥5 处。
- [ ] 新增快捷键动作：1 处注册 + 默认键位（P1 后），现状 keymap、match、菜单三处。
- [ ] 新增右键菜单项：1 个条目 + 命令 id（P3 后），现状每菜单手写按钮与 `close`。
- [ ] 新增拖拽交互：声明 `DragKind` 分支（P4 后），现状各自 `interact`+手写拖动。
- [ ] 新增浮层：入栈即获得 ESC/点外关闭（P3 后），现状各自处理关闭。

## 8. 风险与门禁

- **流程**：本报告为建议；P0–P6 每阶段须独立走 change → propose → apply → approve → lock → build → verify → complete，代码改动仅限当期 lock 的 `allowedPaths`（`stc verify` 强制）。
- **门禁**：每阶段 handoff 前跑 `npm test`、`npm run lint`、`npm run typecheck`，以及文档门禁 `node scripts/check-architecture-docs.mjs`。
- **主要风险**：
  1. P1 迁移硬编码热键时遗漏上下文门控 → 快捷键在输入框内误触发；用“门控矩阵”测试覆盖。
  2. P2 把服务构造搬出 `open_sidebar` 时破坏惰性初始化时序 → 服务 executor 单测 + 现有 141 测试兜底。
  3. P4 窗口边缘 resize 的平台行为差异（Windows 捕捉、macOS 不可用装饰）→ 按 `cfg(target_os)` 隔离并写入手动验收清单。
  4. P5 搬移副作用引入“意图丢失/执行两次”→ FrameQueue 增加幂等与顺序断言测试。
- **归档约定**：被替代的 legacy 路径（如双 splitter 输入）在对应 CHG 中以注释指向新实现说明，不直接删除历史记录（遵循“归档不删除”仓库规则）。
