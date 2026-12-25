# 096 · 原生 UI 迁移实施计划（Tauri + React → CPUI）

> **实施计划（待拍板 → M0/M1 已实施）· 2026-12-24**
> 前置文档：`094_native-ui-migration-assessment.md`（可行性评估）、`095_cpui-flow-canvas.md`（画布设计）、CPUI 0.4.3 + 右键按住补丁 + `flow_canvas` PoC（已实测）。
>
> **本轮已拍板的三条**：① 切割掉落的两片**必须保留卡片文字与内容**；② 切刀时系统光标无法隐藏可忽略；③ PoC 的切割几何修正（按矩形中心排序，干净两半）保留。
>
> 目标：把 Easy CSV 从 Tauri + React 渐进迁移到 **CPUI 原生壳 + 复用 Rust 后端**，达到功能、数据与发布链路对等后再切换主程序。

---

## 0. 结论与策略

**不搞一次性推倒重写，走「双轨渐进 + 垂直切片」：**

1. **旧版继续可发布**：`src-tauri/` + `src/`（Tauri + React）在迁移期保持可构建、可发版；只接阻断性 bugfix，新功能只进原生版。
2. **后端先抽 `easycsv-core`**：`src-tauri/src/` 的 20 个业务模块原样搬进不依赖 Tauri/CPUI 的 core crate；Tauri 只留薄命令壳，旧版继续用同一份实现，避免两套业务逻辑漂移。
3. **原生版放同仓 workspace**：新增 `crates/app`（CPUI 壳，最终二进制 `EasyCsv.exe`）；先在 `native` 分支/预发布渠道推进，不覆盖稳定版安装目录。
4. **按垂直切片交付**：先打通「打开 CSV → 预览 → 添加一个 filter → 执行 xan → 结果表 → 导出 CSV」；再攻画布、工作台、工具对话框、图表/AI/设置，最后做安装包与更新切换。
5. **切换硬门槛**：数据目录与 SQLite 完全兼容、核心功能回归通过、Windows 安装/更新链路验证、旧版可回退。

| 决策项 | 拍板/建议 | 理由 |
|---|---|---|
| UI 框架 | **CPUI 0.4.3**（含右键按住补丁） | 095 已对比 GPUI；真实控件放进缩放子树对表单/卡片更省事，PoC 已跑通 |
| CPUI 依赖方式 | 补丁先落到 fork 分支并 `rev` 锁定；同时向上游提 PR | 只靠本地 `D:\...\cpui` path 进 CI 不可复现 |
| 仓库形态 | 同仓 Cargo workspace：`crates/core` + `crates/app`，旧 `src-tauri` 暂留 | 共享测试/数据兼容代码，便于双轨对照与回退 |
| 后端 | 抽 `easycsv-core`，无 `tauri` / 无 `cpui` | 业务模块 ~1.7 万行直接复用 |
| 画布 | 按 095 三层结构 + PoC 切刀实现 | 右键连线/切割/真实控件均已验证 |
| 切割保留文字 | **离屏快照 + 软件旋转/多边形裁剪成 Bitmap**（§5.4） | CPUI 0.4.3 不能旋转/多边形裁剪真实控件子树，这是唯一能 1:1 保留卡片文字与样式的可行路径 |
| 发布切换 | 先原生预览渠道，功能对等后替换稳定版；保留旧版安装包回退 | 降低用户数据与口碑风险 |

---

## 1. 目标、范围与红线

### 1.1 目标

- 原生单一可执行文件（不再打包 WebView2 前端资源），Windows 为主，Linux/macOS 保持与现版一致的支持级别。
- 保留现版全部核心能力：管道画布（高级模式）、简易模式、61+ 命令与参数面板/快捷浮窗、批量文件工具（格式转换、合并工作簿、好/坏行、按行拆分、编码、对比、清洗、按组枚举、DuckDB 表、CSV→Excel）、数据预览/概况/图表、结果表、日志、多标签并发执行、版本/模板/血缘/变量、AI、插件、设置/快捷键、更新、帮助中心。
- 体验目标：中文 IME 正常；画布 100 节点交互不卡；大表预览/结果滚动流畅；启动/内存不劣于现版 Tauri 包（M0 先测基线）。

### 1.2 非目标（迁移期不做）

- 不重写 xan / duckdb / pinyin 插件协议与外部 CLI；仍复用 `xan.exe`、`duckdb.exe`、`pinyin.exe` 及现有查找/下载/校验逻辑。
- 不改 SQLite schema、数据目录规则、管道/版本/模板 JSON 结构、配置文件键名；不做「顺手重构业务」。
- 不在迁移期新增功能；旧版只接受阻断性修复/安全修复。
- 不做双 UI 框架混用（同一二进制内不混 Tauri WebView 与 CPUI）。

### 1.3 红线

1. **数据兼容**：原生版直接读写旧版 `<数据目录>/data/config.db`、`session.db`、`ai_memory.db`、logs、versions、templates、plugins、sample 等；旧版与原生版可互相打开数据（schema 不变）。
2. **切割保留卡片文字**：松手后的两片掉落动画必须保留卡片文字/内容，不接受只有空白色块的降级（实现见 §5.4）。
3. **不丢用户能力**：正式切换前，下方 §7.2 的 P0 清单全部通过。
4. **更新链路可用**：GitHub `latest.json` + minisign 签名更新、Gitee 裸安装包更新、每日最多一次静默检查（设计 092）、设置自动保存防抖 300ms（设计 091）均需在原生版复现。

---

## 2. 现状基线（0.8.9）

| 维度 | 现状 |
|---|---|
| 前端 | React 19 + TS + ReactFlow + Recharts + Radix/shadcn + Tailwind + vitest：约 365 个非测试源文件 / 约 7.6 万行；94 个测试文件 / 1047 用例 |
| 后端 | `src-tauri/src/` 20 个模块 / 约 1.7 万行 Rust；约 100 个 `#[tauri::command]` |
| 后端事件 | 4 类：`ai-stream`、`convert-progress`、`plugin://progress`、`gitee-update-progress` |
| 持久化 | 数据目录内 SQLite（`config.db` / `ai_memory.db` / `session.db` 等）+ 文件（versions/templates/logs/plugins）+ 少量 localStorage 展示偏好 |
| 外部二进制 | `xan.exe`、`duckdb.exe`、`pinyin.exe`（不随包入库，运行期解析/管理） |
| 打包 | Tauri v2：Windows NSIS（currentUser，安装目录即数据目录）、Linux AppImage、macOS；GitHub/Gitee Release + 自动更新签名 |
| 参考资产 | i18n 中英词条（约 1385 中文键）；`index.css` 暖色纸面主题与 accent token；`docs/design/001–095` 行为规格与大量前端测试可直接当迁移验收用例 |

### 2.1 后端 Tauri 耦合盘点

- **纯业务/可直接抽 core**：`csv.rs`、`pipeline.rs`、`tabular.rs`、`csv_excel.rs`、`excel_merge.rs`、`convert.rs`、`config.rs`、`storage.rs`、`session.rs`、`logs.rs`、`samples.rs`、`plugins.rs`、`plugin_catalog.rs`、`xan.rs`、`ai_memory.rs`。
- **主要耦合点**：`#[tauri::command]` 宏；`AppHandle` 发进度事件（`ai.rs`、`convert.rs`、`plugin_install.rs`、`update.rs`）；少量 `tauri::Manager/Window` 路径解析（`main.rs` 的托盘/窗口状态/NSIS 更新启动）。
- **迁移动作**：去掉命令宏 → 普通 `pub` 函数/结构体；`AppHandle.emit` → 回调/事件 sink（Tauri 壳映射回原事件名，原生壳转发到 UI 通道）；路径解析继续复用 `config.rs` 逻辑。

---

## 3. 目标仓库结构

```text
easy-csv/
├─ Cargo.toml                  # 新增 workspace: crates/core, crates/app
├─ crates/
│  ├─ core/                    # package easycsv-core（无 tauri / cpui）
│  │  ├─ src/
│  │  │  ├─ config.rs          # 原 src-tauri/src/config.rs（含数据目录规则）
│  │  │  ├─ storage.rs         # SQLite/版本/模板/血缘/历史
│  │  │  ├─ csv.rs  pipeline.rs  tabular.rs  convert.rs  csv_excel.rs  excel_merge.rs
│  │  │  ├─ ai.rs  ai_memory.rs  plugins.rs  plugin_catalog.rs  plugin_install.rs
│  │  │  ├─ update.rs  logs.rs  session.rs  samples.rs  xan.rs
│  │  │  ├─ paths.rs           # 数据目录/资源目录/日志目录/数据库路径（从 config 抽出）
│  │  │  └─ events.rs          # CoreEvent / EventSink / Cancellation 注册表
│  │  └─ tests/                # 原 Rust 单元测试 + JSON 兼容 golden 测试
│  └─ app/                     # package easycsv-app（CPUI 原生壳，最终产物 EasyCsv）
│     └─ src/
│        ├─ main.rs            # 入口：winit + CPUI Options + 字体/图标/主题
│        ├─ app.rs             # NativeApp 根状态与每帧编排
│        ├─ state/             # 标签页、运行、对话框、Toast、剪贴板、设置
│        ├─ tasks/             # tokio runtime、RunRegistry、mpsc 事件泵、取消
│        ├─ theme.rs           # 纸面暖色 token / 亮暗 / accent
│        ├─ i18n.rs + locales/ # 由现 TS 词条导出的 zh/en 表
│        ├─ flow/              # 095：model / geometry / cut / layout / canvas / nodes / overlays
│        ├─ workbench/         # 结果表、日志抽屉、运行页签、停靠面板、数据预览
│        ├─ simple/            # 简易模式
│        ├─ commands/          # 61+ 命令元数据、参数面板、快捷浮窗
│        ├─ tools/             # 文件工具对话框（格式转换等）
│        ├─ charts/            # 7 种图表 + 词云 + 概况
│        ├─ settings/          # 设置、快捷键、插件管理、更新
│        ├─ ai/  help/  expression/
│        └─ platform/          # 文件对话框、托盘、通知、拖放、单实例、窗口状态
├─ src-tauri/                  # 旧版 Tauri 壳：迁移期只留命令薄壳 + tauri 能力
├─ src/                        # 旧版 React 前端（迁移期冻结，作为行为规格）
└─ docs/                       # 设计文档与 INDEX
```

**依赖方向**：`app → core`、`src-tauri → core`；`core` 不依赖 `cpui`/`tauri`/`winit`；`app` 不直接调用 `src-tauri`。旧版和新版共享同一份 core，保证业务行为一致。

---

## 4. 后端迁移：提取 `easycsv-core`

### 4.1 改造规则

1. **命令变服务**：`#[tauri::command] pub async fn foo(...)` → `pub async fn foo(...) -> Result<T, String>`（或保留内部错误类型）；旧 Tauri 壳里保留同名 `#[tauri::command]` 一行转发。
2. **事件变 sink**：`AppHandle.emit(EVENT, payload)` → 显式传入 `&dyn EventSink`（或 `Sender<CoreEvent>`）。保持 payload 结构体不变（`serde` JSON 兼容），以便旧壳完全按原事件名/格式 `emit`。
   - `CoreEvent::{AiStream, ConvertProgress, PluginProgress, UpdateProgress}` 分别对应现有 4 个事件。
3. **路径与状态注入**：`get_resources_dir()` / 数据目录继续沿用 `config.rs` 现状；新增 `AppPaths` 只是为测试与原生壳提供显式入口，不改变实际路径规则。
4. **取消与并发**：保留现有 `HashMap<RunId, Arc<AtomicBool>>` / `RunGuard`（设计 028）；core 提供 `cancel_run(run_id)` 等，Tauri/原生各自只做参数透传。
5. **异步运行时**：core 函数保持 `async` + `spawn_blocking` 模式；旧壳走 Tauri runtime，原生壳在 `tasks/` 里持有自己的 tokio runtime，互不依赖。

```rust
// crates/core/src/events.rs（草图）
pub enum CoreEvent {
    AiStream(AiStreamEvent),
    ConvertProgress(ConvertProgressEvent),
    PluginProgress(PluginProgressEvent),
    UpdateProgress(UpdateProgressEvent),
}
pub trait EventSink: Send + Sync {
    fn emit(&self, event: CoreEvent);
}
// Tauri 壳：impl 里按原事件名 app.emit(...)
// 原生壳：impl 里塞进 mpsc::Sender<AppEvent>，主循环每帧 drain
```

### 4.2 迁移批次

| 批次 | 模块 | 说明 |
|---|---|---|
| A（先搬） | `config`, `storage`, `logs`, `session`, `samples`, `xan`, `csv`, `csv_excel`, `excel_merge`, `convert`, `tabular`, `pipeline` | 支撑 M1 垂直切片；改动主要是去 `#[tauri::command]`、`convert` 事件改 sink；同步搬走现有 Rust 单测 |
| B | `ai`, `ai_memory`, `plugins`, `plugin_catalog`, `plugin_install`, `update` | 涉及 4 类事件与网络/安装器；等原生壳任务通道稳定后再搬 |
| C（旧壳收尾） | `src-tauri/src/main.rs` 托盘/窗口/更新胶水 | 切换时由 `crates/app/src/platform/` 重写；旧壳保留作回退 |

**验收**：
- `cargo test -p easycsv-core` 全部原 Rust 测试通过（需要 `xan`/`duckdb` 的用例继续「缺二进制则优雅跳过」）。
- `cargo test` 旧 `src-tauri` 测试仍通过；旧版 `pnpm test` / `cargo check` 不受影响。
- 新增 golden 测试：对关键命令（`read_csv_file`、`execute_xan_pipeline`、`scan_convert_sources`/`convert_files`、`scan_excel_sources` 等）固定输入 → JSON 输出与迁移前逐字段一致（路径/耗时等动态字段忽略）。

### 4.3 数据与配置兼容

- **数据目录**：沿用 `config.rs` 的现有规则（Windows 安装目录下的 `EasyCsv`、macOS `~/Library/Application Support/EasyCsv`、Linux AppImage 旁 `EasyCsv`）；原生版不得另起目录。
- **SQLite**：表结构、键名、JSON blob 原样读写；首次启动不迁移 schema。
- **localStorage 展示偏好**：迁移前用脚本全量审计（已确认至少有 `easy-csv-language`、`easy-csv-accent`、`easy-csv-view-mode`、`easy-csv-auto-update-last-check` 等）；策略：功能/画布/主题/语言偏好导入 `config.db` 或原生配置；纯一次性提示标记可重置；`easy-csv-auto-update-last-check` 落到 `config.db` 的日期键，保持「每天最多静默检查一次」。
- **旧版回退安全**：原生版不写旧版不认识的新配置键（或仅加可忽略的新键）；旧版重新安装/回退后仍能打开数据。

---

## 5. 原生应用架构（`crates/app`）

### 5.1 应用壳与状态

- `NativeApp` 单根状态，按领域拆分字段（不写 2000 行大文件）：
  - `ShellState`：窗口/标题栏、菜单、当前页（高级画布 / 简易模式）、底部抽屉页签、右侧单槽停靠区（设计 076）、对话框栈、Toast、命令面板（`Ctrl+F`，设计 073/074）、快捷键动作表。
  - `WorkspaceState`：多标签页 `Vec<TabState>`；每个 tab 持有 pipepline/steps/edges/input/preview/result/runs/logs/undo/版本/血缘/变量/视图状态（对齐设计 028/084/086/089）。
  - `SettingsState`：从 core/config 读取；每个设置项**300ms 按项防抖**自动保存（设计 091），关闭设置/退出/切换页时 `flush_pending()`；失败 Toast。
  - `AiState`、`PluginState`、`UpdateState`、`UiPrefs`。
- 即时模式约定：业务状态只在事件处理处改；`ui()` 只读状态 + 发 `Action` 枚举，帧末统一 apply，避免借用冲突与隐式副作用。
- 菜单栏保留现版信息架构：文件/编辑/工具/查看/帮助；工具菜单第二组「格式转换」等入口顺序按 093；快捷键走 CPUI `Action`/`Keymap` + 输入框焦点让位。
- 系统窗口：自绘标题栏/最小化/最大化/关闭、无边框与 DWM 描边处理、托盘、单实例、窗口状态、最小化到托盘、拖放打开（对齐 `main.rs` 与现版行为）。

### 5.2 异步任务与事件通道

```text
UI 线程（CPUI 每帧）
  ├─ drain 事件队列: Vec<AppEvent>  ← mpsc::Receiver
  ├─ 合并进度（每 100–200ms 最多一次 UI 通知，日志/行数按批追加）
  └─ 根据运行态返回 ui.request_repaint()
后台线程（tokio runtime）
  ├─ 执行 core 命令 / 子进程 / 网络 / AI 流
  ├─ 进度通过 EventSink → AppEvent 入队
  └─ 取消: RunId → Arc<AtomicBool> 注册表（core 已有）
```

- `AppEvent`：`RunStarted/RunProgress/RunLog/RunFinished`、`AiChunk`、`ConvertProgress`、`PluginProgress`、`UpdateProgress`、`ImportFinished` 等。
- **禁止后台线程直接碰 `Ui`**；事件到 UI 后合并修改状态。
- 空闲时不重绘；有活动任务/动画/Toast 计时时按需 `request_repaint()`。若后台事件不能唤醒事件循环，忙时用 16ms 定时轮询事件队列并请求帧（M1 验证并记录）。
- 运行面板/结果/日志/通知遵循 028 的并发上限（默认 4，可设 1–16）、排队、跨标签页路由与取消语义。

### 5.3 主题、字体与 i18n

- 新增 `theme.rs`：把 `src/index.css` 的暖色纸面、亮/暗两套、8 套 accent 与语义色（danger/success/warning）映射为 CPUI `Theme`/自定义 token；颜色对比度按 087 的审计值执行；自绘 canvas 与真实控件共用同一套 token。
- 字体：Windows 优先微软雅黑/系统 CJK 回退；验证中文 IME 候选窗位置、输入法提交、菜单/弹窗焦点；保留缩放容器里文本清晰度（CPUI 0.4.3 在 188% 缩放下 PoC 已验证）。
- i18n：写脚本把 `src/i18n/translations/{zh,en}` 导出为 `crates/app/locales/{zh,en}.json`（保留原 key）；原生壳用 `t(key)` 查表，语言设置支持跟随系统；迁移期不重写文案，英文缺失回退中文/键名并加测试。帮助文档 Markdown 放 `help/`，用 `pulldown-cmark` 之类解析到 CPUI 富文本/自绘。

### 5.4 画布与切刀（按 095 + PoC）

- 三层结构不变：底层 `ui.canvas`（点阵/边/箭头/待删边虚线）→ `.scale().translate()` 缩放子树（真实节点卡片）→ 顶层 `pointer_events_none` canvas（连线预览/接缝/碎片/刀身/框选/多选托盘）。
- 模块拆分：`flow/{model,geometry,cut,layout,canvas,nodes,overlays}`；几何/切割纯函数（移植 `layout.ts`、`cutGeometry.ts`、`useCutTool.ts` 语义）配单测。
- 交互按 095：左键拖节点/平移工具拖空白/框选；右键节点上拖出连线；右键空白处拖出直线切割；无中键/无鼠标交换；`Esc` 取消；滚轮缩放、双击空白重置/fitView。
- 切刀已按 PoC 对齐 React：直线刀身（1→9px + 弧形刀尖 + 380ms 扫光）、节点 1px 红 outline + 接缝、待删边红 `3 4` 虚线 opacity .55、20px 邻近距离命中、`edgeTargets` 跳过目标节点、松手后 220ms 刀身淡出 / 200ms 边淡出 / 740ms 节点两半 `cubic-bezier(0.45,0,0.85,0.4)` 下落旋转淡出；多边形按矩形中心角度排序（修复 React 自交蝴蝶结）。
- **切割分片保留卡片文字（硬需求）**：
  - 背景：CPUI 0.4.3 不能对真实控件子树做任意旋转/多边形裁剪；`Painter` 也不能旋转文字。
  - **采用方案：离屏快照 + 软件旋转/裁剪位图**：
    1. 切刀命中节点后、松手前（或松手当帧），把该节点的**真实卡片绘制函数**在 `Offscreen` 里重放一次，得到卡片 RGBA 快照（含标题、别名、命令徽标、参数胶囊、错误块、背景/圆角/边框/阴影；主题/缩放/内容/DPR 作为缓存 key）。
    2. 松手后对两片多边形分别按 `CutAnim` 进度做旋转 + 平移 + 透明度衰减，并在 CPU 上把快照像素**按多边形裁剪**（带抗锯齿/双线性缩放）写入两张小尺寸 RGBA 缓冲；构造 `Bitmap::from_rgba`。
    3. 顶层用绝对定位、`pointer_events_none` 的覆盖层 `ui.image(&bitmap)` 画在对应屏幕包围盒里（不再画真实卡片，避免重复）。
    4. `ui.request_repaint()` 驱动 60fps；740ms 后丢弃位图与节点、清理相接边，逻辑与现版一致。
  - 性能预算：单卡约 264×110 逻辑像素，2× 快照约 528×220；只对命中节点生成，命中节点通常 1–3 个；每帧 2 片 × 45 帧，M1/M2 阶段做基准（目标：单帧转换 < 2ms、总动画不卡）；超过预算则降采样快照或用固定 30fps 掉落。
  - 验收：亮/暗主题、100%/150% 系统缩放、画布 50%/100%/200% 缩放、中英文卡片文字都要出现在两片里且随旋转下落；与现版截图并排对照。
  - 备用：若离屏快照 route 在 M2 验证不可行，再评估「向 CPUI 上游提控件裁剪/旋转位图能力」；不采用「只画空白色块」的降级。

### 5.5 前端模块迁移映射

| React 现版（`src/`） | 原生目标（`crates/app/src/`） | 优先级 | 备注 |
|---|---|---|---|
| `app/App.tsx`、`components/titlebar`、`menu/MainMenu` | `app.rs` + `state/shell.rs` + `shell/` | P0 | 拆成状态机，不照搬 2472 行组件 |
| `modules/pipeline/FlowPanel.tsx`、`nodes/`、`hooks/`、`lib/`、`overlays/`、`panels/` | `flow/` | P0 | 095 + §5.4；含版本/血缘/变量面板入口 |
| `modules/dialogs/command`、`quick`、`data/commands`、`data/functions.ts` | `commands/` | P0 | 61+ 命令元数据与参数面板（080/081/031）；命令表/参数元数据导成 core 可读数据并保留命令数测试 |
| `modules/data-preview`（HomeView/EmptyState/Table/Profile/Charts） | `workbench/preview/` + `charts/` | P0/P2 | 预览/空状态 P0；图表 7 种 + 词云 + 导出 P2（工作量最大） |
| `modules/logs`、`modules/results`、`modules/runs`、`BottomDock`、`ViewDock` | `workbench/{logs,results,runs,dock}/` | P0 | 日志过滤/搜索/虚拟滚动、结果表、运行页签、单槽停靠（076/084/086） |
| `modules/simple-mode` | `simple/` | P1 | 复用同一管道/执行/导出；`SimpleExportDialog` 流程保持 |
| `modules/dialogs/file/*`（12 个工具）与 `useBatch*` | `tools/` | P1 | 格式转换（093）优先，随后合并 Excel/拆分/编码/对比/清洗/按组/拆行/转 Excel/DuckDB |
| `modules/ai`、`services/ai` | `ai/` | P2 | 流式回复经事件队列；Markdown 渲染简化；会话/记忆沿用 core |
| `components/setting/*`、`hooks/useShortcuts`、`useUpdater`、`services/update`、`modules/plugins` | `settings/` + `platform/update.rs` | P1 | 分组设置/搜索/快捷键录制/插件一插件一行/每天一次更新检查 |
| `components/help`、`i18n`、`index.css` 主题 | `help/`、`i18n.rs`、`theme.rs` | P1 | 从现有词条/样式值脚本导出，不手抄 |
| `components/expression` | `expression/` | P2 | 语法高亮 + 补全；M5 再评估 CPUI 输入/富文本能力 |

### 5.6 系统集成与发布

- **文件对话框/打开目录/拖放**：优先用 CPUI 自带 `file_dialog`、剪贴板、`drag_out`、拖放事件；验证多选、目录选择、最近文件、默认路径。
- **托盘/通知/单实例/窗口状态**：Windows 托盘（显示/退出/最小化到托盘）、系统通知开关、单实例唤醒、窗口位置记忆；实现放 `platform/`，与业务解耦。`cpui-notify` crate 可评估复用。
- **无边框窗口**：自绘标题栏与系统按钮，处理 Windows DWM 蓝边/圆角/最大化拖拽还原（参考 094 风险与现 `main.rs`）。
- **更新**：
  - 保持产物协议：GitHub `latest.json` + minisign 签名 + NSIS/AppImage/dmg；Gitee 裸安装包 + `update.rs` 选资产/校验/静默安装（`/P /UPDATE` 或等价）。
  - `update.rs` 从 core 提供检查/下载/安装/进度；原生设置页复用同一 UI；启动 5s 后静默检查每天最多一次。
  - 安装目录与数据目录规则不变（NSIS 强制 `<用户选择路径>\EasyCsv`、`installMode: currentUser`、`hooks.nsh` 卸载清理逻辑迁移/复用）。
- **CI/多平台**：Windows + Linux + macOS 构建 job；原生二进制与旧版并行产出，预发布 tag 只发布原生包到独立渠道（不污染 stable latest），切换后再复用原 release 流程。

---

## 6. 分阶段路线图

> 估算口径：单人 + AI 辅助；含测试与回归。总工期约 **23–37 人周**（比 094 的 34–53 人周略低：后端复用、画布 PoC 已提前完成、垂直切片压缩返工；若图表/AI/表达式编辑器追求 1:1 会靠上限）。

| 阶段 | 内容 | 交付/验收 | 估算 |
|---|---|---|---|
| **M0 基础设施** | workspace + `native` 分支；CPUI 补丁提交并 pin rev；`crates/core` 骨架 + 批次 A 模块迁移完成；`crates/app` 空壳（窗口/主题/i18n/任务通道/文件对话框）；CI 跑 core+旧版测试与原生编译 | `cargo test -p easycsv-core` 全绿；旧版构建/测试不回归；原生窗口可打开并显示主题/中英文 | 1–2 周 |
| **M1 垂直切片** | 打开 CSV（文件对话框/最近文件/拖放）→ 预览前 50 行 → 添加 `filter` 步骤 → 执行 xan 管道 → 结果表 → 导出 CSV；任务事件/取消/错误提示；`cpui-test` 用例与截图基线 | 端到端可用；IME 输入命令参数正常；取消/失败/大文件预览不崩；性能基线记录 | 2–3 周 |
| **M2 画布与命令** | `flow/` 全量（095）：节点真实控件、连线/吸附/环检测、拖动/框选/多选/Copy/Paste/Delete、平移/缩放/双击、切刀（含 §5.4 卡片文字快照）、聚焦步骤/布局；命令面板 `Ctrl+F`、参数面板/快捷浮窗、撤销/重做；版本/模板/血缘/变量（可先基础版） | 画布交互回归用例 + `cpui-test` 快照；切刀亮暗/缩放截图对照通过；100 节点交互帧率达标 | 4–6 周 |
| **M3 主工作台** | 多标签页 + 并发运行（上限/排队/取消/结果路由）、结果表/底部抽屉/日志面板、运行页签、单槽停靠、简易模式、空状态/示例数据、执行历史 | 多标签并发与现版 028 行为一致；简易模式导出链路通过；日志/结果大表滚动流畅 | 3–5 周 |
| **M4 工具集** | 12 个文件工具对话框：格式转换（093，统一工作台、递归/同名覆盖/取消/进度/上次记录）、合并工作簿（三输出形态）、好/坏行、按行拆分、编码、CSV 对比、清洗、按组枚举、CSV→Excel、DuckDB 表、模板对话框、批量筛选/转换；工具菜单运行中计时（077） | 每个工具按 093/025/026/085 等设计验收；`convert`/`excel_merge` 集成测试全绿；大文件进度/取消正常 | 4–6 周 |
| **M5 设置/周边** | 设置（分组/搜索/自动保存防抖/快捷键录制/插件管理/下载前缀/更新源）、帮助中心、更新客户端（GitHub/Gitee/每日一次）、图表 7 种 + 词云 + 概况 + 导出、AI 面板 + 流式 + 历史、表达式编辑器 | 设置/快捷键/更新与现版一致；图表与现版截图/数据一致；AI 流式可取消；帮助可读 | 4–7 周 |
| **M6 系统集成/打包** | 托盘/通知/单实例/窗口状态/拖放/无边框；NSIS 安装器与 hooks、AppImage、macOS bundle；更新签名与 latest.json 发布；CI 三平台构建 | Windows 安装/覆盖升级/卸载/回退通过；Linux/macOS 构建与基本启动通过 | 2–4 周 |
| **M7 回归/切换** | P0 清单逐项验收、亮暗/缩放/中英视觉矩阵、性能对比、数据兼容回归、预发布 beta、切换 stable 与回退演练 | 切换门槛全部满足；发版说明/回滚步骤齐全 | 2–3 周 |

### 6.1 首个两周排期（M0 → M1 开工）

- **D1**：建 workspace 与 `native` 分支；把 CPUI 右键补丁整理为 fork 提交（含 `context::pointer` 单测），`crates/app` 依赖锁定 rev；跑通 CPUI hello 窗口。
- **D2–D3**：`crates/core` 建包；先搬 `config`+`paths`+`storage`+`logs`+`xan`+`samples`；保留旧 `src-tauri` 薄壳；`cargo test -p easycsv-core` 绿。
- **D4**：搬 `csv`+`pipeline`（含测试）；确认 `read_csv_file`、`execute_xan_pipeline` 在 native direct call 可用。
- **D5**：`crates/app` 壳：窗口/自绘标题栏/亮暗主题/中英文切换/事件通道/文件对话框；初版 `cpui-test` harness。
- **D6–D8**：M1 垂直切片实现（预览表虚拟滚动 + 选择文件 + filter 步骤添加/编辑 + 运行 + 结果表 + 导出）；IME 与中文路径验证。
- **D9**：错误态/取消/耗时/进度；任务队列合并；`cpui-test` 交互用例 + 截图基线。
- **D10**：对照旧版同输入输出做 golden 对比；记录性能基线；M0/M1 验收；确定 M2 第一刀（先 `flow/` 几何单测 + 卡片 + 切刀快照 spike）。

---

## 7. 测试与验收

### 7.1 测试金字塔

1. **core Rust 测试**：原 `src-tauri` 单元测试随模块搬走；新增 JSON golden 与文件兼容测试；外部 CLI 缺失时跳过。
2. **纯逻辑单测**：画布几何（贝塞尔/锚点/命中/环检测/框选）、切割几何（交点/多边形/掉落向量/中心排序）、命令 token/参数校验、执行分支/计划、结果表数值判定、i18n 缺失键、主题对比度。
3. **`cpui-test` 交互测试**：主壳（菜单/快捷键/焦点/对话框）、画布手势（右键连线、右键切割、左键拖动/平移/框选）、设置防抖保存、任务取消/并发。
4. **视觉快照**：关键页面（空状态、画布亮/暗、切刀中/掉落中、结果表、日志、设置）固定参考图；覆盖 100%/150% 缩放与中英文。
5. **人工回归矩阵**：IME（微软拼音）、文件对话框、拖放、托盘、NSIS 安装/升级/卸载/回退、GitHub/Gitee 更新、多显示器/高 DPI。

### 7.2 P0 切换验收清单

- [ ] 打开 CSV/Parquet/DuckDB、分隔符自动检测、预览、示例数据、最近文件、拖放打开。
- [ ] 管道画布全交互（095）+ 切刀保留卡片文字 + 简易模式 + 多标签并发执行/取消/队列/结果路由。
- [ ] 61+ 命令参数面板/快捷浮窗、变量、版本/模板/血缘、执行历史。
- [ ] 12 个文件工具（尤其格式转换、合并工作簿三形态、好/坏行、按行拆分、对比、编码、清洗）与工具运行计时。
- [ ] 设置全部分组/搜索/自动保存防抖/快捷键录制；主题亮暗 + accent；中英文切换。
- [ ] 数据目录与 SQLite 原样读写；旧版 → 原生 → 旧版可往返。
- [ ] 日志/结果/预览大文件性能不劣于现版；画布 100 节点流畅。
- [ ] 托盘/通知/单实例/窗口状态；NSIS 安装、覆盖升级、卸载；GitHub/Gitee 更新；回退安装包可恢复旧版。
- [ ] 图表/词云/概况、AI 流式、插件管理、帮助中心、表达式编辑器（如决定全部纳入 stable 门槛）。

### 7.3 性能基线（M0 实测后固化阈值）

- 冷启动到可交互；空闲/满载内存；exe + 安装包体积（对比现版 Tauri 包）。
- 画布 100 节点拖动/缩放/切割动画帧时间；切刀快照转换耗时。
- 5 万行 CSV 抽样预览/结果表滚动；格式转换/合并工作簿吞吐与峰值内存。

---

## 8. 风险与应对

| 风险 | 影响 | 应对 |
|---|---|---|
| CPUI 右键补丁未合上游、0.x API 变动 | 构建/维护成本 | 补丁独立 commit + fork 锁定 rev；升级 CPUI 前先跑画布 PoC/`cpui-test` 回归；尽量把补丁提上游 PR |
| 切刀快照位图性能/清晰度不达标 | 核心体验降级 | M2 第一周做 spike（实体卡 Offscreen 快照 → 多边形裁剪/旋转 Bitmap）；缓存快照；超预算降采样/30fps；仍不行则提上游能力需求 |
| 图表/词云/Markdown/表达式编辑器重建成本高 | 拖长 M5 | 先做最小可用（折线/柱/饼/散点/热力/词云核心 + 导出），细节按使用频率排；纯逻辑/数据变换从 TS 逐条移植并测试 |
| 大量表单/工具对话框重复工作 | M4 超期 | 在 `commands/`、`tools/` 建统一表单/对话框骨架与控件库；按设计稿参数逐项对照，不重造视觉规范 |
| 双轨期间行为漂移 | 回归差异 | 旧版冻结新功能；共享 core；所有行为修正同时落 core 测试；定期用旧版生成 golden 输出对比 |
| 中文 IME/字体/高 DPI 问题 | 无法输入/字体发糊 | M0/M1 先验证微软拼音、候选窗定位、150% 缩放；把字体回退/缩放截图纳入 cpui-test |
| 没有 WebView DOM 测试生态 | UI 回归漏检 | 状态单测 + `cpui-test` 交互/快照 + 人工回归矩阵；关键页面固定参考图 |
| 更新/安装链路切换失败 | 用户无法升级/装坏 | 保持 `latest.json`/NSIS/data dir 协议不变；预发布渠道先演练升级/卸载/回退 |
| 迁移周期长、动机衰减 | 项目半途而废 | 严格按 M0/M1 垂直切片先拿出可用原生版；每个里程碑可独立演示；总工期设上限，超期先保 P0 后移 P2 |

---

## 9. 切换与回退

1. **渠道**：迁移期产出走原生预发布（独立 tag/资产，例如 `v0.9.0-native.1`，不占 stable `latest`）；稳定版仍由旧 Tauri 版发布。
2. **切换条件**：§7.2 P0 全绿 + M7 回归/性能通过 + 安装升级回退演练通过。
3. **切换动作**：原生 `EasyCsv.exe` 装入同一 `<路径>\EasyCsv`，复用同一 `data/`；release 流程发布 native 安装包与签名 `latest.json`（GitHub）及 Gitee 裸安装包；README/帮助/文档更新。
4. **回退**：保留旧版安装包与发布 tag；因数据 schema 未变，卸载原生版重装旧版即可继续使用原数据（回退前建议备份 `data/`）。

---

## 10. 待确认（确认后从 M0 开工）

1. **仓库/分支**：是否按本稿在 easy-csv 仓库加 Cargo workspace（`crates/core`、`crates/app`）并开 `native` 分支？旧版是否冻结新功能、只修阻断 bug？
2. **CPUI 依赖**：是否把右键补丁提交到你的 CPUI fork 分支并 pin rev（同时可提上游 PR）？还是先本地 path？
3. **M1 范围**：先做「打开 CSV → 预览 → filter → 运行 → 结果 → 导出 CSV」这一垂直切片，可以吗？
4. **切割文字方案**：接受「Offscreen 卡片快照 + 软件旋转/裁剪为 Bitmap，740ms 掉落期间以位图呈现两片」吗？（若坚持真实控件直接裁剪/旋转，需要先等/推动 CPUI 上游能力，时间不可控。）
5. **stable 门槛**：图表、AI、表达式编辑器、帮助中心是否全部做到 1:1 才替换稳定版，还是原生先发 beta（标出缺失功能）？
6. **版本/发布**：原生预发布用何版本号/渠道（如 `v0.9.0-native.N`）？是否沿用现有 GitHub/Gitee 双 Release？

---

## 附：本计划与 094/095 的关系

- 094 回答「能不能迁、值不值、难点在哪」；本稿把它落成**可执行的工程计划**（仓库结构、core 拆分、状态/事件架构、里程碑、验收）。
- 095 负责画布细节；本稿在其上补齐「切刀保留卡片文字」的实现方案（§5.4）以及画布在整体迁移中的位置（M2）。
- CPUI 侧本地已有：`crates/cpui/examples/flow_canvas.rs`（PoC）、右键按住补丁（`input.rs` / `app/view.rs` / `context.rs` / `context/pointer.rs`，工作区未提交）；M0 第一步就是把它固化成可复现依赖。
---

## 11. M0 实施记录（2026-12-24）

**状态：M0 已完成（本地工作区，未提交 Git；`native` 分支/提交按用户习惯留待确认）。**

| 项 | 实际落地 |
|---|---|
| Workspace | 根 `Cargo.toml`（`members = ["crates/core", "crates/app"]`，`exclude = ["src-tauri", "plugins/pinyin-cli"]`）+ 根 `Cargo.lock` + `rustfmt.toml`（2 空格）。`src-tauri` 保持独立构建，继续作为旧版 Tauri 壳。 |
| `easycsv-core` | 已迁入 `config`、`csv`、`csv_excel`、`convert`、`excel_merge`、`logs`、`pipeline`、`plugin_catalog`、`plugins`、`samples`、`session`、`storage`、`tabular`、`xan`（Batch A + `plugins`/`plugin_catalog` 这两个被 Batch A 依赖的模块）；去掉全部 `#[tauri::command]`；新增 `events.rs`（`CoreEvent` / `EventSink` / `NoopSink`）；`convert_files` 改为 `Arc<dyn EventSink>` 回调；`storage::reveal_paths` 在 core 里提供无 Tauri 的跨平台实现。`plugin-signing.pub`、`samples/`、`tests/fixtures/plugin-catalog/` 随模块迁入 `crates/core/`，`.gitattributes` 已同步。 |
| 旧版 Tauri 壳 | `src-tauri/src/commands/` 新增 14 个模块的薄命令 wrapper + `sink.rs`（`TauriSink` 按原事件名/JSON payload 转发）；`src-tauri/Cargo.toml` 增加 `easycsv-core` path 依赖；`lib.rs` 对迁出模块 `pub use easycsv_core::*` 保持 `crate::config` 等原有引用可用；`storage::reveal_paths`/`toggle_devtools`/`get_app_info` 保留旧 Tauri 插件实现。Batch B（`ai`、`ai_memory`、`plugin_install`、`update`）暂留 `src-tauri`，继续通过 re-export 调用 core。 |
| 原生 `crates/app` | `EasyCsvNative` 壳：winit/CPUI 窗口（`Options` 1200×800、min 720×480）；`theme.rs` 暖色纸面亮/暗 token；`i18n.rs`（System/中文/English 与 M0 壳文案）；`task.rs`（tokio 2 线程 runtime + `mpsc<AppEvent>` 后台任务通道、`request_repaint` 轮询）；`app.rs` 读取现有 `config.db`（证明数据兼容）→ CPUI `FileDialog` 选 CSV → 后台调用 `easycsv_core::csv::read_csv_file`（自动检测分隔符、前 50 行）→ `ui.table` 虚拟滚动预览；xan 可用性后台检查；`ui.select` 切语言/亮暗/跟随系统。 |
| CPUI 依赖 | M0 临时用 crates.io `cpui = "0.4.3"`（本地缓存可离线构建、CI 可复现）；右键按住补丁（`secondary_down/released`）与 fork rev 锁定属于 M2 前置，M2 开始前切换为 patched fork 并 pin rev。 |
| 验证 | `cargo test --locked -p easycsv-core --lib`：**217 passed**；`cargo test --locked -p easycsv-app`：**1 passed**（i18n 键齐全）；`cargo check --locked -p easycsv-app`：通过；旧 `src-tauri`：`cargo check --locked` 通过、`cargo test --lib` **22 passed**；实机启动 `EasyCsvNative.exe` 验证：窗口/中英文/主题控件正常，选文件对话框可打开，真实 CSV 读取并显示 50 行预览与分隔符徽标正常。 |
| CI | 新增 `.github/workflows/native.yml`：`workspace` job（Windows/Ubuntu/macOS：core 单测 + native app `cargo check`）与 `legacy-shell` job（Ubuntu：旧 Tauri 库测试 + `cargo check`）。 |

**M0 遗留（进入 M1 前/并行处理）**
1. 未创建 `native` 分支、未做任何 git commit（遵守「不直接提交」偏好）；需要时给出 commit message 后再提交。
2. M2 画布前必须把 CPUI 右键补丁落到 fork 并改 `crates/app/Cargo.toml` 的 `cpui` 依赖为固定 rev（当前 crates.io 0.4.3 无 `secondary_down`）。
3. 数据目录兼容性有一处已确认 `config.db` 可读；`localStorage` 展示偏好（主题/语言/view-mode）导入尚未做（留 M5 设置迁移）。
4. 自绘标题栏/托盘/单实例/自定义窗口按钮尚未做（按计划 M6）；M0 使用 CPUI 默认窗口边框。
5. 下一步 M1：在 `crates/app` 上接 `pipeline`/xan 执行、添加 `filter` 步骤、结果表与导出 CSV；为 `cpui-test` 引入 harness 与截图基线（评估是否需要网络拉取 `cpui-test`）。

---

## 12. M1 实施记录（2026-12-24）

**状态：M1 垂直切片已完成（本地工作区，未提交 Git）。**

| 项 | 实际落地 |
|---|---|
| 筛选步骤 | `crates/app/src/app.rs` 增加 `steps: Vec<FilterStep>`：`添加 Filter 步骤` / 每步 `filter` 表达式输入框（CPUI `text_input`，支持多步、回车提交）/ `移除`；Enter 在输入框内触发运行。 |
| 执行 | `task.rs` 新增 `build_filter_commands`（`xan filter "<expr>"`，positional expression、步骤 id `filter-N`）与 `TaskEngine::run_filters`：后台 tokio 调 `easycsv_core::pipeline::execute_xan_pipeline`，结果再用 `easycsv_core::csv::parse_csv_text` 解析为结果表（上限 50,000 行，`truncated` 提示）；`run_id` 贯通 `cancel_pipeline` 取消。 |
| 结果/错误/取消 | 运行中显示 spinner + 计时 + `取消` 按钮；取消后清空结果并显示「已取消运行」；xan 失败（如 `nope == 1` 找不到列、表达式语法错误）在结果区显示完整多行错误卡、状态栏只保留单行摘要；结果区与源文件预览可互相切换。 |
| 导出 CSV | `导出 CSV` 打开 CPUI 保存对话框（默认 `<源文件名>_filtered.csv`、目录=源文件目录），后台 `tokio::fs::write` 写出完整 `ExecutionResult.output`，状态栏显示「已导出 CSV 到 …」；M1 为精确导出传 `max_output_bytes = None`（超大结果流式导出留后续里程碑）。 |
| UI / i18n | 顶部徽标与窗口标题改为 M1（`Easy Csv — Native M1`）；中英新增筛选/运行/取消/导出/错误/截断等约 29 个 key；空状态文案更新为 M1 流程；状态栏错误摘要用 `one_line()` 防止多行撑高底栏。 |
| **核心 Bug 修复（重要）** | `crates/core/src/pipeline.rs` 单命令路径原先在 `spawn_blocking` 内**同步**把输入文件写入子进程 stdin，之后才启动 stdout/stderr 读取线程：输出超过 OS 管道缓冲（实测 46 MB CSV 的 `xan filter`）即**死锁**，且 `stdin.write_all` 阻塞时**取消也无法生效**。现改为独立 feeder 线程写 stdin，同时 `wait_with_cancel` 并行 drain stdout/stderr 并检查取消标志；子进程被 kill 后 feeder 以 BrokenPipe 退出。新增回归测试 `single_filter_with_large_output_does_not_deadlock`（80,000 行 / >2 MB 输出，本地有 xan 时运行、CI 无 xan 时跳过）。旧 Tauri 壳复用同一 core，同时受益。 |
| 验证 | `cargo test --locked -p easycsv-core --lib`：**218 passed**（含新增大输出回归）；`cargo test --locked -p easycsv-app`：**4 passed**；旧 `src-tauri`：`cargo test --lib` **22 passed**、`cargo check --locked` 通过。 |
| 实机验证（Windows） | ① 打开含中文表头的示例 CSV（`日期/地区/品类/金额/数量`）并预览前 50 行，中文表头正常；② 添加 filter 步骤，键盘逐字输入 `year == 2026` 运行：100 行结果、72.0 ms；③ 输入 `nope == 1`：结果区错误卡 + 单行状态栏错误摘要；④ 中文 Unicode 文本可粘贴进表达式框（CPUI `text_input` 正常；`金额 > 100` 被 xan 拒绝是 xan 表达式标识符语法，不是输入层问题）；⑤ 导出 CSV 到默认文件名，落盘 9,775 bytes 且内容正确；⑥ 46 MB / 200 万行 CSV：预览 50 行正常，`amount == 100` 过滤得 11,111 行、**188.0 ms**；中途点击取消 → 「已取消运行」并恢复预览/步骤（取消路径生效）；结果/源文件切换正常。 |

**性能基线（本机 dev 构建，供后续回归参考）**

| 场景 | 数据 | 耗时 |
|---|---|---|
| 小文件 filter（含 xan 启动） | 100 行 | ~72 ms |
| 大文件 filter | 2,000,000 行 / 45.9 MB | **188 ms**（11,111 行结果） |
| 大文件预览 | 45.9 MB | 预览读取前 50 行正常（无明显等待） |

**M1 遗留 / 注意**
1. `cpui-test` harness 暂未接入（crates.io 缓存/离线环境未准备好该 crate）；M1 用纯逻辑单测 + 手工实机脚本与截图验证（截图在 `target/m1_*.png`，未入库）；建议在 M2 切换 patched CPUI fork 时一并引入 `cpui-test` 做交互/截图基线。
2. 运行结果目前整段读入内存（`max_output_bytes = None`），仅适合中等输出；M3 结果/导出需要改为流式写临时文件 + 抽样预览（对齐现版 `MAX_OUTPUT_BYTES` + `output` 参数直写）。
3. 筛选仅实现 `filter` 单命令；M2 才接入画布与完整 61+ 命令参数面板。中文 IME 候选窗/组字尚未用真实输入法自动化跑过（CPUI `text_input` 标准能力，Unicode 文本已验证），M2 前需人工确认一次。
4. 测试用 `xan.exe` 放在 `target/debug/plugins/windows-x86_64/`（target 已忽略），未改动仓库分发资源。

---

## 13. M2 实施记录（2026-12-24，第一刀：画布 + filter 执行闭环）

**状态：M2 已落地可交互的 CPUI 管道画布切片（本地工作区，未提交 Git）；61+ 命令、版本/模板/血缘/变量与 `cpui-test` 基线仍待后续 M2 迭代。**

| 项 | 实际落地 |
|---|---|
| CPUI fork | `https://github.com/tansen87/cpui` 分支 `easycsv-secondary`，rev `f4b108aef7cce431c980d04b6dccae930fef0810`（4 文件右键补丁：`secondary_down` / `secondary_released` 与 context/pointer/input 重绘）；`crates/app/Cargo.toml` 已改为该 git fork 固定 rev，离线可构建。 |
| 模块拆分 | `crates/app/src/flow/{mod,model,geometry,cut,snapshot,canvas}.rs`：`model` 节点/边/手势/动画状态；`geometry` 锚点/四方向 handle/贝塞尔控制点/线段矩形相交/点在多边形/环检测（BFS）+ 单测；`cut` 交点/中心角排序多边形/掉落向量/CSS cubic-bezier/直刀身绘制 + 单测；`snapshot` 2× Offscreen 卡片副本 + 预乘 alpha 双线性采样 + 逐像素逆变换/多边形裁剪生成 `Bitmap`；`canvas` `FlowState` 渲染与手势状态机。 |
| 节点与连线 | 节点为缩放在 `.scale(zoom).translate(pan)` 子树里的**真实 CPUI 控件**（input 卡片只读显示文件名/行×列/分隔符；filter 卡片含序号 badge、`xan` 标记和真实 `text_input` 表达式框，回车触发运行）；点击/Shift 多选、左键拖节点、空白左键平移、工具轨「平移/框选」切换、滚轮以指针为锚缩放、双击空白 fitView；边为贝塞尔曲线 + 箭头；右键在节点上拖到另一节点连线（拒绝自连/重复边/BFS 环检测，顶部 notice 提示）；右键空白拖出直刀身切割；右键拖拽期间刀身/待删边红虚线/节点红色外描边 + 1px 接缝实时预览。 |
| 选择 / 编辑 | 框选（可 Shift/⌘ 叠加）选中 filter 节点；`Ctrl+C / X / V` 复制/剪切/粘贴（重映射 id 并保留选区内边）；`Delete/Backspace` 删除；`Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` 撤销重做（拖动与表达式输入按 1.2s 分组，最多 80 步）；复制仅按选中 filter、输入节点不可删/不可切；文本输入聚焦时让出 Delete/Ctrl+C/V/Z 给 CPUI 输入框。 |
| 切刀保留文字 | 松手时对命中 filter 生成 `CardSnapshot`（`Offscreen::new_transparent(w,h,2.0)` + `Context::frame` 渲染与节点一致的卡片副本，保留 badge/title/表达式文字/底色边框）；740ms 掉落期每帧按切割多边形对快照做旋转/平移/裁剪并双线性采样为 `Bitmap::from_rgba`，用绝对定位 `ui.image` 绘制两片（A: `dx,dy,+rotation`；B: `-0.6dx,1.2dy,-rotation`，前 12% hold，后段 ease-out 淡出）；200ms 删边、740ms 删节点，220ms 刀身淡出；松手前卡片保持真实控件，文字可见。 |
| 命令/参数面板 | `Ctrl+F` 或工具栏「添加步骤」打开命令面板（`palette_open`：搜索框 + 过滤后的命令行，Escape/取消关闭）；当前先接入 `filter`（点击行或回车在右侧空位添加节点、自动选中），节点卡即参数面板（内嵌表达式输入）；面板文案注明其余命令后续迁移。 |
| 执行与结果联动 | `FlowState::pipeline_expressions()` 对 filter 节点按 filter↔filter 边做 Kahn 拓扑排序（同层按 x 排序，忽略 input 边）生成执行顺序；`app.rs` 替换 M1 线性 `steps`，canvas 更改（增删/拖动/连线/切割/表达式编辑/撤销重做）后由 `graph_changed` 清空旧结果并回到源表预览；运行仍走 `TaskEngine::run_filters` → xan → 结果表 / 错误卡 / 导出 CSV。运行中画布锁定编辑，仅允许查看/选择，防止执行期间改图。 |
| 验证（Windows 实机） | `cargo test --offline --locked -p easycsv-app`：**12 passed**（新增 flow geometry/cut/snapshot/canvas 9 测 + 原 3 测）；`cargo build` 通过。实机流程：打开 CSV → 画布输入卡显示 → 命令面板添加 filter → 右键 input→filter 连线（贝塞尔+箭头）→ 在缩放节点内输入 `amount > 150` → 运行得 16 行 / 77.0ms / 导出按钮出现 → 右键斜切 filter：预览显示刀身/红框/接缝，松手两片带文字掉落并删边删节点，结果自动回到源表 → `Ctrl+Z` 恢复节点与文字 → 拖动节点、框选、Delete 删除、撤销恢复、滚轮 72% 缩放、双击 fit（~110%）、72% 缩放下切割落点/缩放正确 → 连两条 filter 后反向连线被拒并显示「会形成循环，无法连接」。截图在 `target/m2_*.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 命令面板当前只有 `filter`，完整 61+ 命令元数据/参数表单（080/081/031）未迁；② 版本/模板/血缘/变量基础版未做；③ `cpui-test` 仍未接入（本机离线未配置该 crate）；④ 100 节点帧率与切刀单帧耗时未做基准（当前命中节点通常 1–3 个，快照按需生成）；⑤ 切刀亮暗主题与 150% DPI 截图对照未跑；⑥ 真实中文 IME 组字仍待人工确认；⑦ 画布当前只渲染打开文件后的 input + filter 节点，更多节点类型（输出/结果表/join 等）随 M2 后续命令接入。 |

---

## 14. M3 实施记录（2026-12-24，第一刀：主工作台）

**状态：M3 主工作台切片已落地（本地工作区，未提交 Git）；完整右侧单槽 ViewDock、简易模式全量引导浮窗、结果流式导出与标签会话持久化仍待后续迭代。**

| 项 | 实际落地 |
|---|---|
| 多标签页 | 新增 `crates/app/src/workbench/{mod,render}.rs`：`Workbench` 持有 `Vec<TabState>`、当前激活 tab、队列与执行历史；每个 tab 独立持有文件预览、`FlowState`、运行状态、结果/错误、日志、底部面板选择；顶栏下 tab strip 显示文件名 + 运行/排队后缀 + × 关闭按钮 + 「新建标签页」；打开 CSV 时活跃 tab 为空白则复用，否则新开 tab；关闭运行中 tab 会取消其 run 并触发队列补位。 |
| 并发运行调度 | `Workbench` 调度器：并发上限读取 `config.max_concurrent_runs`（默认 4，clamp 1–16）；同一 tab 不重复启动；超上限或队列非空时 run 进入 `Queued`（tab 标签显示「排队中」、运行按钮 loading、`取消` 可移除排队项且不占名额），活跃 run 完成后 `pump_queue` 按 FIFO 自动启动；取消 running 只对当前 run_id 调用 `cancel_pipeline`；`AppEvent::PipelineFinished` 按 run_id 路由回发起 tab，互不覆盖结果。 |
| 底部停靠抽屉 | 画布下方单槽底部 dock（设计 084 顺序）：`日志` 固定第一位、`结果`、`运行`，支持收起/展开；结果页签显示完整错误卡/成功 meta/截断提示/虚拟表（或切换源文件预览）；运行页签展示执行历史；日志页签见下。 |
| 日志面板 | 每个 tab 保存最近 500 条内存日志（时间/级别/标签/消息），同时 `TaskEngine::append_log` 异步写入 core `logs::append_log`（`<exe>/data/logs/easy-csv-YYYY-MM-DD.log`）；面板支持「当前标签页 / 全部标签页」切换、级别下拉（全部/信息/警告/错误）、关键词搜索、虚拟表滚动；打开文件、开始/排队/取消/完成/失败/导出均会写日志。 |
| 执行历史 | 复用 core `storage::{load_execution_history,save_execution_history,clear_execution_history}`（`execution_history.db`）；启动时加载最近 100 条，每次 run 完成写入（成功/失败/取消；含 tab 名、开始时间、行数、耗时、摘要）并插入内存历史；运行页签支持「清空历史」并同步 core DB。 |
| 简易模式 | 顶栏「简易 / 高级」切换；简易模式左右两栏：左=输入预览（前 16 行）+ 行×列统计，右=线性 filter 步骤（与高级画布共享同一 `FlowState`，增删/编辑自动维护 input→filter 链并重连中间删除步骤）、状态行与「运行并导出」；运行成功自动弹出保存对话框（默认 `<stem>_filtered.csv` 同源目录），复用既有导出链路；运行中锁定输入。 |
| 空状态/示例数据 | 空状态新增「打开示例数据」：`TaskEngine::ensure_sample_data` 调 core `samples::ensure_sample_data` 写入/复用 `samples/easy-csv-sample-sales.csv`，事件返回路径后自动在空白 tab 或新 tab 打开；空状态文案更新为 M3。 |
| 核心 Bug 修复 | `crates/core/src/pipeline.rs` 原先按 `param.value == "true"` 判定布尔 flag，导致位置参数表达式恰好为 `true` 时被拼成 `--expression` 报 `Unknown flag`；抽出 `push_command_param`：位置参数始终按值传递（不转 flag），非位置参数才支持 `true` 布尔 flag；补单测 `positional_true_value_is_an_argument_not_a_flag`。 |
| UI/事件调整 | `TaskEngine` 的 `CsvLoaded`/`CsvExported` 事件带 `tab_id` 以路由多标签；新增 `SampleReady` / `HistoryLoaded` / `HistoryCleared` 事件及 `save_history` / `append_log` 异步方法；窗口标题「Easy Csv — Native M3」、徽标「原生壳 M3」；新增约 50 个中英文 i18n key。 |
| 验证 | `cargo test --offline --locked -p easycsv-core --lib`：**219 passed**（新增位置参数 `true` 回归）；`cargo test --offline --locked -p easycsv-app`：**20 passed**（新增 workbench 日志过滤/历史 JSON 往返/tab 关闭/排队条件/取消排队/结果失效保护 + flow 简易链重连）；`cargo check --offline --locked -p easycsv-app` 通过。实机（Windows，`target/debug/EasyCsvNative.exe`）：① 空状态「打开示例数据」写盘并打开样本，画布 + 日志 dock 正常；② 添加 filter 输入 `true` 运行得 219 行 / 78ms，结果自动切到 dock 结果页；③ 打开第二个 CSV 新 tab，tab strip/×/日志仅当前/全部切换正常；④ 临时将 `max_concurrent_runs` 设为 1，tab1 运行 600 万行 CSV（结果 6,000,000 行 / 428.0ms）时 tab2 启动运行显示「排队中」+ 取消按钮 + WARN 日志 + 画布锁定，tab1 完成后 tab2 自动启动并独立得到 219 行结果，结果与日志按 tab 正确路由；⑤ 运行页签显示 7 条持久化历史（含成功/失败/摘要）并可清空；⑥ 简易模式「运行并导出」自动打开保存对话框，确认后落盘 `easy-csv-sample-sales_filtered.csv` 7,905 bytes。截图在 `target/m3_*.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 右侧单槽 ViewDock（概览/版本/血缘/变量，设计 076）未做，当前只有底部单槽 dock；② 简易模式步骤仍只有 filter 表达式输入，未接 089 的 25 个引导式快捷操作表单（031）；③ 并发上限只读 `config.db`，未做设置页数字控件；④ 运行输出仍整段读内存（M1 遗留），600 万行运行耗时 428ms、导出完整；流式写临时文件 + 抽样预览留后续；⑤ `session.rs` 标签快照持久化/恢复未接；⑥ 拖拽打开文件、最近文件、多标签横向溢出滚动未做；⑦ 取消排队通过单测验证，真实排队取消按钮未单独点测；⑧ 日志大表虚拟滚动复用 CPUI table，级色/高亮与导出日志未做；⑨ M2 遗留（61+ 命令、版本/模板/血缘/变量、cpui-test、100 节点基准、亮暗/DPI 对照）仍在。 |

---

## 15. M2 续作实施记录（2026-12-24，第二刀：61 命令目录 + 参数面板 + 通用命令执行）

**状态：M2 命令体系基础已落地（本地工作区，未提交 Git）；native/plugin 命令执行、版本/模板/血缘/变量、`cpui-test` 与性能基线仍待后续迭代。**

| 项 | 实际落地 |
|---|---|
| core 命令目录 | 用旧版 TS 元数据导出并压缩 `crates/core/assets/commands.json`（61 命令、446 参数）；新增 `crates/core/src/commands.rs`：`CommandSpec`/`ParamSpec`（kind、default、required、options、positional、descriptionCn）、`all_commands`/`categories`/`find_command`、`default_params`、`missing_required`、`runnable_via_xan`（native 5 个标为不可运行）；3 个单测锁定命令/参数计数与默认值。 |
| 模型泛化 | `FlowNode` 增加 `NodeKind::Command`、`command_id`、`params: BTreeMap<String,String>` 与 `input/filter/command` 构造器、`is_step`/`command_name`；新增 `StepCommand { node_id, command_id, missing_required, command }`；`snapshot.rs` 泛化为 `snapshot_step_card(theme,index,title,body,w,h)`，切刀掉落仍保留卡片文字（含命令名与参数摘要）。 |
| 命令面板 | `Ctrl+F` 或「添加步骤」打开，输入框自动聚焦；搜索覆盖 id/名称/英文说明/中文说明/分类；`scroll` 列出全部匹配命令，native 命令禁用并标注「原生，暂未接入」，plugin 标注「插件」；点击或回车（首个可运行项）添加 Command 节点；面板底部显示匹配数 / 61。 |
| 参数面板 | Command 节点卡显示序号、命令名、「参数」按钮及一行参数摘要；缺必填参数时以 `theme.danger` 显示「必填参数: …」。点击「参数」打开锚定节点右侧的卡片（clamp 在画布内），按 `ParamSpec` 渲染 `checkbox`（flag）、`select`（select）、`text_input`（文本/数字），编辑写回节点 `params` 并按 1.2s 分组撤销；Esc/× 关闭，输入聚焦时让出 Delete/Ctrl+C/V/Z；运行中禁用。 |
| 通用画布步骤 | 选择/拖动/框选/复制/粘贴/删除/切刀/序号从 Filter 推广到所有 `is_step()` 节点；`step_order()` 对 Filter+Command 统一 Kahn 拓扑排序（忽略 input 边、同层按 x）；`step_commands()` 合并默认参数、校验必填并调用 `serialize_command_params`（flag `"true"`/`""`、位置参数 `is_positional=Some(true)`、其余 `--name value`）生成真实 `PipelineCommand`；`pipeline_expressions()` 保留给简易模式。 |
| 执行联动 | `TaskEngine::run_commands` 成为通用执行入口（`run_filters` 保留包装）；`Workbench::start_run` 改为校验 `flow.step_commands()`：无步骤提示 `no_steps`；缺必填参数时 `open_panel` 选中节点并提示「请填写步骤的必填参数」（filter 仍用 `filter_expr_required`）；`QueuedRun` 改存 `commands`。画布高度 228→268，底部 dock 264→232，为参数面板留出空间。 |
| 验证 | `cargo test --offline --locked -p easycsv-core --lib`：**222 passed**；`cargo test --offline --locked -p easycsv-app`：**24 passed**（新增 filter 序列化、command 默认参数/flag/select、command 排序/复制/删除/撤销、native 命令拒绝 4 测）；`cargo check` 无警告。Windows 实机（样本 `easy-csv-sample-sales.csv`）：`Ctrl+F` 搜索 `sort` 添加节点 → 参数面板 `select=金额`、勾选 `--reverse` → 运行得 219 行按金额降序、耗时 97.0ms；再添加 `select` 不填 `selection` 点击运行被阻断并自动打开参数面板；「参数」面板 × 关闭、命令面板取消正常。截图 `target/m2iter_00_launch.png` … `m2iter_10_missing_run.png`（未入库）。 |
| 已知取舍 / 遗留 | ① native 命令（`batch-search/batch-from/batch-to/chart/duckdb`）与 plugin（`pinyin/duckdb`）仅展示/禁用，尚未接入执行；② 参数校验只做元数据必填非空，未做类型/枚举/列名交集与表达式语法校验；③ select 参数当前仅当元数据 options 非空时下拉，列名类参数仍是文本框（缺列名补全）；④ 参数面板宽 360、滚动区随画布高度自适应，超长描述/参数选项还需精修；⑤ 版本/模板/血缘/变量基础版与 `cpui-test` 仍未做。 |

---

## 16. M3 续作实施记录（2026-12-24，第二刀：右侧单槽 ViewDock + 变量/版本）

**状态：M3 右侧单槽 ViewDock（设计 076 方案 A）已落地（本地工作区，未提交 Git）；指南浮窗、流式输出、session 持久化、并发设置 UI 与拖拽/最近文件仍待后续迭代。**

| 项 | 实际落地 |
|---|---|
| 布局与入口 | 高级模式且有文件时，主区域改为「左侧画布+底部 dock（fill） + 右侧 ViewDock（320 面板 + 40 页签栏）」；顶栏 tab strip 右侧新增「概/版/缘/量」四个快捷按钮，点击切换单槽面板（再点关闭），支持 `Alt+1..4`；无文件或简易模式不渲染 dock，左侧占满窗口。面板切换不改变画布状态。 |
| 数据概览 | 打开面板时按需调用 core `profile_csv`（xan stats）并通过 `parse_csv_text` 解析；卡片逐列显示类型 badge、非空/空值数、数值列 `sum · mean`、日期/文本列 `min ~ max` 或 `lex_first ~ lex_last`；支持刷新、加载 spinner 与错误展示（`profile_loading/profile_failed/profile_empty`）。 |
| 版本控制 | 以文件路径 FNV-1a 生成稳定 pipeline id（空白 tab 用 tab id），读写 core `storage::{load,save}_pipeline_versions`（`<data>/versions/<id>.json`）；支持命名保存当前 `FlowState::graph_json()`（节点/边/命令参数，含步数）、恢复（`load_graph_json` 校验并清空选择/撤销/剪贴板/切割/参数面板，随后 invalidate 结果）、删除；运行中禁用保存/恢复/删除。 |
| 数据血缘 | `compute_column_lineage` 跟踪源列到当前列的链路：`select` 按 selection 保留/新建列，`drop` 将移除列收入「已移除」分组，其它步骤追加步骤名；面板显示列数/已移除数与每列 `步骤 → 步骤` 链。 |
| 管道变量 | `FlowNode/FlowState` 新增 `extract_placeholders`/`resolve_placeholders`（沿用 `[A-Za-z_]\w*` 与未知占位符原样保留语义）；`variable_refs()` 按拓扑序去重收集 `{{name}}` 及来源命令/参数；变量面板逐项显示上下文与取值输入框；`step_commands_with_vars()` 在序列化前替换参数值与 filter 表达式，未知变量留原样；`Workbench::start_run` 改用该入口。 |
| 交互安全/细节 | ViewDock 文本框聚焦时通过 `ViewDockActions.text_focused` 通知画布让出 Delete/Backspace/Ctrl+C/V/Z，避免编辑版本名或变量时误删节点；版本 id 追加序号防同秒碰撞；概览空 `mean` 的日期列改走 `lex_first ~ lex_last`。 |
| 验证 | `cargo test --offline --locked -p easycsv-app`：**30 passed**（新增变量解析/未知占位符、graph_json 往返与错误输入、版本 JSON 往返、ViewDock 单槽切换、血缘 select/drop 与通用步骤 7 测）；Windows 实机（样本 `easy-csv-sample-sales.csv`）：打开概览显示 5 列统计（日期显 `2026-07-01 ~ 2026-08-31`、地区/品类显字典序区间、金额/数量显 `sum · mean`）→ 版本面板保存 v1（1 步）并写盘 `target/debug/versions/native-6e21deba1dc9797c.json`，重启后重新打开样本可读回 v1（验证后已清理测试版本文件）→ 删除节点后恢复版本成功回填 search 节点 → 血缘面板显示 5 列经 `search` → 变量面板识别 `sort.select = {{col}}`，填入 `金额` 后运行得 219 行 / 95.0ms；`Alt+1` 实机验证可切换概览面板。截图 `target/m3iter_00_launch.png` … `m3iter_15_profile_fixed.png`（未入库）。 |
| 已知取舍 / 遗留 | ① ViewDock 宽度固定 320（未做 280–420 拖宽/双击复位）；② 版本控制只按当前文件路径存流程快照，不含变量值、运行结果与视图状态；③ 血缘对 `groupby/agg/rename` 等重组命令仅记录步骤名，未逐列推导；④ 概览每次打开/刷新调用 xan stats，未接 `load_profile_cache`/`save_profile_cache`；⑤ 变量值不跨重启保存；⑥ 指南浮窗/流式输出/session 持久化/并发设置 UI/拖拽最近文件仍待做。 |

---

## 17. M4 实施记录（2026-12-24，第一刀：工具菜单 + 格式转换）

**状态：M4 工具集首个原生工具「格式转换」已落地（本地工作区，未提交 Git）；其余 11 个文件工具（合并工作簿/好/坏行/按行拆分/编码/CSV 对比/清洗/按组枚举/模板/批量筛选等）与工具运行计时仍待后续迭代。**

| 项 | 实际落地 |
|---|---|
| 工具入口 | 顶栏新增「工具」按钮，使用 CPUI `dropdown_menu` + `menu_item` 提供「格式转换」与「转为 Excel」；「转为 Excel」打开同一对话框并自动加入当前活动 CSV、预选 Excel 目标；菜单与对话框与画布/工作台互不干扰。 |
| 对话框骨架 | CPUI 模态 `ui.dialog("convert-format")`（Esc/遮罩关闭，关闭时若在运行会自动请求取消）；内容宽 480，正文放入 `scroll().h(440)` 滚动区，底部提示与「关闭/开始转换/取消」固定在滚动区外；转换完成后 `scroll_to_end` 自动滚到汇总与逐文件状态。 |
| 源文件 | 「添加文件」（`FileDialog::open_files`，带支持格式过滤）、「添加文件夹」（`FileDialog::open_folder`，位于添加文件夹右侧的「包含子文件夹」checkbox；切换时按当前 roots 重扫）、「清空」；列表显示文件名/格式 badge/不支持 badge 与逐文件 × 移除（记入 excluded，重扫仍排除）；扫描中 spinner、扫描失败与警告提示。 |
| 目标格式 | 主列表 9 项：Excel `.xlsx`、CSV、JSON、JSONL、Markdown、HTML、纯文本 TXT、LaTeX `.tex`、NumPy `.npy`；按 4/4/1 三行排列；扫描结果全为 CSV 时智能默认 Excel，否则默认 CSV（用户手动选择后不再覆盖）。 |
| 输出与覆盖 | 默认「源文件同目录」，可切「指定目录」并输入或用 `FileDialog::open_folder` 选择；指定目录为空或无可转换文件时禁用开始；红字明示「同名文件将被覆盖；转换先写 .part 再原子替换」（core 已有实现）。 |
| 进度/取消/结果 | 运行中显示 spinner、当前 index/total、正在处理文件名与实时耗时（`Instant`），提供「取消」按钮调用 core `cancel_convert` 并显示「正在取消，当前文件完成后停止…」；逐文件状态等待/转换中/成功(→ 输出名)/失败(错误原因)/跳过/已取消；完成后汇总「转换完成/已取消 · 成功 · 失败 · 跳过 · 耗时」，可「打开输出目录」（`storage::reveal_paths`）与「清空记录」。 |
| 上次记录 | 完成或部分成功后写入 `config.db` 的 `convert_last_record`（`get/set/clear_convert_last_record`，替代旧 localStorage）；重开对话框时回放上次目标格式与指定目录，并在无当前汇总时展示「上次转换 …」摘要与输出目录入口。 |
| 任务通道 | `TaskEngine` 新增 `scan_convert_sources` / `convert_files`（`ConvertSink` 实现 `EventSink`，把 `CoreEvent::ConvertProgress` 转 `AppEvent::ConvertProgress`）/ `cancel_convert` / `reveal_paths` / `save_convert_last_record` / `clear_convert_last_record`；`drain()` 对进度事件不递减 pending，保证转换期间持续重绘、完成事件才结束挂起状态。 |
| 验证 | `cargo test --offline --locked -p easycsv-core --lib`：**222 passed**；`cargo test --offline --locked -p easycsv-app`：**33 passed**（新增默认目标、上次记录 JSON 往返、进度/取消状态与取消请求 3 测）；`cargo check` 无警告。Windows 实机：① 打开示例 CSV → 工具 → 转为 Excel → 自动得到 `easy-csv-sample-sales.csv` 1 个文件且目标 Excel → 开始转换成功 `成功 1 · 失败 0 · 跳过 0 · 0.0s`，写盘 `target/debug/samples/easy-csv-sample-sales.xlsx`（11,349 bytes），状态行显示 `→ easy-csv-sample-sales.xlsx 成功`；② 工具 → 格式转换（空状态）可打开对话框且开始按钮禁用，记忆上次目标；③ 添加文件选择 `a.csv`/`b.json`（添加文件夹原生选择器也已验证可打开）；选 CSV 目标批量运行：`a.csv` 跳过、非法 JSON（UTF-8 BOM）失败且逐文件错误隔离（`成功 0 · 失败 1 · 跳过 1`），修正 JSON 后重跑 `b.json → b.csv` 成功（`成功 1 · 失败 0 · 跳过 1`），`target/convert-test/b.csv` 19 bytes。截图 `target/m4iter_00_sample_tools.png` … `m4iter_15_batch_ok.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 文件夹递归扫描与取消按钮依赖 core 既有测试（本轮仅实机验证原生选择器打开与添加文件路径，未自动化跑大文件取消）；② 仅实现 9 项目标格式主列表，P1 高级选项（强制分隔符、JSON nulls/omit、Markdown limit、select 等）未做；③ 上次记录仅保存摘要/目标/输出路径，不保存源文件列表；④ 其余 11 个工具、工具运行中计时（077）、失败项复制、拖拽多文件进对话框与旧版工具入口顺序对齐仍待 M4 后续迭代；⑤ 对话框正文固定 440 高滚动区，极端小窗口（<700 高）可能需继续压缩。 |

---

## 18. M4 实施记录（2026-12-24，第二刀：其余 7 个文件工具）

**状态：M4 已补齐 core 现成能力覆盖的 7 个文件工具（本地工作区，未提交 Git）；DuckDB 表浏览、模板对话框、批量筛选/转换、工具运行中计时（077）与合并工作簿的高级 sheet 勾选/格式选择仍待后续。**

| 项 | 实际落地 |
|---|---|
| 工具菜单 | 「工具」下拉菜单扩展为 9 项：格式转换、转为 Excel、合并工作簿、分离好/坏行、按行拆分、编码转换、CSV 对比、清洗特殊字符、按组枚举；每项打开独立 CPUI 模态对话框。 |
| 统一表单骨架 | 新增 `tools/simple.rs`：`SimpleTool` 枚举（id/标题/说明）+ `SimpleToolsState`（切换工具重置表单；保留结果/错误/运行态；文件对话框回填 `apply_pick`）；对话框宽 480、正文 `scroll().h(410)` + 结果自动 `scroll_to_end`、底部「关闭/运行」；运行中显示 spinner 与实时耗时；表单校验（必需文件/整数/分组列/sheet 过滤等）在 `build_job` 本地返回本地化错误。 |
| 合并工作簿 | 支持添加多个工作簿或文件夹（递归 checkbox、移除单项/清空）；输出形态 `single`（合并为一张表）/`by_sheet`（按 sheet 拆文件，需填输出 sheet 名列表与输出目录，索引工作表与输出 sheet） / `multi_sheet`（一个工作簿多 sheet）；sheet 模式 `first`/`all`/`name`（name 时填 sheet 名）；列对齐 `union`/`strict`；输出工作簿默认 `merged_output.xlsx` / `merged_multi.xlsx`；结果显示输出来源/行数/列/耗时/警告/跳过。 |
| 分离好/坏行 | 输入文件、分隔符、预期列数（空=自动）、跳过行数、输出目录（空=源目录）、无表头；调用 core `separate_csv`（quoting 开、非流式），结果给出好/坏行数与各自路径。 |
| 按行拆分 | 输入文件、每文件行数（默认 10000，必须 >0）、输出目录、无表头；调用 core `split_lines`，结果给出文件数/总行数/前 5 个 part 路径。 |
| 编码转换 | 输入文件、源/目标编码下拉（utf-8/gbk/gb18030/utf-16le/utf-16be/latin1）、输出文件（默认 `<stem>_<目标编码>.csv` 可改/另存）；调用 core `convert_csv_encoding`，结果给出输出路径与读/写字节数。 |
| CSV 对比 | 文件 A/文件 B、分隔符、关键列索引（可选，0 起逗号分隔）；调用 core `diff_csv_files`（整行匹配或主键匹配），结果给出相同/缺失/新增/修改计数与关键列索引。 |
| 清洗特殊字符 | 输入/输出文件（默认 `<stem>_cleaned.csv`）；复选 移除 CR/合并空行/制表符转空格/移除引号/合并引号内换行 + 自定义移除字符；调用 core `clean_special_chars`，结果给出输出/行数/删除与替换字符数/未闭合引号行/耗时。 |
| 按组枚举 | 输入文件、分组列、序号列名（默认 `index`）、分隔符、跳过行数、输出目录、按分组排序 checkbox；调用 core `enumerate_by_group`（quoting=true, flexible=false），结果给出输出/行数/分组数/列映射/耗时。 |
| 任务通道 | `SimpleToolJob` 7 变体由 `TaskEngine::run_simple_tool(tool_id, locale, job)` 在 tokio 上执行，结果格式化为多行本地化摘要经 `AppEvent::SimpleToolFinished { tool_id, result }` 返回；`SimpleToolsState::apply_finished` 校验当前 tool_id 后回填。 |
| 验证 | `cargo test --offline --locked -p easycsv-core --lib`：**222 passed**；`cargo test --offline --locked -p easycsv-app`：**35 passed**（新增简单工具切换重置/必填校验/CSV 对比关键列、合并工作簿 by_sheet 校验 2 测）；Windows 实机：工具菜单完整显示 9 项；打开「按行拆分」→ 通过原生文件选择器选入示例 CSV（219 行）→ 每文件 100 行 → 运行显示「文件数: 3 → .../samples · 行数: 219 · 耗时: 0.00s」并列出 3 个 part 路径，磁盘生成 `easy-csv-sample-sales_part1/2/3.csv`（3625/3630/720 bytes）。其余 6 个工具复用同一骨架与 core 已有单测，未逐个实机跑。截图 `target/m4iter_16_tools_menu_all.png` … `m4iter_18_split_done.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 简单工具无取消按钮（core 对应 API 未暴露取消，除格式转换外）；② 合并工作簿仅输出 xlsx，输出形态三选在单选/多 sheet 时未支持选输出格式，by_sheet 的 sheet 过滤用逗号文本输入而非勾选列表，高级 source_column/out_delimiter 固定默认；③ CSV 对比仅显示计数，不显示逐行差异表；清洗/按组/分离/编码沿用 core 默认参数（如 quoting/flexible 固定）；④ DuckDB 表、模板对话框、批量筛选/转换、工具运行中计时（077）、失败项复制、拖拽文件进工具仍待 M4 后续；⑤ 每个工具独立对话框而非统一工作台，切换工具会重置表单（不记忆上次输入，除格式转换外）。 |

---

## 19. M4 实施记录（2026-12-24，第三刀：运行计时 + 模板 + DuckDB 表 + 合并输出格式）

**状态：M4 剩余工具对话框与运行态细节已补齐（本地工作区，未提交 Git）；批量筛选/批量转换两个旧画布节点仍保持 native 命令禁用。**

| 项 | 实际落地 |
|---|---|
| 工具运行计时（077） | 工具下拉菜单在格式转换或简单工具运行中，在标题后追加 `● x.xs` 实时计时（基于 `ConvertToolState::started_at` / `SimpleToolsState::started_at`）；计时随任务 pending 触发的重绘刷新；简单工具运行中关闭对话框不中止任务，重新从菜单打开同一工具可继续查看运行/结果；格式转换关闭对话框不再自动取消，只能点取消按钮，重开可恢复进度/汇总。未实现独立右对齐计时列（CPUI `menu_item` 仅文本），以标题后缀近似。 |
| 模板对话框 | 新增 `tools/templates.rs` + `TemplateEntry {id,name,description,created,updated,graph}`；`TaskEngine::{load_templates,save_template,delete_template}` 走 core `storage::{load,save,delete}_pipeline_template` 并回发 `AppEvent::TemplatesLoaded`；对话框支持保存当前活动画布为模板（空名称/空画布本地校验；取 `FlowState::graph_json()`）、列出模板（名称/更新时间/说明）、应用（`load_graph_json` 回填活动 tab 并 invalidate 结果，运行中禁用）与删除；另加 1 个解析单测。旧版 React 模板使用 `snapshot` 字段，本轮原生只读/写 `graph` 字段，未做双向兼容。 |
| DuckDB 表浏览 | 新增 `tools/duckdb.rs` + `DuckdbState`；工具菜单新增「DuckDB 表」，支持输入或 `FileDialog::open_file` 选 `.duckdb/.ddb`，`TaskEngine::list_duckdb_tables` 调 core `tabular::list_duckdb_tables` 列出 schema.name/kind，点击表触发 `read_duckdb_preview`（core `read_tabular_file(table=Some, limit=50)`）显示前 50 行、前 8 列；加载 spinner 与错误红字展示。本机 `target/debug/plugins/windows-x86_64/` 仅 `xan.exe` 无 DuckDB 插件，实机只能验证打开对话框与缺插件错误路径，真实表浏览依赖插件安装。 |
| 合并工作簿输出格式 | `SimpleToolsState` 增加 `output_format`（默认 `xlsx`）；非 `multi_sheet` 时表单显示 XLSX/CSV 下拉，输出默认文件名/扩展名随格式变化；`multi_sheet` 强制 `xlsx`；`ExcelMergeRequest.output_format` 使用有效格式。 |
| 验证 | `cargo test --offline --locked -p easycsv-app`：**36 passed**（新增模板 JSON 往返/坏负载解析 1 测）；`cargo fmt -p easycsv-app` 已跑；Windows 实机：工具菜单显示 11 项（含模板、DuckDB 表）；打开模板对话框，输入名称后空画布保存提示「当前画布没有可保存的步骤」；模板保存/应用与 DuckDB 列表未做完整实机自动化。截图 `target/m4iter_19_menu_final.png`、`m4iter_20_templates.png`、`m4iter_21_templates_save.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 批量筛选/批量转换（旧 `batch-search`/`batch-from`/`batch-to`）仍为画布 native 命令，未接原生工具；② DuckDB 预览只显示前 8 列/前 50 行且本机缺插件未做端到端；③ 模板未兼容旧 `snapshot`，保存操作不阻止覆盖同名模板；④ 简单工具无取消；⑤ 格式转换关闭对话框后重开可恢复状态，但应用退出会丢失运行中任务（与旧版一致）。 |

---

## 20. M5 实施记录（2026-12-24，第一刀：设置面板自动保存 + 每日更新检查）

**状态：M5 第一个垂直切片已落地（本地工作区，未提交 Git）：右侧设置 Sheet（分组/搜索/300ms 防抖自动保存/关闭 flush）+ 启动每日一次静默检查与手动检查客户端（GitHub/Gitee，仅检查与打开下载页）。帮助中心、快捷键录制、插件管理/下载前缀、图表/词云、AI 面板/流式/历史、表达式编辑器与自更新下载安装仍待后续 M5 迭代。**

| 项 | 实际落地 |
|---|---|
| 设置入口与布局 | 顶栏「工具」右侧新增「设置」按钮，打开 CPUI 右侧 Sheet（`side(Right).size(760)`，替代 480px 模态，避免宽表单被裁切）；左侧分组导航「数据/运行/日志/更新」，右侧滚动内容；顶部搜索框按中英文标题/描述/关键词过滤跨组行，清空搜索回到当前分组。 |
| 设置项 | 数据：默认分隔符（`,`/`;`/Tab/`|`）、无表头、自动识别分隔符；运行：最大并发运行数（1–16）、双击适应画布、执行完成通知；日志：日志保留天数（0–365，0 不落盘）、运行开始时展开日志；更新：更新源（GitHub/Gitee）、每天自动检查更新、立即检查（含结果显示/说明/打开下载页）。 |
| 自动保存（设计 091 原生版） | 删除手动保存：每个控件改动立即写入 `SettingsState` 并按字段记录 `DebounceQueue` 时间戳，300ms 到期后合并为一次整份 `AppConfig` 保存（未知字段如 `plugin_download_prefix`/`shortcuts` 原样保留）；无输入时用 `ui.request_repaint_after` 定时触发到期保存；关闭 Sheet（按钮/Esc/遮罩）时 `flush()` 立即写出待保存改动；写失败保留界面值、红字提示并可「重试保存」并弹 Toast；「恢复默认」全部字段回默认并进入同一自动保存队列；底栏显示自动保存说明与最近保存时间。 |
| 运行态应用 | 保存后即时应用：默认分隔符、强制分隔符（`auto_detect_delimiter=false`）、无表头、最大并发数（更新 `Workbench::max_concurrent`）；`double_click_fit_view`、`show_execution_notification`、`log_retention_days`、`auto_show_log_panel` 当前只持久化，行为接线留后续。 |
| 更新检查客户端 | 新增 core `update.rs`：GitHub `releases?per_page=20` / Gitee v5 releases API，取最高 semver（忽略非 semver 标签），按平台选择安装包资产（Windows `-setup.exe` > `.msi` > `.exe`，跳过 uninstall 与源码包），校验下载 URL 主机（GitHub/Gitee 各自白名单），返回 `UpdateInfo {available, version, current_version, notes, date, download_url, asset_name, page_url, source}`；`open_release_url` 仅允许打开 github.com/gitee.com 的 https 链接。 |
| 每日一次（设计 092 原生版） | core `config` 新增 `auto_update_last_check_date`（本地 `YYYY-MM-DD`）；启动时 `schedule_daily_update_check` 延迟 5s，仅当开关开启且当天未检查时请求，**发起时**即记录当天日期（失败当天不重试）；手动「立即检查」不受每日限制但同样记录日期；静默检查失败不打扰，发现新版本弹常驻 Toast（引导到 设置→更新）；手动检查失败/结果显示在设置更新组。 |
| 任务通道 | `AppEvent` 新增 `SettingsLoaded` / `SettingsSaved { config, result }` / `UpdateChecked { manual, result }`；`TaskEngine::{load_settings, save_settings, schedule_daily_update_check, check_update_now}`；`AppConfig` 派生 `Clone`；设置读取/保存走 `spawn_blocking` 避免阻塞 UI。 |
| 验证 | `cargo test --offline --locked -p easycsv-core --lib`：**228 passed**（新增 update 模块 6 测：最高 semver、同/旧版本不可用、Windows/Linux 安装包选择与主机校验、Gitee 仅接受 Gitee 资产、每日一次判定、URL 主机拒绝）；`cargo test --offline --locked -p easycsv-app`：**40 passed**（新增设置 4 测：防抖按字段合并、flush 立即写出、配置往返保留未知字段、恢复默认标记队列）；Windows 实机：顶栏「设置」打开右侧 Sheet 正常加载；切换「无表头」后 80ms 查询 `config.db` 尚未写入、700ms 后写入 `no_headers=true`（验证 300ms 防抖）；再次切换后立即关闭，`config.db` 立刻写入 `no_headers=false`（验证关闭 flush）；搜索 `gitee` 只显示更新源行；更新组「立即检查」请求 GitHub 返回「已是最新版本 (0.8.9)」（当前版本 0.8.9）；启动后 `config.db` 出现 `auto_update_last_check_date=2026-12-24`（验证每日一次记录）。截图 `target/m5iter_00_launch.png` … `m5iter_08_flush_close.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 搜索过滤标题/描述/关键词，未做分组命中高亮与键盘上下选择；② 设置面板未包含语言/主题/主题色（顶栏已有语言/外观选择器）与 AI 配置；③ 快捷键录制、插件管理（安装/更新/卸载）与下载加速前缀行、帮助中心、图表 7 种+词云+导出、AI 面板/流式/历史、表达式编辑器均未做；④ 更新客户端只做「检查 + 打开下载页」，自下载/安装/验签留 M6；⑤ 每日检查日期存 `config.db` 而非旧版 localStorage，旧版未读该键，双轨期间两边各记各的；⑥ 若 5s 内退出应用则不发起检查，与旧版定时器语义一致。 |

---

## 21. M5 实施记录（2026-12-24，第二刀：可自定义快捷键 + 录制）

**状态：设置面板新增「快捷键」分组（设计 083 原生版）：13 个动作注册表、键帽录制/校验/冲突拒绝/Esc 取消/冲突提示/全部恢复默认，修改即时自动保存并即时生效。目前启动时直接分发的动作是 打开文件、新建标签页、执行、模板、日志抽屉、结果面板；其余动作（保存/导入/导出管道、撤销/重做、命令面板、AI 面板）键位可改并持久化，但分发仍待接各自模块。**

| 项 | 实际落地 |
|---|---|
| 注册表与 combo | 新增 `crates/app/src/shortcuts.rs`：`ShortcutAction` 13 项（与旧版 `SHORTCUT_ACTION_IDS` 同顺序/默认值：Mod+O/N/S/I/E/Z/Y/R/T/F、Alt+Q/R/A），`ShortcutMap` 支持 `from_json`（未知 id 丢弃、缺失/非字符串回落默认、坏 JSON 整表回落）、`to_json`、`get/set`、`conflict`、`differs_from_default`；combo ↔ CPUI `Shortcut` 互转（`combo_to_shortcut`/`combo_from_shortcut`，覆盖字母、方向键、Esc/Enter/Tab/Backspace/Delete/Space、F1–F12）；`is_usable_combo` 强制含 Mod/Alt 或 F1–F99；`combo_label` 生成键帽文本。 |
| 设置 UI | 设置 Sheet 新增第 2 组「快捷键」；顶部提示「点击键位后按下新组合，Esc 取消；修改立即保存并生效」，改过任意键位时右侧出现「全部恢复默认」；13 行动作标题 + 说明 + 150px 键帽按钮。搜索 `shortcut/hotkey/快捷键/键位` 或动作名均可命中，搜索时保留快捷键组标题一次。 |
| 录制行为 | 点键帽进入录制态（按钮主色显示「按下按键…」）；捕获 CPUI `input.shortcuts`：Esc 取消录制并**保持设置 Sheet 打开**（`ui.open_dialog` 抵消框架 dismiss，且不触发关闭 flush）；裸字母/仅 Shift 经 `input.text` 判定为无效，显示「需要 Ctrl / Cmd 或 Alt 组合（或 F1–F12）」并继续录制；与已有动作冲突时拒绝并显示「与以下动作冲突: <动作名>」，键位保持原值；合法组合立即写入 `SettingsValues.shortcuts` 并标记 `shortcuts` 字段，走 300ms 防抖整份保存（关闭 Sheet 仍 flush）。 |
| 持久化与即时生效 | 配置仍存 `AppConfig.shortcuts` JSON blob（键顺序按 13 个 id 序列化）；`SettingsValues::from_config/to_config` 读写该字段（旧 JSON 中未知 id 丢弃，其余字段如 `plugin_download_prefix` 保留）；NativeApp 启动从 config 读取 `ShortcutMap`，`SettingsSaved` 成功时同步替换内存表；`render_settings_dialog` 打开期间/录制中不触发全局分发。 |
| 原生分发 | `app.rs` 在每帧开头遍历注册表用 `ui.shortcut_pressed(combo_to_shortcut(...))` 收集命中：打开文件→原生文件对话框（实测 Ctrl+O 打开）、新建标签页、执行（有文件且未运行时启动当前 tab）、模板对话框、日志抽屉/结果面板（切换 `wb.dock_open` 与当前 tab `dock_tab`）。保存/导入/导出管道、撤销/重做、命令面板、AI 面板暂未接原生分发（命令面板仍由画布自己的 Ctrl+F 处理，不受自定义绑定影响，属已知差异）。 |
| 验证 | `cargo test --offline --locked -p easycsv-app`：**45 passed**（新增 shortcuts 5 测：默认表、merge 过滤/坏 JSON、JSON 往返、裸键拒绝与冲突检测、combo ↔ CPUI Shortcut 全 13 项往返）；`cargo check` 无警告。Windows 实机：设置快捷键组显示 13 个默认键帽；把「打开文件」录为 `Ctrl+Shift+O` 后 `config.db.shortcuts.openFile=Mod+Shift+O`；把「保存管道」录为已被占用的 `Ctrl+O` 时红字提示「与以下动作冲突: 新建标签页」且保持录制；录制中按 Esc 取消且设置 Sheet 不关闭；点「全部恢复默认」后自定义绑定清除；关闭设置后按 `Ctrl+O` 弹出原生「打开 CSV」文件对话框（验证自定义快捷键分发）。截图 `target/m5iter_09_settings_nav.png` … `m5iter_16_shortcut_dispatch.png`（未入库）。 |
| 已知取舍 / 遗留 | ① 组合仅支持「修饰键 + 单键」，不含序列/鼠标侧键；② 仅 6 个动作已接原生分发，其余键位可录制但不触发，命令面板/撤销重做仍用各模块内置键；③ 录制中裸键提示依赖 `input.text`，部分键盘布局/IME 组合下可能直接被吞无提示；④ 设置搜索未包含快捷键动作标题以外的别名（如具体动作 id 已加入隐藏关键词）；⑤ 快捷键组不在底部「恢复默认」范围（与旧版一致，恢复默认在组内）。 |

---

## 22. M5 实施记录（2026-12-24，第三刀：表达式编辑器）

**状态：原生表达式编辑器 Sheet 已落地（本地工作区，未提交 Git）：CPUI 多行等宽输入 + 字节区间语法底色 + 旧版 214 个 xan 函数目录补全 + 列补全 + 函数签名/参数序号提示 + Tab/↑↓/Esc/点击插入；从 filter 卡片与简易模式 filter 行的 `ƒx` 按钮打开，应用后回填 FlowState filter 节点。普通单行 filter 输入也接入语法底色。**

| 项 | 实际落地 |
|---|---|
| 纯逻辑（`expression/mod.rs`） | 移植旧 `highlight.ts` 的 tokenizer（whitespace/#comment/三引号字符串与 b 前缀/数字含小数指数/标识符 @列 与 word?/关键字/Functions 判定/正则/多字符操作符/标点/unknown，byte 范围覆盖全文）；`completion(expression, caret, columns)` 前缀补全（函数 > 关键字 > 列 > 操作符排序、按 label 去重、上限 20、空词/数字开头不补全）；`insert_completion`、`detect_function_context(函数名, 参数序号)`、`function_by_name`/`function_signature`、`highlight_ranges`（关键字/函数/字符串/数字/列/注释/操作符/未知使用主题色 alpha 底色）。 |
| 函数目录（`expression/functions.rs`） | 从旧版 `src/data/functions.ts` 的 `xanFunctions` 生成 214 项 `FunctionSpec { name, params, description, category }` 与 `XAN_KEYWORDS`，签名/参数与旧版一致。 |
| 编辑器 Sheet（`expression/editor.rs`） | 右侧 Sheet `size(600)`，标题/说明/可用列摘要（前 12 列 + 省略号）/多行 `textarea().mono().h(210).autofocus()`；输入带 token 底色高亮；输入当前词弹出最多 20 条补全列表（类型码 fn/kw/col/op + 签名/说明，选中项主色按钮）；Tab 接受当前建议、↑↓ 切换、点击插入、Esc 先清空建议不关闭 Sheet；显示函数签名、分类与当前参数序号；「应用」回填（空表达式禁用）与关闭。 |
| Tab 焦点修复 | CPUI 在 frame 末尾还会按 `Key::Tab` 移动焦点，导致按 Tab 接受补全后输入框失焦；新增 `refocus` 标记在下一帧再次 `ui.focus(&resp)`，实机验证 Tab 后继续输入生效。 |
| 入口与回填 | 高级画布 filter 节点输入行改为「带语法底色输入 + `ƒx` 按钮」；简易模式 filter 行同样加 `ƒx` 按钮并带语法底色；`FlowState.expression_edit_request` / `SimpleActions.open_expression` 请求；App 读取活动 tab 的 filter 表达式与 CSV headers 打开 Sheet，Apply 时按 tab_id 找到目标并调用 `FlowState::set_filter_expression`（记录撤销、invalidate 结果），运行中不覆盖。 |
| 验证 | `cargo test --offline --locked -p easycsv-app`：**51 passed**（新增 expression 6 测：tokenizer 分类与全文覆盖、函数/列/二进制/正则、补全前缀与排序/去重、空词/数字不补全与插入范围、函数上下文参数序号、214 项目录与签名）；`cargo check` 无警告。Windows 实机：打开示例 CSV → 简易模式 → 添加步骤 → 点击 filter 行 `ƒx` 打开表达式编辑器（显示 5 列可用列）；输入 `lo` 出现 `log / log10 / log2 / log_dist / lower` 补全；按 Tab 插入 `log(` 并显示 `log(x, base?) · Natural or custom base logarithm · number · 参数 1`，继续输入 `amount) > 1` 生效；点击「应用」后 Sheet 关闭，简易模式 filter 行显示带语法底色的 `log( amount) > 1`（测试输入带前导空格，表达式本身有效）。截图 `target/m5iter_17_sample_flow.png` … `m5iter_27_expr_applied.png`（未入库）。 |
| 已知取舍 / 遗留 | ① CPUI 文本输入只支持背景区间高亮（无逐字符前景色），语法高亮以 token 底色呈现而非旧版文字着色；② ↑↓ 切换补全会同时让 textarea 光标上下移动（接受时用 `select_text` 重置到插入点），未吞掉编辑键；③ 仅覆盖 filter 表达式入口，命令节点参数面板中的 expression 参数尚未挂 ƒx（命令节点的通用参数文本输入未替换为表达式编辑器）；④ 多行输入在 filter 卡片单行输入中只显示首行/滚动，折叠展示未做；⑤ 函数目录为静态移植，后续 xan 升级需重新生成；⑥ 无 DuckDB SQL 专用编辑器（旧 DuckdbEditor 未移植）。 |

---

## 23. M5 实施记录（2026-12-24，第四刀：DuckDB SQL 专用编辑器）

**状态：旧版 `DuckdbEditor.tsx` 已移植为原生 DuckDB SQL 编辑器 Sheet，并接入 `duckdb` 命令节点的 `sql` 参数（参数面板「SQL 编辑器」按钮）；同时放开调色板对 `duckdb` 命令的禁用（core 管道已有 `run_duckdb_chain`/顺序物化支持），使编辑器可从原生画布添加并编辑 DuckDB 步骤。**

| 项 | 实际落地 |
|---|---|
| 词表数据（`expression/duckdb_data.rs`） | 从旧版 `src/data/duckdb.ts` 生成：101 个 `DUCKDB_KEYWORDS`、54 个标量/聚合函数 `DUCKDB_FUNCTIONS`、5 个表函数 `DUCKDB_TABLE_FUNCTIONS`、8 个快捷模板 `DUCKDB_TEMPLATES`（含 DuckDB TABLE 的 `table_name` 占位）；常量 `DUCKDB_RELATION_HINT="input"`。 |
| 纯逻辑（`expression/duckdb.rs`） | 移植 `highlightSql` 为 `tokenize_sql`（`--`/`/* */` 注释、单/双引号及反斜杠转义与双写引号、数字小数指数、标识符/关键字/函数/`input` 特殊列高亮、操作符、标点；byte 范围覆盖全文）+ `sql_highlight_ranges`（主题色 alpha 底色）；补全 `sql_completion`（列（含 `input`）> 函数 > 关键字 > 表函数，同类按长度再字典序，上限 40，前缀匹配）；`insert_sql`、`render_template`（去尾部换行、`table_name` 替换）。 |
| SQL 编辑器 Sheet（`expression/duckdb.rs`） | 右侧 Sheet `size(640)`：标题/说明；模板按钮两行（SELECT */DuckDB TABLE/GROUP BY/WHERE + JOIN/WINDOW/PIVOT/CTE），点击追加到 SQL 末尾并定位光标到结尾；多行等宽 `textarea().h(260).autofocus()` + token 底色；输入当前词弹补全列表（`col/fn/kw/tbl` + 名称 + 签名），Tab 接受（无建议时缩进两空格）、↑↓ 切换、Esc 先清空建议不关闭 Sheet、点击插入，接受后下一帧 `refocus` 修复 CPUI Tab 焦点移动；底部显示当前建议类型/说明；「应用」（空 SQL 禁用）/「关闭」。 |
| 命令节点接入 | 调色板 `command_runnable` 允许 `spec.id == "duckdb"`（其余 native 命令仍禁用）；`FlowState.duckdb_edit_request` 由 `duckdb` 节点参数面板 `sql` 行的「SQL 编辑器」按钮触发；App 读取该节点 `params["sql"]` 与当前 CSV headers 打开 Sheet；Apply 按 tab_id 找节点，运行中不覆盖，否则 `FlowState::set_command_param(node, "sql", value)` 并 invalidate 结果。 |
| 验证 | `cargo test --offline --locked -p easycsv-app`：**57 passed**（新增 SQL 6 测：tokenizer 关键字/函数/input/数字/注释、字符串转义与双写引号、补全排序（列含 `input` > 函数 > 关键字 > 表函数）、空词不补全与插入、模板 `table_name` 替换、词表数量 101/54/5/8）；`cargo check` 无警告。Windows 实机：打开示例 CSV → Ctrl+F 搜 `duckdb` 可见并可添加命令节点 → 参数面板点「SQL 编辑器」打开 Sheet（8 个模板按钮、多行输入、`input` 关系提示）→ 输入 `sel` 出现 `kw select` → Tab 插入 `select ` → 继续输入 `* from input` → 点「应用」后 Sheet 关闭，节点卡显示 `sql=select * from input`、参数面板回填且「必填参数」消失。截图 `target/m5iter_28_palette.png` … `m5iter_34_sql_applied.png`（未入库）。 |
| 已知取舍 / 遗留 | ① CPUI 文本输入只支持背景区间高亮，SQL 关键字/函数/字符串等以底色呈现而非前景着色，`input` 用 selection 色底；② 与表达式编辑器相同，↑↓ 切换补全会同时移动 textarea 光标（接受时 `select_text` 重置到插入点）；③ 未做旧版 popover 锚定到输入词的浮层，补全列表固定在编辑器下方滚动区；④ `source_table` 暂传 `None`（原生尚未打开 `.duckdb` 作为输入文件，DuckDB TABLE 模板保留 `table_name` 占位）；⑤ 本机缺 DuckDB 插件，未实机执行 duckdb 节点（core 已有 duckdb 管道测试覆盖）；⑥ 标量函数目录 54 项与旧版一致，未额外扩充。 |

---

## 24. M5 实施记录（2026-12-24，第五刀：表达式/SQL 编辑器前景语法着色）

**状态：参照 `mysql2csv` 的「CPUI 无边框 textarea + `App::paint` 自绘上覆层」方案，把 DuckDB SQL 编辑器与表达式编辑器的语法高亮从「背景区间底色」升级为真正的前景文字着色（关键字橙红、函数青绿、字符串绿、数字棕橙、`input`/列蓝、注释灰）。**

| 项 | 实际落地 |
|---|---|
| 叠加层（`expression/overlay.rs`） | 新增 `SyntaxPaint`（text/caret/anchor/caret_rect/focused/font_size/背景/前景/各 token 颜色/selection/accent）、`SyntaxColors`（按主题亮暗从 mysql2csv 的调色板混色：keyword `0xB4431F↔0xE6A273`、function `0x2C6E73↔0x7BBFC2`、string `0x2F7D4F↔0x7CC59A`、number `0x9A5B13↔0xE0B06A`、column `0x34567C↔0x9FC0EE`、comment 用 muted_foreground）、`build_paint`；`paint_with_tokens` 按 `no_wrap` 行布局（与 CPUI 多行输入一致的 `Font::mono` 行高/1.5 行距）、用 `caret_rect` 反推滚动偏移、先铺背景再画选区与逐 token 彩色文字与光标；`paint_sql_overlay` 复用 `tokenize_sql`，`paint_expression_overlay` 复用 `tokenize`。 |
| 编辑器接入 | 两个编辑器 Sheet 的 textarea 改为 `unframed().no_wrap().h_fill()`，外层 `container` 固定高度（表达式 230 / SQL 280）+ 主题 surface 底/圆角/边框/padding；textarea 同级加 `.custom_area(TAG, FILL, FILL).pointer_events_none().absolute().inset(0.0)`；每帧根据 `ui.text_selection(&resp)` 写入 `state.paint`（输入法 preedit 时置空回退 CPUI 默认绘制），`NativeApp::paint` 按 `SQL_PAINT_TAG`/`EXPR_PAINT_TAG` 分派到对应 overlay。 |
| 清理 | 移除两个编辑器里原有的 `.highlight()` 背景区间与 `sql_highlight_ranges`；说明/图例文案从「语法底色」改为「语法着色」。 |
| 验证 | `cargo test --offline --locked -p easycsv-app`：**57 passed**；`cargo check` 无警告。Windows 实机：添加 DuckDB 节点 → 打开 SQL 编辑器 → 输入 `SELECT * FROM input`，`SELECT`/`FROM` 显示为橙红、`input` 为蓝色、光标与文字对齐正常（截图 `target/m5iter_36_color_overlay.png`）。 |
| 已知取舍 / 遗留 | ① 叠加层未复刻 mysql2csv 的自绘滚动条与行号栏（长 SQL 仍随光标滚动，但无可见滚动条滑块）；② 未做鼠标选择拖拽时实时高亮刷新之外的额外优化，选区按 text_selection 每帧重绘；③ IME preedit 期间回退 CPUI 单色绘制（与参考项目一致）；④ filter 卡片/简易模式单行输入仍保留背景底色方案（未做叠加层，避免画布节点内自绘复杂度）；⑤ 关键字颜色固定按参考项目调色板，不随主题色（accent）变化。 |

---

## 25. M6 实施记录（2026-12-24，第一刀：无边框窗口 + 壳层对齐 React 界面）

**状态：开始 M6，先完成无边框窗口与主壳层（标题栏/菜单栏/标签条/空状态）向 Tauri+React 界面靠拢；托盘/单实例/窗口状态持久化/拖放/打包仍留后续刀。**

| 项 | 实际落地 |
|---|---|
| 无边框窗口 | `main.rs`：`Options::new("Easy Csv")`、`.decorations(false)`、`.centered()`、最小尺寸对齐 640×420；Windows 下由 CPUI 0.4.3 的 sizing frame（`platform/windows/frame.rs`）保留系统投影/圆角与外侧拖边缩放，不额外引入 Win32 crate。 |
| 自绘标题栏 | `app.rs` 顶栏改为 36px chrome 行（`theme::chrome` = background 混 3.5% foreground，`theme::chrome_border` 发丝线），整行 `.drag_window()`：空白处左键拖动、双击最大化/还原、右键系统窗口菜单；左侧品牌 "Easy Csv" + 简易/高级分段开关 + 命令面板入口（`› 搜索命令…`）+ 文件/编辑/查看/工具/帮助/运行菜单；右侧搜索/日志/右侧面板/设置图标、分隔线、最小化/最大化还原/关闭（46×36，最大化按钮调用 `.maximize_button()` 支持 Win11 Snap Layouts，关闭按钮自绘，hover 红底 `#C42B1C` 白图标，调用 `ui.request_close()`）。非激活窗口标题灰化。 |
| 菜单动作 | 文件：打开 CSV(Ctrl O)/新建标签页(Ctrl N)/模板(Ctrl T)；编辑：撤销(Ctrl Z)/重做(Ctrl Y)（`FlowState::can_undo/can_redo/undo/redo` 改为 pub）；查看：四个右侧面板（带 Alt 1-4 快捷键与勾选）、日志面板（Alt R）/结果面板、外观与语言子菜单（沿用原顶栏的选择能力）；工具：对比/编码/分离/清洗/拆行/按组 → 格式转换/转为 Excel/合并工作簿 → 模板/DuckDB 数据表（运行中条目继续显示 ● 计时）；帮助：打开示例/检查更新；运行放在菜单后。 |
| 标签条 | 改为 32px 紧凑行：选中标签为 accent 10% 混 surface 的圆角药丸、未选中为透明；关闭按钮与「+ 新建标签页」ghost；高级模式右侧保留 概/版/缘/量 快捷面板按钮。 |
| 空状态 | 对齐 React `EmptyState`（设计 032）：居中 860px 两栏，左侧格式说明/标题/副标题/打开 CSV + 打开示例按钮 + Ctrl O / Ctrl F 提示，右侧 430×268 示例销售表（8 行真实示例数据，最后一行空金额用 warning 高亮）。 |
| 工作区/状态栏 | 画布从固定 268px 改为 `fill()` 填满剩余高度；移除画布上方的文件路径与行/列/分隔符徽章行（信息仍在标签状态栏与日志）；状态栏右侧由原生壳说明改为 xan 状态（可用/未找到/检查中）。 |
| 验证 | `cargo check` 无警告、`cargo test --offline --locked -p easycsv-app` 通过、`pnpm check:index` 通过。Windows 实机：无边框窗口启动居中；标题栏拖动（(360,116)→(270,161)）、双击最大化（1200×800→1920×1040 客户区）、最大化按钮与还原、关闭按钮 hover 变红并可关闭进程均通过；文件菜单、编辑菜单、空状态示例表、打开示例后的满高画布截图确认（`target/m6_02_empty.png`、`m6_06_maximized.png`、`m6_08_sample.png`、`m6_10_close_hover.png`）。 |
| 已知取舍 / 遗留 | ① 画布内部节点尺寸/浮动输入卡、底部日志抽屉的右下浮层形态仍是 M2/M3 的现有实现，未逐像素复刻 React 画布（节点布局/切刀/抽屉形态留 M7 视觉矩阵统一）；② 窗口位置/大小记忆、最小化到托盘、单实例、文件拖放未做；③ 工具菜单中「合并工作簿」放在第二组而不是第一组，符合 Tauri 的新分组；④ 关闭按钮保留 tooltip（React 版无），不影响布局；⑤ 语言/外观从顶栏移到「查看」子菜单，原生设置面板仍未包含这两项。 |

---

## 26. M6 实施记录（2026-12-24，第二刀：Ctrl+F 命令面板对齐 React）

**状态：Ctrl+F / 顶栏搜索框的命令面板从画布左上角 480px 小卡片改为 React CommandPalette（设计 073/074）布局：标题栏下方居中的 620px 浮层、菜单栏输入框、14 类目录、搜索页、快捷键页脚。**

| 项 | 实际落地 |
|---|---|
| 菜单栏输入框 | 顶栏 › 搜索命令、步骤或文件 改为真实单行 	ext_input（unframed、mono，嵌在 26px 圆角边框容器里，聚焦/打开时边框用 accent 45%）；自动绑定当前标签页 low.palette_query，点击/输入即打开面板并把焦点留在输入框；Ctrl+F 打开/关闭由 FlowState 处理，下一帧自动聚焦输入框；关闭/接受命令时清空 query（与 React isOpen 副作用一致）。 |
| 面板浮层 | 独立到根 ui.stack() 覆盖层（不放进画布，避免被裁剪与左对齐）：全窗口透明点击层（点外部关闭），面板绝对居中、top=42px、宽 620px、圆角 12px、popover 底色 + 边框 + 阴影，与 React 的位置/宽度一致。 |
| 目录与搜索 | 空查询显示 目录 · 按分类 与 14 个分类组（01 探查…14 插件，组头含序号/名称/数量，命令行 34px 高、名称 mono + 描述、当前项 accent 10% 底色与左侧 2px accent 指示条）；输入即切换 搜索 · query 与 命中 / 总数，按「名称精确 > 名称前缀 > 名称包含 > 描述包含 > 分类包含」排序；不可运行命令保留但置灰并标注「原生，暂未接入」/插件标注。 |
| 键盘与页脚 | ↑/↓ 循环选择、Enter 执行当前命令并添加节点/选中、Esc 首次清空查询再次关闭、外部点击关闭；底部 34px 页脚用 18px 键帽显示 ↑ ↓ 移动、↵ 执行、esc 关闭。 |
| 状态拆分 | FlowState：palette_open/palette_query/palette_selected 公开供壳层渲染；移除画布内旧 palette 绘制与 palette_pick/palette_close，新增 pick_palette_command（关闭面板 + 添加节点 + 标记 graph_changed）；command_runnable 公开；打开/关闭/切换均重置选中与查询。 |
| 验证 | cargo check 无警告、cargo test -p easycsv-app（57 passed）、cargo test -p easycsv-core --lib（228 passed）、pnpm check:index 通过。实机：Ctrl+F 打开目录面板（	arget/m6_11_ctrlf.png）、输入 ilter 搜索并按名称排序（m6_12_ctrlf_search.png/m6_13_filter_search.png）、Enter 添加 filter 节点并关闭清空输入框（m6_14_added.png）、Esc 先清空再关闭（m6_15_esc_clear.png）。 |
| 已知取舍 / 遗留 | ① 目录暂时只含 61 条命令分类，未像 React 版在空查询目录末尾追加「当前管道 / 最近文件 / 标签页」分组，也未做匹配字符加粗高亮与鼠标悬停跟随；② 640px 最小宽度下 620px 面板仍居中但边距较紧；③ 命令描述为单行截断（52 字符）。 |

---

## 27. M6 实施记录（2026-12-24，第三刀：标题栏搜索居中 + Easy Csv 文字切换模式）

**状态：去掉标题栏占位的「简易/高级」分段开关（减少标题栏空间），搜索框改为标题栏水平居中；点击 `Easy Csv` 文字切换简易/高级模式，并改文字颜色为品牌 accent 蓝。**

| 项 | 实际落地 |
|---|---|
| 居中搜索框 | 标题栏改为三段等分：左侧 `w_fill` 组（Easy Csv + 文件/编辑/查看/工具/帮助/运行）、中间固定 320px 搜索框、右侧 `w_fill` 组（图标 + 窗口按钮），左右等宽保证搜索框在任意窗口宽度都严格居中（顶部 5px、高 26px，与 React CommandBar 一致）；窗口宽度 < 960px 或简易模式隐藏中间搜索框，窄窗口在右侧显示搜索图标（对齐 React 的 `.command-field-compact` 折叠规则）。 |
| Easy Csv 切换模式 | 删除 24px 分段开关；`Easy Csv` 改为 26px 可点击容器（hover 时 accent 10% 圆角底），点击切换 `simple_mode`（高级↔简易），tooltip 提示「点击切换简易 / 高级模式」；文字改为 `theme.accent`（非激活窗口 72% 透明度），与周围菜单的默认前景色区分开。 |
| 窄窗口命令面板 | 宽度 < 960px 或简易模式时没有标题栏输入框，Ctrl+F/搜索图标打开的面板顶部补 44px 查询行（`›` + 自动聚焦的 text_input + 发丝线），宽屏仍沿用标题栏居中输入框；输入后目录/搜索页正常刷新。 |
| 验证 | `cargo check` 无警告、`cargo test -p easycsv-app`（57 passed）、`cargo test -p easycsv-core --lib`（228 passed）、`pnpm check:index` 通过。实机 1200×800：搜索框居中且面板顶在标题栏下方（`target/m6_17_centered_search.png`）；点击 Easy Csv 切到简易模式（`m6_18_simple_mode.png`）；缩到 784×592 后搜索框折叠为右侧图标、点击 Easy Csv 切回高级、Ctrl+F 面板带内置查询行（`m6_19_narrow_palette.png`）。 |
| 已知取舍 | ① 窄于 960px 时右侧搜索图标与日志/面板/设置并排，图标组比宽屏多一个；② 简易模式下隐藏标题栏搜索框与日志/面板图标（React 同样在简易模式隐藏命令栏）；③ `Easy Csv` 蓝字为统一 accent 色，未按当前模式换色。 |

---

## 28. M6 实施记录（2026-12-25，第四刀：节点卡片 + 参数面板对齐 React Flow / ParamSheet）

**状态：步骤节点从「编号徽章 + 标题 + 参数按钮 + 单行摘要」改为 React `PipelineStepNode` 的 220px 卡片（标题 + 参数胶囊、选中 accent 边框+ring、hover/选中上方图标条）；参数面板从 360px 窄表单改为 React `CommandDialog + ParamSheet` 的 480px 浮层（命令 token 盒、正在编辑单参数盒、还能加列表、必填进度页脚）。**

| 项 | 实际落地 |
|---|---|
| 节点尺寸与卡片 | `model.rs`：`FILTER_NODE_W 304→220`、`FILTER_NODE_H 108→88`（与 React `w-[220px]` / `estimateStepHeight` 对齐）；卡片 padding 12、圆角 10，未选中 border 混 background 的淡边，hover border accent 45%，选中 border accent + 2px accent 22% ring + 轻微阴影；底 surface。 |
| 步骤内容 | 删除 01 编号徽章、`xan` 字标与常显「参数」按钮；标题为 12.5px 中等字重命令名（filter 节点保留表达式输入 + `ƒx`）；命令参数按 React `PipelineStepNode` 顺序生成胶囊：非 flag `key=value`、已启用 flag `--flag`，每行 2 个最多 2 行（>4 个折叠为 `+N`），10.5px 文字 + muted 70% 底 + 细边；必填缺失仍显示红色「必填参数: …」。 |
| 节点动作条 | 选中或 hover 的步骤卡顶部右侧出现 26px 高参数图标条（Settings 图标，surface 底 + 细边 + hover accent 10%），点击打开该节点参数面板；输入节点简化为文件名 + CSV 徽章 + 行列/分隔符副行。切刀离屏快照 `snapshot.rs` 同步改为新卡片（标题 + 胶囊），保持掉落分片与现卡一致。 |
| 参数浮层外壳 | 宽度 480（窄画布自适应）、高度 `clamp(canvas-16, 260..560)`、圆角 10、popover surface + 细边 + shadow(28,12)；默认在节点右侧 12px，放不下时翻到左侧并夹在画布内；40px 标题栏（命令名 + 不同时显示 id + ghost 关闭图标），1px 发丝线，52px 页脚（无必填项 / 必填 x / y + 还差 names）。 |
| ParamSheet 结构 | 顶部命令 token 盒（`xan view` 或原生命令名 + 可点击 token 药丸：当前编辑项 accent 边/底/字，末位 `+ 参数` 跳到首个未激活项）；「正在编辑」分隔线 + 单个参数盒（mono flag 名 / 描述 / 必填徽章 + 对应控件：select、文本、duckdb SQL 编辑器、flag 复选框）；「还能加」分隔线（右侧显示缺失项）+ 38px 参数行（`+`、名称 104px 列、描述、必填徽章、默认值），点击行或 token 切换正在编辑的参数；`panel_editing` 随 `open_panel` 初始化为首个非 flag 参数并在关闭时清空。 |
| 验证 | `cargo check` 无警告；`cargo test -p easycsv-app`（57 passed）、`cargo test -p easycsv-core --lib`（228 passed）、`pnpm check:index` 通过；Windows 实机打开示例 → Ctrl+F 添加 `view`：节点宽 220、4 个参数胶囊分两行、选中 accent 边框/ring、上方参数图标条可见；参数浮层 480px，token 盒 / 正在编辑 --select / 还能加 all 行 / 无必填项页脚布局确认（`target/m7_01_param_sheet.png`）。 |
| 已知取舍 / 遗留 | ① 节点动作条暂只做「参数」一个图标（React 版还有重命名、更多两个图标；原生节点尚无 alias 字段）；② 参数胶囊为单色文字（React 版 key 与 value 字重不同）、过长的值按 17 字符截断；③ 非编辑参数只列在「还能加」中不直接展开控件（点击后才进入正在编辑），与 React ParamSheet 一致；④ 输入节点仍是原生小卡片，未复刻 React 500px 表格节点；⑤ 浮层未实现拖拽标题栏移动和帮助按钮。 |
