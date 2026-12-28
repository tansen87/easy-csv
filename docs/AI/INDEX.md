# Easy CSV - 项目模块索引

> 本文档为 AI 辅助开发提供代码结构速查,方便快速定位修改目标。

---

## 项目概述

Easy CSV 是一个基于 **Tauri v2** 的桌面应用,提供可视化界面来构建 [xan](https://github.com/medialab/xan) CSV 命令行工具的处理管道。用户通过拖拽方式将多个 CSV 操作(筛选、排序、去重、连接等)串联成管道,一键执行。

- **技术栈: ** Rust (后端) + React/TypeScript (前端) + xan.exe (内嵌 CLI)

---

## 架构总览

```
┌─────────────────────────────────────────────────────┐
│              Frontend (React + TypeScript)          │
│  src/app/App.tsx · components/ · hooks/ · services/│
│  可视化管道编辑器 (ReactFlow) · CSV 预览表              │
│  命令配置 UI (shadcn) · i18n (中/英)                  │
│  表达式编辑器 (语法高亮 + 自动补全)                     │
│  AI 助手 (自然语言 → xan 命令, RAG 检索)              │
│  图表可视化 (recharts: 折线/散点/柱状/直方图等)         │
│  管道版本控制 · 数据血缘追踪 · 全局命令面板 (Ctrl F)     │
│  CSV 对比 (Ctrl+D) · 编码转换 · 会话自动保存/恢复       │
│  系统托盘 · 拖拽打开 · 数据概况 · 管道步骤复制粘贴       │
│  通过 @tauri-apps/api invoke() 与后端通信             │
└────────────────────┬───────────────────────────────┘
                     │  IPC (Tauri v2 commands)
┌────────────────────▼────────────────────────────────┐
│               Backend (Rust / Tauri)                │
│  src-tauri/src/                                     │
│  main.rs (入口) · lib.rs (模块声明)                   │
│  config.rs · xan.rs · pipeline.rs · csv.rs          │
│  storage.rs · ai.rs · ai_memory.rs · session.rs     │
│  AI 对话持久化 (ai_memory.db) · AI 配置 (config.db)     │
│  会话快照持久化 (session.db) · API Key 加密存储          │
│  (AES-256-GCM) · 63 个 Tauri 命令                    │
│  CSV 读取 (csv crate) · CSV 对比 · 编码转换            │
│  管道执行 (进程管理 + 取消) · AI 代理 (DeepSeek/       │
│  Qwen/GLM) · AI 记忆持久化 · 数据概况缓存              │
│  版本/血缘存储 · 系统托盘                              │
└────────────────────┬────────────────────────────────┘
                     │  子进程 (stdin/stdout 管道)
┌────────────────────▼────────────────────────────────┐
│              xan.exe (内嵌 CLI 二进制)                │
│  59 CSV 操作命令 (filter, sort, join, output, ...)   │
└─────────────────────────────────────────────────────┘
```

### 原生 CPUI 壳（M0 已落地，设计 096）

> 双轨期：旧版仍是 `src-tauri/` + `src/`；原生版是根 Cargo workspace 的 `crates/core` + `crates/app`。旧版 Tauri 命令已改为 `src-tauri/src/commands/` 薄 wrapper，业务实现统一在 `crates/core`。

| 路径 | 职责 |
|------|------|
| `Cargo.toml` / `Cargo.lock` / `rustfmt.toml` | 根 workspace（members: `crates/core`, `crates/app`；`src-tauri` 保持独立）与 2 空格格式化配置 |
| `crates/core/src/lib.rs` | `easycsv-core`：无 Tauri/CPUI 的业务核心（commands/config/csv/pipeline/convert/excel_merge/storage/logs/plugins 等模块 + `events.rs` 的 `CoreEvent`/`EventSink`） |
| `crates/core/src/commands.rs` | 内嵌 61 命令 / 446 参数目录（`CommandSpec`/`ParamSpec`）：分类、默认参数、必填校验、native/plugin 标记、`runnable_via_xan`（含单测） |
| `crates/core/assets/commands.json` | 从旧版 `src/data/commands` 导出的命令元数据资产，经 `include_str!` 嵌入 core |
| `crates/core/src/convert.rs` / `crates/core/src/config.rs` | core 统一格式转换（`scan_convert_sources`/`convert_files`/`cancel_convert`/`.part` 原子落盘/`ConvertProgressEvent` 可反序列化）与 `get/set/clear_convert_last_record`（config.db 存上次转换记录，替代旧 localStorage）；M5 新增 `auto_update_last_check_date` 读写 |
| `crates/core/src/update.rs` | M5 更新检查：GitHub/Gitee releases 拉取、最高 semver 选择、平台安装包资产挑选与主机白名单、`UpdateInfo`、`local_today`/`should_auto_check` 每日一次判定、`open_release_url`（只允许 GitHub/Gitee https 链接）；6 个单测 |
| `crates/core/src/events.rs` | 业务事件 sink：Tauri wrapper 转原事件名 emit；原生壳转 mpsc 事件通道 |
| `crates/app/src/main.rs` | `EasyCsvNative` 入口（CPUI 0.4.3 窗口/主题/最小尺寸） |
| `crates/app/src/app.rs` | 原生壳主 UI（M3/M4/M5）：顶栏/工具下拉菜单（格式转换、转为 Excel、合并工作簿、分离好/坏行、按行拆分、编码转换、CSV 对比、清洗特殊字符、按组枚举、模板、DuckDB 表，运行中显示计时）/「设置」按钮与右侧设置 Sheet 路由/快捷键全局分发（打开文件、新建标签页、执行、模板、日志/结果面板）/表达式编辑器与 DuckDB SQL 编辑器 Sheet 路由/更新 Toast/多标签 strip、活动 tab 渲染（高级画布或简易模式）、右侧 ViewDock 布局与快捷按钮/Alt 1–4、底部 dock 编排、文件/导出/转换/简单工具/模板/DuckDB 对话框路由、自动导出与状态栏 |
| `crates/app/src/workbench/mod.rs` | M3 Workbench 状态：TabState 多标签（含 profile/versions/variables 视图状态）、并发运行调度（上限读取 config、FIFO 队列、按 run_id 路由、取消/补位）、ViewPanel 单槽切换、版本 JSON 读写与 FNV 文件路径 pipeline id、日志/执行历史/底部 dock 状态与单测 |
| `crates/app/src/workbench/render.rs` | M3 主工作台渲染：底部单槽 dock（日志过滤/搜索/全部标签、结果表/错误、运行历史/清空）、简易模式（账本式预览表、`#` gutter、数值右对齐/空值短横线、列头右键 208px 快捷菜单生成 search/blank/dedup/drop/select 命令步骤、线性步骤卡、运行并导出、`SimpleExportDialog` 导出确认与路径构建） |
| `crates/app/src/workbench/viewdock.rs` | M3 右侧单槽 ViewDock（设计 076 方案 A）：版本控制（保存/恢复/删除并持久化到 versions/，维护当前版本 id）/概览（xan stats 列统计）/管道变量（`{{name}}` 引用与取值）/数据血缘（select/drop 列追踪）/AI 对话面板（v0.8.10 完整迁移：头部 token/会话列表/清空/关闭、欢迎态、消息气泡与时间线、复制/赞/踩/负反馈纠正模态、澄清选项、无 Key 提示+打开设置、72px textarea+Send、160px 会话覆盖层按今天/昨天/更早分组、新建/重命名/删除确认、命令写画布），贴右无卡片 + 1px 柔边 + 40px 图标栏 + 单测 |
| `crates/app/src/ai_parse.rs` | AI 响应解析（v0.8.10）：解析 ```json fenced 对象/数组、`suggestion`+`commands`、`clarification`、编号多对象及尾随说明文本，输出 `ParsedAiResponse` 与 `AiCommandCall`；5 个单测 |
| `crates/app/src/history_dialog.rs` | 独立执行历史对话框（v0.8.10）：可拖拽头部（避开搜索框与右侧按钮，至少保留 80px 可见）、672×80vh 面板、搜索过滤、56px 行、展开五列（耗时/版本/列数/行数/大小）+ 输出预览（旧纯文本记录回退预览）、空/加载/无匹配态；格式化工具含单测 |
| `crates/app/src/tools/mod.rs` | M4 工具集状态容器（`ToolsState`：格式转换 + 简单工具 + 模板 + DuckDB 表；启动时从 config.db 读取上次转换记录）；`modal` 为宽工具对话框共享外壳，`simple_ui` 为文件工具宽表单与结构化结果页 |
| `crates/app/src/tools/modal.rs` | 共享宽工具模态：`tool_modal`（绝对 overlay、20% 遮罩、圆角 8 面板、46px muted 头部 + 关闭 X tooltip、滚动 body、footer、每帧 `open_dialog` 保活、Esc/遮罩/关闭）、`tool_section`（圆角 8 `border/50` + 编号圆标）、`stat_cells`（四列统计格）与数量/字节/耗时格式化 |
| `crates/app/src/tools/convert.rs` | M4 格式转换工具（设计 093 原生版）：源文件/文件夹扫描（递归、排除、不支持标记）、9 项目标格式 5 列 radio 卡片（含 LaTeX/NumPy/纯文本）、三编号分区卡片、进度/取消/逐文件状态、汇总与打开输出目录、上次记录回放与持久化、3 个纯逻辑单测 |
| `crates/app/src/tools/simple.rs` | M4 其余文件工具状态与请求构造：`SimpleToolOutcome` 结构化结果（Merge/Separate/SplitLines/Encoding/CsvDiff/Clean/GroupEnum/Text）、`open_request`、旧 480px renderer 委托 `simple_ui`；共享文件/目录选择、运行态与 2 个表单校验单测 |
| `crates/app/src/tools/simple_ui.rs` | 文件工具宽表单与结果页：MergeExcel/Separate/SplitLines/Encoding/CsvDiff/Clean/GroupEnum/BatchSearch/CatCsv 编号分区卡片；各工具表格化结果卡（统计格/路径/列表/警告）与 CSV 对比整页 A↔B 徽章、图例、等宽 diff 表（equal 折叠/added/removed/modified/changed 列高亮/编辑对比设置）、打开位置与清除结果 |
| `crates/app/src/tools/templates.rs` | M4 模板对话框：`TemplateEntry`（graph 字段）解析/序列化、`TemplatesState`、保存当前画布/列表/应用/删除，1 个解析单测 |
| `crates/app/src/tools/duckdb.rs` | M4 DuckDB 表浏览对话框：选 `.duckdb` 文件、列出表/视图、预览前 50 行前 8 列、加载/错误态 |
| `crates/app/src/settings.rs` | M5 设置 Sheet（设计 091/092 原生版）：**常规（语言/外观/8 套主题色色块，直接编辑持久化值）**/数据与画布/并发与日志/快捷键/插件（v0.8.10 清单列表、下载/取消/更新/打开主页/打开目录/卸载确认模态、下载加速前缀）/AI（服务商/模型 select、自定义提供商折叠面板、API Key 显隐/保存/清除/状态、令牌与余额外链）/运行/更新/维护与数据分组、中英文关键词搜索、300ms 按字段防抖自动保存（`DebounceQueue`）、关闭 flush、重试/恢复默认、运行态配置应用提示、更新源与手动检查/结果展示、快捷键键帽录制/校验/冲突/Esc 取消/恢复默认，单测；绝对模态每帧刷新 dialog key 防清理 |
| `crates/app/src/workflow.rs` | 文件菜单工作流（设计 097 P1）：`export_workflow_json`（`.easycsv-flow.json`，含原生 `nativeGraph` + React 兼容 `pipeline`）、`import_workflow_json`（兼容原生/React 两种格式并转原生图）、`build_script`（`.ps1/.sh` 可执行管道脚本与 `{{var}}` 替换），4 个单测 |
| `crates/app/src/tools/batch_cat.rs` | 批量筛选（按值逐个 `xan search`/`filter` 输出 CSV、`xan frequency` 提取列唯一值）与合并 CSV（`xan cat rows --paths` + `map basename(easycsv_source)`；并集模式先逐文件 map 来源列再 union），含真实 xan 烟雾测试 |
| `crates/app/src/recent.rs` | 原生空状态最近文件：读写 `data/recent-files.json`（与 Tauri 同格式 `{path,name,openedAt}`、上限 10 条）、置顶刷新/移除/时间短格式，2 个单测 |
| `crates/app/src/panel_state.rs` | 面板停靠状态持久化：读写 `data/panel-state.json`（底部停靠栏开关/高度/最大化 + 右侧 ViewDock 面板/宽度），启动恢复与界面变化自动保存，2 个单测 |
| `crates/app/src/shortcuts.rs` | M5 可自定义快捷键注册表（设计 083 原生版）：13 个 `ShortcutAction` 与默认组合、`ShortcutMap` JSON 合并/序列化/冲突/差异判定、combo ↔ CPUI `Shortcut` 互转、可用性校验与键帽标签，5 个单测 |
| `crates/app/src/expression/mod.rs` | M5 表达式编辑器共享逻辑：xan 表达式 tokenizer、字节区间语法高亮、前缀补全 `completion`（函数/关键字/列/操作符）、插入与函数上下文/参数序号探测、6 个单测 |
| `crates/app/src/expression/functions.rs` | 从旧版 `src/data/functions.ts` 生成的 214 项 `FunctionSpec` 目录与 `XAN_KEYWORDS` |
| `crates/app/src/expression/chrome.rs` | 表达式/SQL 共用编辑器 chrome：补全浮层尺寸常量（420/28/3–6 行/40 chrome）、`estimate_text_width`/`estimate_editor_height`/`measure_popover` 锚定 caret 行定位、`PopupRow`/`PopupFooter`/`render_popup`（code/前缀 accent/签名/footer 键帽/active 2px 指示条） |
| `crates/app/src/expression/editor.rs` | M5 表达式编辑器右侧 Sheet：圆角 6 + focus accent/ring 外壳、p12 mono13 行高 22 自动高 210–330 代码区、28px 签名条（当前函数参数 accent 下划线 + `1/N`；未在函数内显示「输入列名、函数或运算符」）、锚定 caret 的补全浮层（Tab/↑↓/Esc/Enter/点击）、应用回填与 Tab 缩进 |
| `crates/app/src/expression/duckdb.rs` | M5 DuckDB SQL 专用编辑器：SQL tokenizer/语法前景色（keyword/function/string/number/operator/column/comment）、列（含 `input`）/函数/关键字/表函数补全、8 个快捷模板 chip 流式工具条（追加末尾并替换 `table_name`）、p8 mono14 自动高 240–400 编辑区与共享补全浮层、`DuckdbSqlEditorState` 与右侧 Sheet、6 个单测 |
| `crates/app/src/expression/overlay.rs` | M5 语法前景着色叠加层（参照 mysql2csv）：`SyntaxPaint`/`SyntaxColors`（v0.8.10 `--syntax-*` 色值 + operator）、`paint_sql_overlay`/`paint_expression_overlay`、`build_paint`；通过 `App::paint` + passive `custom_area` 覆绘彩色 token、选区与光标 |
| `crates/app/src/expression/duckdb_data.rs` | 从旧版 `src/data/duckdb.ts` 生成的 DuckDB SQL 词表：101 关键字、54 函数、5 表函数、8 模板 |
| `crates/app/src/flow/model.rs` | M2 画布数据模型：FlowNode（Input/Filter/Command + command_id/params）/FlowEdge/GraphSnapshot/StepCommand/Gesture/CutAnim/FallingHalf 与节点尺寸、动画时序常量；`extract_placeholders`/`resolve_placeholders` 变量占位符工具（含单测） |
| `crates/app/src/flow/geometry.rs` | M2 纯几何：四方向锚点与 handle 解析、贝塞尔控制点、线段/矩形/多边形命中、BFS 环检测（含单测） |
| `crates/app/src/flow/cut.rs` | M2 切刀几何：线段-矩形交点、中心角排序切割多边形、掉落向量与 cubic-bezier、直刀身绘制（含单测） |
| `crates/app/src/flow/snapshot.rs` | M2 卡片离屏快照：Offscreen 2× 渲染步骤卡片（filter/command 通用 title+body）、预乘 alpha 双线性采样 + 逆变换/多边形裁剪成 Bitmap |
| `crates/app/src/flow/canvas.rs` | M2 FlowState：真实 CPUI 节点控件（filter + 通用命令）、四方向连线/环检测、拖动/框选/多选/剪贴板/撤销重做、平移/缩放/双击 fit、切刀动画、61 命令搜索面板、命令参数面板（flag/select/文本）、通用 `step_commands_with_vars()` 拓扑排序与变量替换、`variable_refs()`、`graph_json()`/`load_graph_json()`（版本快照）、外部文本框聚焦时让出快捷键；filter 卡片带语法底色与 `ƒx` 表达式编辑器入口；`duckdb` 节点参数面板「SQL 编辑器」入口；`duckdb` 命令在调色板放开添加；输入节点列头双击内联改名（Enter/失焦提交、Esc 取消、待保存页脚「保存为 rename 步骤」、重复列名警告条），表头/数据格右键 208px 列快捷菜单（筛选…/重命名列/空值/去重/复制/删除/仅保留，避让底部停靠栏），`add_quick_command` 生成不改写高级边的预填命令节点，`copy_column_request` 交 app 复制完整列 |
| `crates/app/src/flow/mod.rs` | flow 子模块导出（FlowState/FlowFileInfo/Tool/StepCommand） |
| `crates/app/src/task.rs` | tokio runtime + mpsc 后台任务通道（`AppEvent`）、通用 `run_commands` 管道执行与导出、`load_profile`（xan stats 解析）/`load_versions`/`save_versions`、`scan_convert_sources`/`convert_files`（`ConvertSink` 转发 convert-progress）/`cancel_convert`/`reveal_paths`/转换上次记录持久化、`run_simple_tool`（`SimpleToolJob` 7 类文件工具返回 `SimpleToolOutcome` 结构化结果）、`export_simple_result`（CSV 经 `reserialize_csv_delimiter` 重写分隔符，XLSX 经 `csv_to_xlsx` 转临时 CSV 再落盘，发送 `SimpleExportFinished`）、`load_templates`/`save_template`/`delete_template`、`list_duckdb_tables`/`read_duckdb_preview`、`load_settings`/`save_settings`（`spawn_blocking`）/`schedule_daily_update_check`/`check_update_now`、示例数据/执行历史/日志异步桥接 |
| `crates/app/src/theme.rs` / `i18n.rs` | 按 Tauri v0.8.10 `src/index.css` 对齐的亮暗主题 token（中性页面 + 暖纸 canvas/paper/popover/flow-line/chrome，oklch→hex；8 套 accent 预设 `ACCENTS`/`themes_for`/`accent_swatch`；设计 097）/ 原生壳中英文表（含 M1/M2 画布与 M3 工作台/ViewDock/设置主题色/工作流/帮助文案） |
| `src-tauri/src/lib.rs` | 旧版 Tauri 壳：Batch B（ai/ai_memory/plugin_install/update）仍在 `src-tauri/src/`；其余模块 `pub use easycsv_core::*` |
| `src-tauri/src/commands/sink.rs` | `TauriSink`：把 `CoreEvent` 按原事件名与 JSON payload 发给旧版前端 |
| `.github/workflows/native.yml` | Native CI (仅推送 tag 或手动触发, 普通提交不编译): core 单测 + 原生 app check（三平台）+ 旧 Tauri 壳测试/check |

### CLI 插件 (`plugins/`)

| 目录 | 职责 |
|------|------|
| `pinyin-cli/` | 独立 Rust CLI(二进制名 `pinyin`):中文转拼音,支持 stdin/stdout,可与 xan 命令组合成管道。参考 `crates/core/src/plugins.rs`。已接入前端命令面板/命令列表 + 设置中的插件管理页签。实现见 `plugins/pinyin-cli/`(crate 源码) |

前端插件命令定义位于 `src/data/commands/index.ts`(`pinyin`,`plugin: true`,category `Plugins`),表单位于 `src/modules/dialogs/command/forms/pinyin.tsx`。

### 设计文档 (`docs/design/`)

| 文件 | 内容 |
|------|------|
| `docs/design/001_flow-top-bottom-connect.md` | 节点连接点支持上下方向(已实现): `resolveHandles` 四方向选择算法、Handle 命名扩展(`top-*`/`bottom-*`/`table-top-*`)、切割碰撞检测同步更新 |
| `docs/design/002_right-click-connect-bezier.md` | 右键连线改为贝塞尔实时预览(方案 A 已实现): 复用 `getBezierPath` 使预览=最终边、`pickStartHandle`/`buildConnectPreviewPath`、坐标换算与迟滞防抖 |
| `docs/design/015_follow-system-language.md` | 语言设置新增「跟随系统」选项(方案设计): `LanguagePreference` 偏好/生效语言分离、`resolveSystemLanguage()` 基于 `navigator.language`、设置页两段改三段、新用户默认跟随系统 |
| `docs/design/016_separate-good-bad-rows.md` | 拆分好/坏行(已实现): 共享 `flexible(true)` reader/writer 重序列化、坏行向前归并、streaming 常量内存大文件方案 |
| `docs/design/017_separate-dialog-ux.md` | 拆分对话框体验优化(已实现): `probe_csv_file` 首次行列数/表头预览、分隔符检测算法(表头权重 60 > 正文 30)、上次结果 localStorage、`reveal_paths` |
| `docs/design/018_open-file-delimiter-detection.md` | 打开文件的分隔符自动检测 + 自动检测总开关(已实现): `read_csv_file` 支持自动检测并回传 `delimiter_source`、标签页记录解析值、输入节点分隔符徽标、执行侧改用标签页解析值("所见即所跑");设置页与输入节点徽标**共用同一个 `DelimiterModeSelect`**(自动检测 / 5 个分隔符),双向同步 + 即时落库(`auto_detect_delimiter` 配置项) |
| `docs/design/019_frontend-structure-refactor.md` | 前端目录结构与巨型文件重构方案(**阶段 0/1 已实施 + 2.1–2.4/2.7 与 3.1–3.4/3.8 已实施;2.2/2.3 为部分实施,2.5/2.6 与 3.5–3.7 未实施**): 已完成——类型下沉到 `types/dialog.ts` 解除循环依赖、`VariableHint` 移入 `ui/`、11 个旧浮动对话框收敛为 `openCommandFromContext()` → `buildCommandInitialParams()`(纯函数,配单测) → `CommandDialog` 并删除(**该右键浮窗已由设计 031 于 2026-10-21 恢复为引导式浮窗;统一层保留为「高级参数」入口**)、`components/dialog/**` 四分为 `modules/dialogs/{command,file,app,common}`、命令表单一命令一文件(`forms/<命令id>.tsx`)、`data/commands.ts` 拆为 `data/commands/` 目录、`i18n/translations.ts` 拆为 `{en,zh}/<domain>.ts`、`components/panel/**` 迁往 `modules/{pipeline,data-preview,ai,variables,logs}`、`ui/` 统一 PascalCase、`hooks/` 统一 `useXxx`、ESLint 安全网(`import/no-cycle` + `import/parsers`)。未完成——`FlowPanel` JSX 再拆(≤600 目标未达)、`AppLayout`/`useDialogStack` 全量接入(`App.tsx` 已迁 `src/app/`)、`ChartPanel` 拆分、HomeView Props 收敛、`SettingsTabContent`/`ai/context.ts` 等中型拆分、`setting/` 三个文件迁往 `app/providers` 与 `ui/`、`max-lines`/CI 门禁、`scripts/check-index.ts` |

| `docs/design/020_encoding-conversion-history.md` | CSV 编码转换保留上次记录(已实现): 复用 017 的「上次结果」模式——`easy-csv-encoding-last` 持久化(输出路径/字节数/完成时间/耗时)、打开时回填输入输出路径与源/目标编码、「打开路径」(`reveal_paths`)与「清除记录」、输出文件被删则置灰提示;后端 `CsvEncodingResult` 增加 `elapsed_ms`;`formatElapsed` 由 `utils/separateHistory.ts` 上提到 `utils/format.ts` |
| `docs/design/021_split-lines-by-line-count.md` | 按行拆分(已实现): 移植上游 `split_lines`(来源文件已删除,节选见该设计文档 §2)—— 不解析 CSV 的**原始行**切分(`read_until(b'\n')` 字节保真、常量内存、可处理超大文件),`no_headers` 选项(首行按数据行),输出 `{stem}_part{N}{ext}`(N 从 1、保留扩展名);File 菜单「拆分好/坏行」下方新入口 + `easy-csv-split-lines-last` 上次记录(存输出目录而非全部分片路径) |
| `docs/design/022_github-auto-update-and-admin-free-install.md` | GitHub 自动更新 + **免管理员权限安装**(**P0+P1 已实现**;端到端更新链路待真实发布验证): ①免提权——Windows 收敛为只出 NSIS + `installMode: "currentUser"`(去掉默认要 UAC 的 MSI)、Windows/Linux 数据目录**于 2026-09-27 修订为「安装目录即数据目录」**(安装器强制装进 `<用户选择路径>\EasyCsv`,见该文档文首「修订」)、macOS 需装 `~/Applications`、Linux 限 AppImage;②自动更新——单渠道固定 GitHub Releases,`plugins.updater.endpoints` **配置驱动**(无需后端胶水,前端 `fetch` GitHub API 改为官方 `check()` / `downloadAndInstall()`),仅新增一个 `get_install_form` 命令用于按运行形态禁用一键更新;③签名私钥为单点(丢失不可逆)。**关键结论**:`endpoints` 数组只在非 2XX 时回退,大陆访问 GitHub 的失败是超时,**不要**加 Gitee 地址做兜底;单渠道的代价是国内自动更新成功率不可保证。**2026-09-27 修订**:①安装器强制把程序装进 `<用户选择路径>\EasyCsv`(`NSIS_HOOK_PREINSTALL`,幂等),数据目录即该目录 —— 卸载只会删应用自己的文件夹;②新增 `src-tauri/nsis/hooks.nsh`,修好卸载器里那个一直形同虚设的「删除应用数据」勾选框(模板原本删的是 BUNDLEID 路径 `%LOCALAPPDATA%\com.administrator.easycsv`,对真实数据目录是空操作) |
| `docs/design/023_plugin-repository-and-in-app-install.md` | 插件仓库与应用内下载安装(**设计稿,未实现**): 建独立仓库 `easy-csv-plugins` + **minisign 签名的 `catalog.json`**(钉住各平台资产的 `size`/`sha256`);应用内「取清单 → 下载 → 校验 → 原子替换落盘到 `<数据目录>/plugins/<平台>/`」,新增 `get_plugin_catalog` / `install_plugin` / `uninstall_plugin` 三个命令与 `plugin_catalog.rs` / `plugin_install.rs` 两个模块;设置页插件页签从只读改为可下载/更新/卸载,**并修掉「缺 xan 无任何提示」**(`App.tsx` 里 `check_xan_installed` 的结果原本被丢弃)。**关键事实**:插件二进制目前**一个都没有分发渠道**(`src-tauri/.gitignore` 的 `*.exe` 排除了它们,仓库里只有 `readme.md`);**关键结论**:与 022 的 `endpoints` 不同,本设计的下载循环自己实现,可按超时多源回退;且因哈希来自签名清单,**走镜像/代理不影响完整性** |

| `docs/design/024_parquet-duckdb-file-reading.md` | Parquet / DuckDB 文件读取(**已实现,2026-09-28**): 输入侧从「只能是 CSV」扩展到 `.parquet` 与 `.duckdb`(数据库文件需选表)。**决策: 不引入 arrow/parquet/duckdb crate**(`.duckdb` 存储格式无纯 Rust 读取器,与 011「不打包 DuckDB」冲突),统一用已有的 DuckDB CLI 插件做格式适配;采用**按需物化**——管道首步是 duckdb 步骤则**原生直读**(`read_parquet` / `ATTACH ... (READ_ONLY)` 暴露成虚拟关系 `input`,零转换、类型保真),否则先用 duckdb 把输入导出成临时 CSV 再走今天的两条路径(xan 只吃 CSV)。**多步 duckdb SQL 串联**:**全链都是 duckdb 步骤时单进程执行**(`CREATE TEMP TABLE _step_N AS (sql)` + 重定义 `input` 视图 + `DROP` 旧表,避免视图自引用歧义;错误按脚本行号映射回步骤,零交接文件、1 次进程启动);只有混合链跨进程才用 `COPY (sql) TO tmp.parquet (FORMAT PARQUET)` 交接(不落 CSV、类型不退化),由邻接关系驱动、无需模式开关;链中非最后 duckdb 步必须是单条查询语句,xan 步骤仍可随时插入(边界落一次 CSV)。新增模块 `crates/core/src/tabular.rs`(`InputFormat`/`SourceRef`/`detect_input_format`/`quote_literal`/`quote_ident`/`source_view_sql`/`materialize_input_to_csv`)与两个命令 `list_duckdb_tables`、`read_tabular_file`(`TabularData` = `CsvData` 超集 + `format`/`source_table`);`execute_xan_pipeline` 增 `input_table` 参数,`pipeline_seq` 的 `current_input` 由 `PathBuf` 改 `SourceRef`。临时文件用 RAII 守卫清理(覆盖取消/报错提前返回),物化的 `-separator` 必须等于 `default_delimiter`(与下游 `-d` 注入对齐)。前端:`src/utils/fileFormat.ts`(新,`isCsvFile` 唯一真相)、`DuckdbTableDialog`(新)、`useTabs.loadCsvData` 单入口 + 分隔符重读 effect 限定 CSV、`TableNode` 非 CSV 隐藏分隔符徽标。**CSV 路径零变化**是回归红线 |

| `docs/design/025_excel-multi-file-merge.md` | Excel 多文件合并(**已实现,2026-09-29**;上游能力/内存/并行度实测与决策依据见文内): 补上「N 个工作簿 → 1 张表」这一空缺 —— 现有对 xlsx 的能力只有「单输入单输出」(管道 `from`/`to` 节点、Batch Convert 的 N→N),而管道 `cat` 节点**只吃 CSV**(实测:`xan cat rows a.xlsx b.xlsx` 会把 zip 字节当 CSV,报 `CSV error: record 4 ... found record with 2 fields`),所以「按 sheet 名/全部 sheet 合并多个 Excel」今天无法表达。实测确认 `xan 0.60.0` 的 `from --list-sheets` / `--sheet-name` / `--sheet-index`(默认 0)与 `cat rows -U/-I`(按列名对齐)可用,但有三个陷阱:①严格 `cat` 表头不一致时**先吐数据再报错**(直接 `-o` 会留半截文件)→ 改为**写前预检 + 临时输出 rename 原子落盘**;②`-U`/`-I` 会让 `--source-column` **静默消失** → 来源列改为**我们自己前置首列**,已验证在 `-U` 下可保留;③`--paths` 清单必须写**绝对路径**(按子进程 cwd 解析);④`to xlsx` 恒为**单 sheet 且名固定 `Sheet1`**,多 sheet 输出列为非目标。**已实现**:后端 `crates/core/src/excel_merge.rs`(纯函数 `collect_workbooks`/`resolve_parts`/`plan_alignment`/`union_summary`/`is_near_duplicate_column`/`source_label`/`common_ancestor`/`write_paths_list`/`resolve_output_path` + xan 薄壳)与命令 `scan_excel_sources`/`merge_excel_sources`/`read_excel_header`;前端 `src/modules/dialogs/file/MergeExcelDialog.tsx` + `src/utils/excelMergeHistory.ts`;File 菜单「按行拆分」下方入口 + 命令面板 `merge-excel`。**已定策略**:①**列对齐默认 `--union`**(配套 `union_summary` 让「加宽」可见);②**合并全程单线程**(实测 cpu/wall 0.95~0.98×;明确不做并发——峰值内存可预测优先);③取 sheet **三选一下拉**(第 1 个/所有/指定名称,无「按序号」;指定名称必须选、留空报错);④**不引入流式读取库**(`xl` 已实测否决:会把格式码含 `m`/`d` 的数值静默改成日期、值为 60 时 panic、缺 `<dimension>` 时变长行)。**内存实测**:合并阶段 `cat rows` 131 MB 输入峰值仅 **8.5 MB**(流式),读取阶段一张 80 万行 sheet(解压 179 MB)峰值 **308 MB** 但**按 sheet 计费**(峰值 = max(单个 sheet) 而非总和)。⚠️ **CI 关键约束**:`xan` 不随包分发(`.gitignore` 排除 `*.exe`,`resources/plugins/` 只有 `readme.md`),故 `cargo test` 里凡 shell out 到 xan 的用例**必须能优雅跳过**(测试把 xan 复制进测试资源插件目录,走生产解析器同一条路)。 |

| `docs/design/026_excel-merge-output-shapes.md` | Excel 合并输出形态扩展(**已实现 2026-09-29**,文首「实施记录」): 把输出形态从「N→1 单 sheet」扩成三种界面选项 —— A 合并为一表(025 现状)/ **B 按 sheet 名分文件**(`by_sheet`:用户显式勾选 sheet 名,勾几个出几个文件,各簿同名 sheet 合并,如 t1{s1,s2,s3}+t2{s1,s2,s3} → s1/s2/s3.xlsx)/ **C 每簿一 sheet 合成一簿**(`multi_sheet`:输出 sheet 名=来源簿 stem,锁定 xlsx);`split`(单簿拆分)是 B 的别名,共用管道。核心机制:`plan_outputs` 归一输出计划;C 的多 sheet 写出用 **`rust_xlsxwriter`**(开放问题①已定案);`sanitize_filename`(Windows 保留名/末尾点空格)与 `sanitize_sheet_name`(31 字符/非法字符/History)+ `dedup_names` 大小写折叠去重(改名映射进结果区琥珀提示);多输出失败 = 逐输出原子 + fail-fast 不回滚。回归红线:025 既有测试断言零变化(后端 169/前端 464 全绿) |

| `docs/design/027_first-run-onboarding.md` | 首次使用引导(**§4.1/§4.2/§4.3 已实现**;§4.5「常用」分组待定): 诊断「打开文件后画布无任何提示、命令面板/日志/AI/数据概况默认全关、前进路径全是纯图标+Tooltip、置灰的『执行』无解释」等断点;方案分层 —— P0 示例数据+示例管道(`ensure_sample_data` + 内置模板;示例管道**不含导出步骤**且自动执行一次,避免往磁盘写文件的副作用;引导语并进完成 Toast 而不是弹两条)、P0 画布内「第一个步骤」引导(**收敛到命令面板这唯一入口**: 画布空态引导卡(纯文字卡片、非节点样式) + 命令面板内提示条 + 首次高亮工具栏入口图标;已实测添加入口只有命令面板 `Alt+C`/全局 `Ctrl F`,画布右键菜单无「在此添加操作」`FlowPanel.tsx:744-762`,故不做假节点、不加右键菜单项)、P1 执行完成的**顶部 Toast**(给 `Toast.tsx` 的 `ToastProps` 加可选 `action`,带「查看结果」;不带「打开数据概况」;**日志面板自动打开是现状** `runPipeline.ts:102`,不重复做;**步骤失败红色标记也是现状** `PipelineStepNode.tsx:265-280`(`step.error` → 红框+红字块),**不做「每步成功标记」**(满屏绿点会让工作流看起来更复杂);执行结束无完成提示 `runPipeline.ts:287-290` 才是缺口;不做「结果节点=视觉终点」/fitView 定位/结果节点内嵌按钮)、内置模板库 + 帮助中心「5 分钟上手」、命令面板「常用」分组、连线手势教学卡(只教不改)。**已定三条红线: ① 连线手势一律不改**(不恢复左键连线、不改 Handle 显隐、不加连接点呼吸动画、不调 connectionMode/panOnDrag/selectionOnDrag;已实测右键连线的起手必须是操作节点 `FlowPanel.tsx:441-459` 的 `clickedNode !== "table-node"`,输入节点不能起手);**② 不做自动连线、不做任何「未连接」提示** —— 多分支是刻意设计,新节点默认自成一条分支(`buildExecutionBranches` 对无入边节点各自成支,执行时直接吃原始输入,与「连线后再跑」等价),故 `App.tsx` 的 `autoConnect=false` 是**特性不是 bug**,不得自动首尾相连、不得给孤立节点加警示徽标、不得加「自动连接新步骤」配置项;**③ 不做首启引导屏/「三扇门」式选择页**(原 §4.7 与原型 04 已删除,入门路径统一由空状态的「看看示例」主卡承担)。UI 原型(独立 HTML,不随文档分发): `docs/design/prototypes/027/01-empty-state.html`、`02-first-step-canvas.html`、`03-execute-feedback.html` |

| `docs/design/028_multi-tab-concurrent-execution.md` | 多标签页并发执行(**P0 + P1 已实现;P2 的 #13 并发上限设置项已实现,#12「全部停止」未做**,2026-09-30;文首实施记录): 诊断「执行是全局单例」的三处根因——前端 `isExecuting` 布尔(`App.tsx:289`,所有标签页一起置灰 `MainMenu.tsx`/命令面板/`Ctrl+R`)、后端 `CANCELLATION_FLAG` 进程级开关(`pipeline.rs`,取消误杀所有运行)、一批全局 UI 状态(`branchProgress`/`showProgressBar`/`logs`/chart)。**已实现**:引入 **`runId`(RunSession)** 贯穿前后端;后端取消标志改 **`HashMap<runId, Arc<AtomicBool>>` 注册表 + `cancel_pipeline(run_id)` + `RunGuard` RAII 注销**(**`set_pipeline_cancelled` 直接删除**,它正是「取消 A 后开 B 会擦掉取消」的 bug 源);前端 `isExecuting` → **`runsByTab`**(含 `finishRun` 的 5s 收尾计时,替代 `progressHideTimerRef`),`setTabs` 写回改 `session.tabId`(不再随切页漂移);进度/结果/图表按 tabId 路由;批处理钩子 `useBatchFilter`/`useBatchConvert` 改**每次调用传 `RunContext`**(不再捕获「当前标签页」);变量/覆盖确认对话框单可见槽 + FIFO 排队(按 runId);运行中切页不取消、关页先 `cancelRun`;完成通知改由每个 run 的状态迁移驱动(带标签页名)。**UI 定稿 §5.6 已实现**:「执行」按钮改为**标签页菜单**(当前标签页置顶 + 小横线分隔、点行即切过去执行、运行中的行只给「分支 x/y」+「取消」、行内不设执行按钮),运行中**不加图标、不改按钮尺寸**(仅 `data-busy` + `.exec-busy::after` 底部进度线,见 `src/index.css`),去掉 `▾`,不做「全部取消」;标签栏运行徽标保留;进度 pill 右侧补「另有 N 个标签页在运行」弱提示。原型 `docs/design/prototypes/028/01-execute-tab-menu.html`。**测试**:后端 181 / 前端 520(新增 `ExecuteMenu` 8 / `ExecutionConcurrency` 2 / `LogPanel` 2 / `SettingsConcurrencyControl` 3 例)。**P1 已实现**:并发上限 **4**(超出 `queued` 排队 + 注册表变化时 drain 补位,`isTabExecuting` 把 queued 算占用中;取消排队中的 run = 摘队列不起进程;S6 确认时 `releaseRun` 交回槽位)、日志 `tabId` 经 **`RunContext.log`** 贯通(runPipeline / executeBranch / 两个批处理钩子,`RunPipelineDeps.addLog` 因此删除)+ 日志面板「仅当前标签页 / 全部」切换与每行徽标、跨标签页同一输出文件的独立覆盖确认(`reason: "crossTab"`)、菜单「排队中」行与标签页名 tooltip。**P2**:#13 并发上限可在设置页改(1~16,`max_concurrent_runs` + `get/set_max_concurrent_runs`);duckdb 溢写目录按 run 隔离(`TempDir` RAII,`SET temp_directory` 指向 `EasyCsv_duckdb_spill_<pid>_<runId>`)。**未做**:#12「全部停止」入口;T5/T6/T7 仍未单独补断言。关键事实: 后端本已能并发(独立 `spawn_blocking` + 子进程,临时文件已用 `EasyCsv_duckdb_{pid}_{counter}` 唯一名),唯一阻碍是取消标志与前端全局态 |

| `docs/design/029_chart-readability.md` | 图表可读性优化(**P0 + P1 已实现,2026-10-01;P2 未做**;文首「实施记录」): 把诉求分三层且**按此优先级排序** —— **P0 正确性**(不画出会撒谎的图)、**P1 可读性**(本次主体)、**P2 增强**(未做)。**已实现(全部)**: ① **chart 分支不再在 JS 里切 CSV** —— 后端新增 `csv::parse_csv_text`(复用 `csv` crate、`flexible(true)`、`CHART_MAX_ROWS=50000`,已注册进 `lib.rs`),`executeBranch` 删除 `text.trim().split("\n")` + `line.split(delimiter)` 的手写解析 → 含逗号的引号字段/引号内换行/`""` 转义都正确,**图表与预览表同源**;② 命令回传 `truncated`/`total_rows`,`TabChartState` 带上截断标记 → 面板琥珀提示 + 日志,不再静默画部分数据;③ `parseNumericCell` 把非数值判为 `null`(不再 `\|\| 0`),顺带让千分位 `1,234` 正确解析,折线 `connectNulls={false}` 断线 + 面板「已跳过 N 行非数值」;④ `xIndex === -1` 改返回 `column_not_found` + 可用列列表,面板渲染错误卡(与「文件没数据」区分开);⑤ 导出前把 `text`/`line` 改为深色,始终输出白底深字的文档配色;⑥ 隐藏系列四图统一为**过滤数据**(删掉 `stroke="transparent"` 占位);⑦ 新增 `chartTypeLine`…`chartTypeHeatmap` 等键,面板标题、直方图轴名、热力图 tooltip、表单标签与类型下拉全部走 i18n(不再漏 `line`/`heatmap`)。**P1 八项也全部实现**: 新建 `src/modules/data-preview/charts/ChartPrimitives.tsx`(`ChartLegend` + `ChartTooltip`)—— **单系列图例也渲染**并标注 `(Y 轴)`,热力图给色阶图例、词云给「字号=出现频次」;排序 `defaultSortFor`(柱/饼/热力图默认降序、折线保持原序 + 三态下拉);`formatNumber`(auto/integer/decimal1/decimal2/percent/compact,轴 `compact` + tooltip 完整千分位,修掉热力图 `12.0`);9 处 recharts tooltip 收敛为共享组件(显式文字色 + 值 + 占比);Y 轴标签回退列名 + 长类目名 `angle=-30`/`preserveStartEnd`;`CATEGORY_COLORS` 按索引分配(隐藏不再换色)、`HEAT_RAMP` 渐变;词云改**阿基米德螺线确定性布局**(无 `Math.random()`,按文字宽高碰撞检测);三类空状态分别给原因与下一步。**P2 未做**: 均值线、数据标签、对数轴、可达性、聚合口径、PNG 导出、拆 `ChartPanel.tsx`。**验证**: `cargo test --lib` 188 通过(新增 7 个 `parse_csv_text` 用例)、`chartReadability.test.ts` 20 通过、`ChartPanelRender.test.tsx` 11 通过(服务端渲染断言)、`tsc` 与 `eslint` 0 error。原型(独立 HTML,不随文档分发): `docs/design/prototypes/029/01-readability.html`(改造前/后并排:排序+图例+数值格式、统一 tooltip、热力图色阶图例、词云稳定布局、明暗配色、图-表切换)、`02-edge-states.html`(六个失败模式:引号列错位、非数值归零、列名不存在、2MB 截断、三种「空」、暗色导出) |

| `docs/design/030_settings-navigation.md` | 设置导航改版:目录 + 搜索 + 每设置一行(**设计稿 v2,已实现 2026-10-11;文末 §11 实施记录**): 诊断「设置弹窗 = 三段控件(通用/AI/插件)+ 单列滚动 + 底部两按钮」的六个问题 —— ① `通用` 一列 10 段首尾相连,**无目录、无分组、无页内定位**(`SettingsTabContent.tsx:168-441` 是单列 `space-y-6`;三段控件只切「大 tab」);② 段落顺序是历史堆积,不是语义分组(分隔符 / 并发上限 / 主题 / 系统托盘 / 检查更新 / 新手引导同处一列);③ **横向浪费放大纵向问题**(弹窗 `max-w-4xl` 896px,但每段只占 `w-1/3` 或 `w-[300px]`);④ 无锚点可引用(帮助中心只能写「往下滚」);⑤ **没有搜索**(想找「托盘」只能滚 + 眼扫);⑥ **一处真实归类错误** —— `SettingsTabContent.tsx:715-723` 的「清除执行历史」(`clear_execution_history`)被塞进 AI tab 的「清除AI学习数据」组。**方案**:左栏 = 搜索框(吸顶)+ **分组目录(8 条,当前分组高亮)**,右栏 = 吸顶分组标题 + **每个设置一行**(150px 标题 · 描述(可截断) · 控件右对齐,行高 34~36px);形态对齐 macOS「系统设置」(搜索在侧栏顶 / 侧栏是分类 / 内容每项一行)。**搜索**:匹配 `title` + `desc` + **人工 `keywords` 别名表**(如 主题 → dark / theme / 暗色);空格分词按 AND;中文按子串;**跨分组过滤但保留分组标题**(不打散、不按相关度重排 —— 设置项不该跳来跳去);命中子串用 `<mark>` 高亮;**界面上不出现任何计数**(分组条数与搜索结果数都不显示 —— 列表本身就是计数),结果条数只走一个 sr-only 的 `aria-live` 播报给读屏;清空用输入框内的 **✕**(刻意不用「清除」二字 —— 同屏已有 4 个「清除(数据)」按钮);侧栏把不匹配分组**降灰**(不隐藏不重排,保住方位感),点灰分组 = 先清空搜索再跳过去;搜索期间关闭滚动联动。**目录只到分组级、不镜像 18 个条目**的理由:条目级查找已由搜索承担,镜像会把行高压到 18~20px、768px 高窗口必然滚动,并与右侧列表形成「同一份名单出现两次」的冗余。**滚动联动**:取「视口顶部之上最近的分组标题」,基于「元素顶边相对滚动容器顶边」的位置比较(`getBoundingClientRect`)而**不用** `IntersectionObserver`(后者在「短分组 + 快速滚动」下会在两组间抖动);点击跳转把焦点移给组标题(`tabIndex={-1}`)并锁定约 350ms,免得高亮闪一串。**两条契约(均有双向比对的契约测试)**:行 id 唯一且被锚点 / 搜索 / 测试共用;分组在左栏与右栏各出现一次、由同一份数据渲染。**密度收益**:现状每项约 76px(标题 + 描述 + 控件三行)→ 34~36px,18 项从 1578px 降到 902px(57%)—— 先有行密度,搜索才有意义。**三处呈现订正**:①「清除执行历史」移到「帮助与数据」;②「自定义服务商设置」改常显行(不满足条件时禁用 + 说明,不再凭空出现/消失);③ AI 的四按钮簇拆成 4 个独立行(于是每一行都能被搜到)。**红线**:不改任何设置项的取值域 / 默认值 / 落库时机(只有上面三处**呈现**变更);不引入路由或深链;插件组的列表 UI(`PluginManager` / `PluginRow` 及其测试)已删除(§11.13);不改弹窗 `max-w-4xl` / `h-[72vh]`;不给行加图标。**开放问题**:侧栏去留(去掉后每行描述可用宽度从约 380px 增到约 540px,形态变 VS Code 式「搜索 + 一条列表」)、分组粒度(7 组 vs 6 组 vs 8 组)、`/` 作为搜索快捷键、「恢复默认」与「保存设置」的语义不一致(分隔符 / 语言 / 主题按下即落库,其余 6 项要按保存 —— 建议单开一稿)。**实施(2026-10-11)**: P0 九项全部落地 —— 新增 `settingsSections.ts`(6 组 / 18 行 / `keywords` 别名表)、`SettingsRow.tsx`、`SettingsSearch.tsx`、`SettingsNav.tsx`、`utils/settingsSearch.ts`、`hooks/useScrollSpy.ts`;`SettingsTabContent.tsx` 811 → 644 行(只负责「每种控件怎么渲染」);新增 45 个用例(前端 46 文件 / 632 例全绿,`tsc` 与 `eslint` 均 0 error)。与文档不一致处见 §11.2:① **实际是 8 组不是 7 组**(文档写错,已订正);② 搜索**额外匹配分组名**(否则无行的插件组搜不到);③ 滚动联动改用 `getBoundingClientRect`(`offsetTop` 的参照系是 `offsetParent`,在 Radix 里不稳);④ 行布局需要「一行一描述」,新增 7 条描述文案;⑤ 插件目录改为**一插件一行**(`components/setting/PluginSection.tsx` + `PluginEntryRow.tsx`),旧的列表 UI(`PluginManager` / `PluginRow` 及其测试)已删除,逻辑在 `usePluginCatalog` + `services/plugins` 里保留;⑥ 插件行不做整行点击委托(带 2~4 个动作,误点会触发下载);⑦ 分组标题加大加深(`15px / 600`);⑧ **分组容器改用圆角卡片(方案 B,02 号原型拍板)**:组名退到卡片外成 `12px` 灰色小标、不再吸顶,每组分一张 `rounded-xl border` 卡片,行装在卡片里;当前分组仍由左栏高亮 + scroll-spy 指示。⑨ **「并发上限」并入「数据读取」、数据读取再与「帮助与数据」合并为「数据与帮助」并排到第 2 位(界面第 1)** —— 分组 8 → 6,行数不变(18),`settingsGroupConcurrency` / `settingsGroupData` / `settingsGroupHelpData` 键删除,新增 `settingsGroupDataHelp`。**后续反馈(同日)**:去掉两侧全部计数(§11 里 11.6 起逐条记录)、底部动作改为浮在底部中间不再占独立区域、删掉左栏底部快捷键提示、分组「运行管道」更名「并发上限」、「清除执行历史」的归类订正落地;**插件组不再嵌入 `PluginManager` 面板** —— 该组无行,改为标题行携带摘要(计数 + 打开目录 + 获取最新版本,见 `components/setting/PluginSection.tsx`),目录与计数逻辑保留、只是不再有列表入口。 原型(独立 HTML,不随文档分发): `docs/design/prototypes/030/01-settings-directory.html`(改造前 / 改造后 · 浏览态 / 改造后 · 搜索态 三张 + 9 处编号标注 + 三条交互说明)、`docs/design/prototypes/030/02-group-cards.html`(分组容器改用卡片:现状 / 方案 A 卡片即分组 / 方案 B iOS 内嵌分组 + 对比表,待拍板) |

| `docs/design/031_quick-action-dialogs.md` | 右键快捷操作恢复引导式浮窗(**已实现 2026-10-21**): 覆盖筛选(文本/数值)、排序、替换、透视、日期、文本/数值变换、切片、补位、窗口、批量筛选共 11 类;新增 `src/modules/dialogs/quick/`(types / `buildQuickCommand` 纯函数 / `computeAnchoredPosition` / `QuickActionShell` 非模态浮窗 / 11 个表单)。右键在坐标处浮出,Apply 由 `buildQuickCommand` 生成命令+参数+别名;底部「高级参数」带当前值跳现有 `CommandDialog`。`initialParams.ts` 及其 28 例测试删除,断言迁入 `quickCommandParams.test.ts`。`CommandDialog`/`COMMAND_FORMS` 行为不变 |

| `docs/design/032_empty-state-redesign.md` | 空白页(空状态)重新设计(**已实现 2026-11-07**;unslop): 诊断现状 `HomeView.tsx:285-494` 的 11 项 AI 味(渐变图标底、问候标题、四张等宽功能卡 + `推荐 · 30 秒`徽章、蓝/黄多色强调、`transition-all` + `hover:scale-105`、大写宽字距小标题、`h-[26vh]`、无内容预览、`CSV, Excel, JSON` 过度承诺)。方案改为**不对称双列**(左 412 文本 / 右 452 示例表): 主操作「打开文件」+ 次操作「先看看示例」,导入降为文字链接、GitHub 降为右下角文字链接;右侧新增**真实示例表格**(内置销售数据,第 8 行金额为空 → 行号琥珀)+ `search → dedup → groupby` 管道条(替代虚线三步条);新增行号签名、一次性入场动效、4 个空状态专用 CSS 变量(`--paper`/`--paper-rule`/`--empty-warn`/`--empty-ink`)。含 i18n 增删清单、`formatShortDateTime`、`EmptyState.tsx` 拆分方案与验收清单;原型 `docs/design/prototypes/032/01-empty-state.html`(改造前 / 改后亮色 / 改后暗色)。**实施**: 新增 `src/modules/data-preview/EmptyState.tsx`,HomeView 空状态分支 210 → 9 行(586 行),`index.css` 加 4 个空状态专用变量 + `empty-enter`,`utils/format.ts` 加 `formatShortDateTime`,i18n 增 7 删 8;新增 9 例测试(前端 52 文件 / 641 例全绿) |

| `docs/design/033_flow-panel-redesign.md` | 管道画布(FlowPanel)重新设计(**部分实现 2026-11-07;画布背景 2026-11-29 收尾**;unslop): 诊断坐标轴网格、渐变图标底、9px 参数胶囊、绿色选中环、隐藏的右键模式圆点、写死英文 `Input Data` / `5 rows x` / `3 steps`,以及布局常量与实际节点尺寸不一致导致的「首步贴边」。方案改为**账本纸面 + 索引号纸片**: 22px 点阵(React Flow `Background` 替代 `CoordinateGrid`)、输入表 520 宽(文件名 + 行号 + 横线表 + 页脚文件名/行×列)、步骤 264 宽(左侧 `01/02/03` 索引 + 11px 等宽参数行)、结果表固定 520 宽、墨蓝只用于选中索引线/结果数字/连线端点;新增 6 个画布专用 CSS 变量、11 个 i18n key、`numericColumnFlags` 数字列对齐、布局常量订正(264/288/64/24、首步 `table.x+520+64`、结果间距 452)。**已实施**: 画布搜索(360 宽 / 5×32 / ESC keycap)、多选浮条(34 高 / 搜索时隐藏)、右键模式条(左侧常驻 26px 竖条)、按键 HUD(20px keycap / `bottom-11 left-4`)、输入表页脚(去掉左上图标与右上「5 rows x」;左=文件名、右=`{rows} 行 × {cols} 列`;改名待保存时隐藏二者并在右侧显示「列名已修改 + 保存为 rename 步骤」;页脚与标题栏同为拖拽把手)、结果表(固定 520 × 400 / 截断 426;去掉左上图标;行数等宽;CSV/MD 纯文字;26px 琥珀截断条位于表头之上)、选中色改为墨蓝(输入表 + 步骤)、框选墨蓝、标签页墨蓝 + 单标签页关闭,见文末 §13。原型 `docs/design/prototypes/033/01-flow-panel.html`(改造前 / 改后亮色 / 改后暗色 / 状态细节) |

| `docs/design/034_theme-system.md` | 主题系统(**设计稿,未实现**): 把「外观(light/dark/system)」与「主题色」拆成两轴;默认 `data-accent="ink"` 墨蓝,后续 teal/clay/graphite 只覆盖 `--brand` 系 token。方案: `--primary`/`--ring`/`--canvas-ink`/`--empty-ink` 映射到 `--brand`(现有 137 处 primary 自动跟随);新增 `success/warning/info/danger` 语义 token,替换约 61 处绿、93 处琥珀、67 处蓝、53 处红;图表/语法/血缘保留独立调色板;`ThemeProvider` 增加 accent + `resolvedTheme` + 系统监听,设置页新增「主题色」行(墨蓝/青碧/赭石/石墨),localStorage 新增 `easy-csv-accent`。含现状审计、token 示例、文件级迁移清单、分阶段实施、4×2 视觉矩阵、风险与待拍板 |
| `docs/design/040_settings-redesign.md` | 设置对话框重做(**已实施 2026-11-07**;unslop): 030 的信息架构不动,修工艺 —— 十条诊断(底部两个按钮浮在列表上且同权重 / 卡片 `shadow-sm` 套在 `shadow-xl` 里、浅色下白卡与白画布同色 / 头部·目录·内容三层底色 / 字号 13·11.5·11 三档 + 18px 双重内边距 / 组名比行标题左 8px / 原生 checkbox 与自绘控件四种语法并列 / `SegmentChoice` 用 `transition-all` 动 `left` / 主题色是四个**文字**选项 / `/` 快捷键没提示 / 分隔符只有一句话)。**改法**: 1024×680、灰画布 + 无阴影白卡(面阶 + 细线代替阴影)、行高 36→44、字号收成 13/12、标题列 176→190、组名与行标题同一条 16px 线;**底部改为 56px 分隔带**(左「改动即时生效, 保存后写入本地配置」,右「恢复默认 / 保存设置」,保存用 brand 实心成为唯一主操作,列表 `pb-16`→`pb-6`);布尔换开关(`SettingsSwitch`)、数字换步进器、主题色换**四个真色块**(值只写在 `index.css` 的 `[data-swatch]`,与 `[data-accent]` 相邻)、API Key 加显隐、四个「清除」退成红色文字;分隔符行拿内置示例数据 `日期,地区,品类,金额,数量` 实时演示切分(切不开时列数标红),API 控制台外链与这条样例都改走 `SettingsRow` 的**描述第二行**(`extra`),删掉原来两条 `border-b` 子行。**签名**: 分组等宽序号 `01`–`06`,走 `data-index` + `::before` 渲染(不进 `textContent`,不破坏「目录文本不含数字」的断言),取自 `SETTINGS_GROUPS` 顺序而非渲染下标,过滤后不重排。**红线**: 不改取值域/默认值/落库时机、不加设置项、不动 `useScrollSpy` 与插件数据流、不动全局 `Button` 原语(它的 `transition-all` 单开一稿)。原型 `docs/design/prototypes/040/01-settings-redesign.html`。**测试**: 652 例全绿(改 2 处断言: 开关查 `[role=switch]`、主题色查 `aria-label`/`data-swatch`) |

| `docs/design/044_version-control-panel.md` | 版本控制面板改版(**已实施 2026-11-07**;unslop): 把「一版一卡 + 顶部固定 240px 对比区」改成**提交日志** —— 56px 一行、左侧连续竖轨(当前版本实心)、diff 落进行内、行内只留一个 `⋯`(重命名/标签/恢复/删除)、恢复升为展开区按钮而删除退成红字、清除所有版本移到面板底部、相对时间 + `tabular-nums`、允许留空描述(未命名版本)、空状态给解释与入口;「查看」菜单四项补可见勾选。新增 `VersionLogRow.tsx`(单行/展开 diff/行内编辑器)与 `utils/format.ts:relativeStamp`。**两条实测坑**: 轨道 `.version-rail` 作为栅格项只撑到行内容盒(36px),需 `margin-block:-10px` 才连成一条线;`--border-strong` **不是本项目的 token**,未定义变量在 `border` 简写里回落成 `currentColor`(空心节点会变近黑)。测试 678 例全绿。原型 `docs/design/prototypes/044/01-version-control.html` |
| `docs/design/045_data-lineage-panel.md` | 数据血缘面板改版(**已实施 2026-11-07**;unslop): 320px 里放不下节点图(一步 5 列要 525px,`fitView` 后 10px 字只剩 5.5px),所以面板只做**列清单 + 列路径**:按「结果中的列 / 中途被移除」分组、选中列原地展开路径(源 → 每步 → 结果,没动过这列的步骤压成一行)、未选列时给「本次改动」四行摘要;图搬到全屏并改成**泳道图**(列=泳道、步骤=竖线,只有发生变化的列留节点)。类型从四组 tailwind 色退成等宽小字,唯一品牌色只给被追踪列。**数据层三处补丁**才能让路径成立:`rename` 输出列留 `previousName`;`groupby`/`agg` 从 `expression` 的 `as 别名` 解析真正输出列(否则「移除」分组永远为空);`map`/`transform`/`window` 记 `expression` 与来源列。新增 `panels/lib/columnLineage.ts`(纯函数推导)、`LineageColumnPath` / `LineageColumnRow` / `LineageFullscreen`、`utils/lineageSchema.ts`;测试 47 → 712 例全绿。原型 `docs/design/prototypes/045/01-data-lineage.html` |
| `docs/design/046_pipeline-variables-panel.md` | 管道变量面板改版(**已实施 2026-11-07**;unslop):「查看 → 管道变量」的 320px 抽屉从卡片表单改成**变量台账** —— 按「待填写 → 已就绪 → 仅管道引用」分组,48px 两行行(`{{名}}` + 引用数/箭头 + 「默认」+ 值);空默认值置顶带琥珀标记(它会让执行停在补值弹窗),点值行就地改默认(⏎/esc/失焦),点名称行展开引用清单(步骤序号 + 命令 + 参数名,来自新增的 `collectVariableRefs`);类型/复制 `{{名}}`/删除收进行内 `⋯`,「全部清除」改行内确认,新增就地展开并按 `params.ts` 同一套 `[A-Za-z_][A-Za-z0-9_]*` 实时校验名称。**两个行为修复**:`setDefault` 不再用 `inferVariableType` 覆盖手选类型;中文名不再能加进面板(原来是「加得进去但 `{{}}` 永不匹配」的死变量)。菜单入口右侧加琥珀计数(引用且值为空的变量数,`MainMenu` 新可选 prop `pendingVariables`)。文件:`modules/variables/{VariablePanel,VariableRow}.tsx`;`variablePlaceholderHint` 保留(CommandFormShell/VariableHint 在用);045 遗留的 `lineageFullscreen`/`lineageClose` 值与测试期望不一致,按拍板保留「全屏」/「关闭」并同步测试期望。测试 60 文件 / 729 例全绿。原型 `docs/design/prototypes/046/01-pipeline-variables.html` |
| `docs/design/053_command-palette.md` | 命令面板改版(**已实施 2026-11-12**;unslop):Ctrl+K 的 97 条入口从「97 行同权重的 `includes` 过滤 + 5 段分组」改成**命令行式搜索 + 相关度排序** —— 查询行换 `›` 提示符 + 13 等宽字 + `命中 / 可用` 计数;空查询保留分组(组名 11/500 + 等宽计数,去掉 `uppercase` 宽字距与组图标),**一打字就取消分组**,跨组按分数排单列、来源压成右列 10px 标签;命中片段只换 brand 色 + 600 重、不加底色,描述里的命中从灰转墨;**删掉每行那个 `text-transparent` 的 ↵**;680 宽 / 列表 ≤480 / 键帽平铺 / 遮罩 30% 纯色不模糊 / 顶部 48;`↑↓` 回环、IME 组字期间 Enter 不执行、悬停只在实际移动时接管(原来 `mouseenter` 早于 `mousemove`,得划过第二行才回来)。**新增** `src/modules/logs/lib/scoreItem.ts`(纯函数排序与高亮区间)、`lib/paletteTypes.ts`(避免循环依赖)、`src/utils/pinyinInitials.ts`(由 `scripts/gen-pinyin-initials.mjs` 喂 `plugins/pinyin-cli` 生成 711 字表,`dk` → 打开文件);`App.tsx` 给每类 item 补 `source`(同分时命令优先于文件的依据)。测试 768 例全绿。原型 `docs/design/prototypes/053/01-command-palette.html` |
| `docs/design/072_command-panel-redesign.md` | 命令面板(菜单栏「命令」/ ⌘ 打开的那个窗)重设计(**已实现 2026-11-22**;unslop,实施记录见 §12): 280×500 的可拖卡片流 → **520×540 的目录条 + 编号行**。诊断九条 —— 手拖手柄的浮动卡片箱(日志已是抽屉 071、设置是对话框 040)、默认位在右边缘(`panelDock.ts:33`)却与注释「left-center」矛盾且压住 AI 停靠、61 项 × 14 个默认全展开的**英文大写宽字距**分组(滚动约 8000px)、一个操作一张 66px 的 `Card`(名称与两行描述同权、`?` 24px 常驻)、选中 `ring+bg` 双信号、40px 头部塞四件东西、无计数/无插件标记/不能跳分类、分类序是 xan 文档序(`Output` 第一)、空态只说「换个词试试」。**改法**: 单列(无左栏):吸顶分组头(`01`–`14` 等宽序号 + 短名 + 计数)+ **40px 两行操作**(名在上、描述在下)(等宽命令名 100px + 描述单行 + 悬停才出 `?`),悬停 4% / 选中 9% 单一信号,底栏「共 61 个操作」+ 四枚键帽;整条头部可拖、默认位改左缘 x=24 垂直居中(原型给出四个位置候选并逐项对比:左缘 / 锚定「命令」按钮下方 / 右缘居中(现状默认) / 居中偏上;右上被 AI 360–520 + 数据预览 320 占死是弃用右缘的依据;双击头部复位);新增 `COMMAND_CATEGORY_VIEW`(显示序 + 中英短名,**不改 `category` 取值**)把 `Output` 从第 1 挪到第 11;搜索补上中文描述匹配、命中分类名 = 整组展示;首步提示去蓝改灰字 + 2px 墨条。**不动**: 菜单栏按钮本身、`onCommandClick`/`onHelpClick` 行为、dockState 持久化、ChartPanel 的 clamp 默认值。实现:`modules/logs/{CommandList,CommandRow}.tsx` + `modules/logs/lib/commandSearch.ts`(纯函数:分词 AND、分类名命中即整组、未知分类不掉队) + `data/commands/categoryView.ts`(`01`–`14` 显示序 + 中英短名) + `utils/panelDock.ts` 的 `side`/`offset` + 分组头吸顶、无左栏(删 `CommandRail`,面板 380→300→**260 宽 × (窗口高 − 50)**,x=8、顶贴标题栏、底距 8)、工具轨随面板右移(`commandPanelInset`,`translate` 268px)、头部不可拖也不记坐标 + 10 个 i18n 键(删 `noCommandsFound`/`tryDifferentSearch`);行尾 `?` 常驻(`tabIndex=-1`)配 `Shift+Enter`,列表 `role=listbox` + `aria-activedescendant`,拖动坐标改 state,修掉 `keydown(window)` 触发 `contains` 崩溃。测试 837 例(+30)。原型 `docs/design/prototypes/072/01-command-panel.html`(现状 / 方案 A / 6 个状态 / 备选 B·C / 规格与分类映射表) |
| `docs/design/073_menubar-command-input.md` | 菜单栏命令输入框(**已实现 2026-11-22**;unslop,实施记录见 §8): 在标题栏中部加常驻输入框(`›` + `Ctrl F` 键帽,`clamp(180px, 窗口−760px, 420px)`,居中但在会压到「运行」时右移到实测安全线),点击/聚焦即在其下方 11px 展开 620 宽面板 —— 空查询 = 操作 + `01–14` 编号目录 + 当前管道(组头吸顶,无「最近」),打字后取消分组、跨来源相关度单列(操作/命令/**步骤**/文件/标签页/模板,来源压成 10px 等宽右列)。**合并**: 查看菜单的「命令面板」(原 `Ctrl K` 居中模态)与「搜索」(`Ctrl F` 的 `SearchOverlay`)两项删除,两个快捷键都聚焦同一个输入框(074 又删掉 `Ctrl K`,只留 `Ctrl F`);072 的 ⌘ 停靠目录在 074 中已删除。行 34px 单行、底栏 34;命中只换墨色,选中 = 9% 墨底 + 2px 墨条;`< 960` 折成右端图标按钮,面板自带查询行。落地: `modules/logs/CommandBar.tsx`(新,portal)、`CommandPalette` 改锚定 popover、`App.tsx` 增 `category`/步骤来源、`useStepFocus` 取代 `useCanvasSearch`(`easy-csv:focus-step` 居中+高亮)、`useKeyboardShortcuts` 并入 `Ctrl F`。测试 832 例全绿。原型 `docs/design/prototypes/073/01-menubar-command-input.html`(现状红框标注 / 关闭态 / 可输入目录态 / 搜索态 / 窄窗 / 暗色 / 规格 + 合并映射表) |
| `docs/design/074_retire-command-panel.md` | 命令面板退役(**已实现 2026-11-22**;unslop,实施记录见 §5): 073 之后右端 ⌘ 图标 + 260px 停靠目录(`CommandList.tsx`)与输入框面板读同一份 61 条命令 / 14 类、同一张 `COMMAND_CATEGORY_VIEW`,072 的「目录 vs 搜索」分工失效。**采纳 A: 删除停靠面板与 ⌘ 图标** —— 入口 3→1、搜索框 3→2、画布让位 260px→0,工具轨固定 `left-3` 不再横跳;072 的分类序 / 编号 / 行尾 `?` 全部留在 073 的输入框面板。**拍板**: `Alt C` 删除、`Ctrl K` 删除(`Ctrl F` 唯一)、面板首步提示条直接删除、空管道不自动展开、帮助两处都做。连带: 首步引导「添加一个操作」改打开输入框(键帽 `Alt+C`→`Ctrl F`)、引导期输入框描边(`highlight`)、`showCommandHelp(name)` 取代 `handleHelpClick`;帮助文档「Alt+C/Ctrl+K」全部改 `Ctrl F`;删 `CommandList`/`CommandRow`/`commandSearch` 与相关测试(66 文件 / 809 例全绿)。**帮助去向**: 命令表单标题行「文档」按钮 + 输入框面板 `Shift+Enter`,帮助菜单与帮助中心不动。备选 B(空管道时自动出现一次) / C(⌘ 锚定弹层) / D(改成步骤目录)均否掉。原型 `docs/design/prototypes/074/01-command-panel-removal.html`(现状 4 处红框 / 改后 / 首步引导 / 帮助落点 / 四方案对比 / 迁移与度量) |
| `docs/design/076_view-dock-redesign.md` | 「查看」菜单四个停放面板(数据概览/版本控制/数据血缘/管道变量)互相覆盖(**已实现 2026-11-24,采用方案 A**): 四个独立布尔(三个在 `useUIState`、变量在 `App.tsx`)共用一套坐标 —— 概览与版本都是 `right: aiDockWidth; width:320` 完全重合、血缘只避让版本、变量 `z-30` 压住 AI;`panelRightInset` 只算 AI+版本+血缘,标签页带与读数伸到面板下;四面板+AI 最宽 1800px 而窗口默认 1200 且无 `minWidth`。**三案**: A 单槽 + 40px 页签栏(单选,宽度恒定 360)、**B 双列 + 书脊(推荐)** —— 列序固定 概览→版本→血缘→变量、三态 关/书脊(44)/展开(320)、最多两列、第三列按 LRU 收成竖排书脊(留在原位)、画布 ≥ 440 的预算守门、菜单写「展开/书脊/关」、C 一体检查器(360 分段壳 + 待填数挂到 `运行` 按钮)。**落地(方案 A)**: `useViewDock`(单选 + 宽度 + `Alt 1–4`)替掉 5 个布尔;停靠区改成真实 flex 列(面板 + 40px 页签栏,`mt-9` 起),`dockWidth` 统一给主区域/日志 `rightInset`/图表胶囊;查看菜单改 `menuitemradio` + 「关闭停靠区」;四面板共用 `DockHeader`,概览刷新移到事实行。实施记录与三处偏差见该文档 §9。原型 `docs/design/prototypes/076/01-view-dock-single-slot.html`、`02-view-dock-two-column.html`、`03-view-dock-inspector.html` |
| `docs/design/077_tool-run-status.md` | 菜单栏「工具」下拉显示正在运行的工(**已实现 2026-11-24,方案 C**): 八个工具对话框都是模态但**允许运行中关闭**(点背景/×/Esc 直接 `onClose`),关掉后后端 `invoke` 照旧跑;成功分支只写 localStorage + 本地 state,对话框已关时**没有任何回声**(只有失败才 `onShowToast`) → 用户以为关掉=取消,重复启动写同一个输出文件。**方案 C**:条目右端只留「4px 品牌圆点 + 等宽计时」,不新增行、不改顺序;计时复用 `RunTimer` 的 `formatRunningTime`(`0.4 s`/`1:04`),每 500ms 自更新,`sr-only` 保留「运行中」给读屏。**实现**:新增 `src/hooks/useToolRuns.tsx`(`runs: Partial<Record<ToolId, number>>` + 稳定 `begin`/`end` + `ToolRunProvider`/`useToolRun`),App 抬状态并下发,八个对话框各加三行(`begin()` 在 `setIsXxx(true)` 前、`end()` 在 `finally` 首行);`RunTimer` 导出 `formatRunningTime`。不做取消/进度百分比/置顶;「关掉后成功无声」留待后续。原型 `docs/design/prototypes/077/01-tools-menu-running.html` |
| `docs/design/079_usage-ledger.md` | 使用账本 —— 重复使用的回声(**已移除 2026-11-26**,原实现 2026-11-25;unslop): 判断「做薄的、不做游戏层」—— 不做积分/等级/连续登录/排行榜,只记录真实产出。`useLedger` 把每次成功运行折进 `localStorage: easy-csv:ledger:v1`(累计行数/运行次数/文件写入数/总耗时/命令名去重 + 12 道刻痕 + 90 天分桶),以 `runId` 去重;行数取**最后一条成功分支输出**的全量解析结果(不用 500 行预览)。四个落点: `HomeView` 运行读数追加 `本次 N 行 · N 步`、`FlowPanel` 右下常驻 `账本 N 行` → ViewDock 第五个面板 `ledger`(`LedgerPanel`,Alt 5)、右下角 `LedgerMilestoneToast`(5 秒队列重放,`prefers-reduced-motion` 不动)。挂载: `runPipeline` 的 success 分支、`useRunFromStep`(via `step-run`)、`useFileSave.onSaved`(管道保存)、模板应用。设置「运行」组加开关,「维护」组加清空(本机清除,不走 Rust)。新增 `TallyMark` / `LedgerMilestoneToast` / `LedgerPanel` / `useLedger` + 8 例纯函数测试;71 文件 / 835 例全绿。原型 `docs/design/prototypes/079/01-usage-ledger.html`。**2026-11-26 整体移除**: 画布读数里的 `本次 N 行 · N 步`、`FlowPanel` 常驻累计读数、`ledger` 停靠面板、里程碑 toast、设置「运行/维护」两行、`useLedger` 与其纯函数测试全部删除;`runPipeline` 里为计数而做的第二次全量 `parseCsvString` 随之消失。设计稿保留作决策记录 |
| `docs/design/080_command-params.md` | 命令参数框改版 —— **命令优先(方案 C)**(**已实现 2026-11-26 · 61 个命令中 60 个走新面板, 只剩 run**; unslop): 62 个手写表单(约 7.9k 行)把 CLI flag 直接当字段名(`select`/`keep-last`), 人话说明只写在 placeholder 里一打字就消失, 且 **62 个表单只有 3 个用了 `headers`**(其余靠背列名)。诊断结论: 不是样式问题, 而是每个表单各写一遍版式。**改法**: 弹窗主体换成一条可编辑的 `xan <cmd>` 命令, 参数是 token, 点 token 展开编辑器, 未用参数在「还能加」列表里排队; 700×524, 中间区滚动。**三条拍板细则**: ① 列名类参数(`select`/`columns`/`x`/`y`)既能手打也能点表头 chip, 不做必须打开的弹层; ② 所有滚动容器统一 `@/components/ui/ScrollArea`(与 `CommandFormShell` 同一条路径); ③ 主按钮不带 `⏎` 键帽。接缝: `CommandDialog` 的标题/文档/Esc/焦点陷阱不动, 只替换 `<FormComponent>`; `COMMAND_FORMS` 保留迁移期, 提交仍走 `handleCommandSubmit`(params 仍以 CLI 名为键)。实施 5 步: 元数据补 `group` → `ColumnField` → `ParamSheet` 接 `join`/`dedup`/`select` → 迁 10 个高频命令 → 清空旧映射。未决: token 顺序、必填校验时机。实现: `ParamSheet.tsx`(骨架, 滚动走 `ScrollArea`) + `fields/{ParamControl,ColumnField}.tsx` + `lib/{paramMeta,commandTokens}.ts`, `CommandDialog` 按 `PARAM_SHEET_COMMANDS` 分流, 其余命令仍走 `COMMAND_FORMS`。**三个实施决定**: 字段标签做成 `{zh,en}` 双语映射(首版写死中文会在英文界面混排); 位置参数 token 用字段名代替 flag(`连接列 地区`, 复制仍是纯 positional); 首次打开自动展开第一个未填必填项。「还能加」列表按 flag 在左、中文解释在右(flag 列固定 104px), 整行可点即加参数; flag 控件用 switch 且不带文案(滑块用内联 transform, `translate-x-[…]` 在该按钮里实测不生效)。**第二批**把面板扩到 52 个命令(`usesParamSheet` 反向判定, 只有 batch-*/cat/chart/plot/duckdb/scrape/run 保留旧表单), 参数解释回落到命令自带的双语 `description`, 回落顺序为 手工标签 → 描述 → 通用名 → 参数名(`sort --columns` 曾被通用名误显示成「列」, 所以描述必须优先)。测试 73 文件 / 865 例全绿, 明暗两套主题均已实机截图核对。原型 `docs/design/prototypes/080/`(`03-command-first.html` 定稿方向, `00-compare.html` 三案对照, `04-field-vocabulary.html` 剩余 9 个命令的 6 个字段方案)。剩余 9 个的收敛路径见该稿 §9: 缺的是 6 个字段类型(`path`/`path-list`/`table`/`code`/`lines`/`segmented`)+ 命令数据里的 `options`,不是 9 张新界面。 |
| `docs/design/082_step-selection-bar.md` | 已选步骤的操作托盘(**已实现 2026-11-27,采用 A 底部托盘**;unslop): 原「多选操作条」在画布顶部正中、选中一张卡就弹(截图里是裸的「1」+ 复制 + 红色删除), 与标签栏/命令输入抢位置、与卡片 hover 条重复, 且红色删除是全条最响的元素。审计六条后给三案: A 底部托盘 / B 选区上方浮条 / C 顶部上下文行。**采用 A**: 只在 `selectedNodeIds >= 2` 时出现(单张卡走 hover 条与 ⋯ 菜单), 画布底边居中(距底 8, 与右下角手势提示同一条底边, 随 `--log-drawer-height` 上移; 动作只有文字 + 键帽, 无图标); 手势提示从底部居中的卡片改成右下角一行扁平小字, 有选中时让位隐藏(两个表面不同时出现); 计数带单位(`2 步`/`2 steps`, 新增 i18n `selectionUnit`)、1px 分隔、复制/删除挂 `modKeySymbol() C` / `Del` 键帽, 删除默认灰、hover 才 danger, 无阴影, 复用 `quick-enter` 动效; **除按钮外 pointer-events none**(不挡框选/剪切/平移), 剪切/连线/右键框选进行中隐藏, 锁定画布不出现。只改容器与层级, 复制/删除逻辑与快捷键不动。`typecheck` / `eslint` / 全量 73 文件 865 例通过; 原型已在浏览器渲染核对(四框无裁切、无遮挡)。原型 `docs/design/prototypes/082/01-step-selection-bar.html` |
| `docs/design/081_command-dialog-placement.md` | 命令参数容器的放置位置(**已实现 2026-11-27,最终采用 B 锚定浮层**;unslop): 080 之后参数内容已是「命令 token + 字段编辑器」, 但容器一换再换。先试 B → 因 rAF 轮询读卡片矩形 + 每帧重渲染表单**拖动掉帧**而改成 A + D(右栏检查器 + 800×600 宽分栏)→ 用户仍选 B, 于是把掉帧根因修掉。**最终 B**: 浮层贴步骤卡右侧 12px(480 宽, 最高 560, 画布四周留 8); 位置由 React Flow store(`nodeInternals` + `transform`)纯数学算出, 只写 `translate3d`, 画布/浮层尺寸走 `ResizeObserver`——拖卡、Space 平移、缩放全程零布局读取、表单子树不重渲染; 无卡片(新加命令)落画布中心; 标题栏可拖 = 卡片与浮层一起移动(拖动量写进节点位置, 松手走 `persistNodePositions` 保存; 无卡片时浮层单独移动), 无遮罩、点画布不关闭。`HomeView` 画布列包 `ReactFlowProvider`; 删除 `CommandInspector`、`fill` 属性、`commandInspectorOpen` 与 App 的 ViewDock 互斥(常驻恢复), ViewDock/日志/图表右侧偏移回归原值; `CommandFormShell`/`ParamSheet` 回到 `bodyMaxHeight`。原型 §02.1 记录旧实现与新解法的对照。typecheck / eslint / 全量测试通过。原型 `docs/design/prototypes/081/01-command-dialog-placement.html` |
| `docs/design/083_shortcuts.md` | 可自定义快捷键(**已实现 2026-11-27**;unslop): 12 个组合原先写死在 `useKeyboardShortcuts` 的 if/else 里, 用户无法改键。**方案 A**: 设置页「窗口」之后新增「快捷键」组(序号 `04`,`summary: "shortcuts"` 专属面板), 一行一动作 + 84×28 等宽键帽, 点击进入录制。combo 用平台中立字符串(`Mod+S` / `Alt+Q`, `Mod` = Ctrl/⌘, 修饰键**精确**匹配); 录制在 window **capture** 阶段 `preventDefault` + `stopPropagation`(录 `Ctrl+S` 不会顺手存盘), `Esc` 取消, 单按修饰键忽略; 裸字母与仅 `Shift` 拒绑, 冲突拒绑并提示「与『X』冲突」(不自动交换); 绑定即时生效 + 即时持久化(不等底部「保存」), 「全部恢复默认」只在改过时出现。持久化是后端一个 **JSON 字符串 blob**(`AppConfig.shortcuts` + `get_shortcuts`/`set_shortcuts`), schema/校验归前端, `mergeShortcuts` 丢弃未知 id、缺失回默认; 分发改成查表 + `switch(action)`, 原有 guard、输入框让位、对话框内不触发 `Mod+F` 全部保留。新增 `src/lib/shortcuts.ts` / `src/hooks/useShortcuts.ts` / `src/components/setting/ShortcutsSection.tsx` + 13 例测试; typecheck / eslint / `cargo check` / 全量 75 文件 879 例通过 |
| `docs/design/084_result-table-redesign.md` | 结果表的版式与位置重设计(**已实现 2026-11-28,采用 B 底部结果抽屉,日志页签固定第一位**;unslop): 原实现是画布节点「整张图最右 + 60、逐张下移 450」, 每格 1px 边框、数据用 `--muted-foreground` 比表头还淡、数值左对齐非等宽、列宽 `520/列数` 均分、固定 400 高(6 行只占 197px)、空值无标记、执行后不 `fitView` 常落在视口外, 且 `width:520`/`w-[560px]`/`height:426`/实际 400 四个常量互不一致。**实现**: 新增 `src/components/layout/BottomDock.tsx`(页签栏 + 高度/拖拽/最大化 + `--bottom-dock-height`, 替代 `--log-drawer-height`), 面板切换是**页签**(`role=tablist`, **日志永远第一**、结果按分支 `result:<n>` 跟在后面; 试过下拉 select, 用户否决已回退); `LogPanel` 增 `embedded` 模式(不画 fixed 壳与标题, 保持挂载以免切页签丢过滤/滚动), 并把自己的工具栏(等级 chips/范围/搜索/四个动作)经 `DockHeaderSlotContext` **portal 进抽屉头行**(与页签同一行; 窄抽屉下范围切换隐藏、chips 滚动 + 渐隐); 新 `src/modules/results/`(ResultTable 账页表: 表头一条 22% 实线 + 行间 8% + 无竖线 + 行号槽 + 数值右对齐等宽 + 空值 12×1px 短线; ResultMeta 步骤链 + 计数 + 分体复制(**与页签同一行**) + ResultsPanel(表格包在 `ScrollArea` 里, **无页脚**); lib/resultTable.ts: 数值列判定/空值计数/CSV·Markdown 文本); `ResultPreview` 增 `steps`; **删除 `ResultTableNode`** 与画布注入, `FlowPanel`/`HomeView` 不再收 `resultPreview`; 结果产出即打开结果页签(后台标签页只存不弹), `Alt+R` 结果 / `Alt+Q` 日志。**2026-11-30 订正**: 表格由 `w-full` 改 **`w-max`** —— 抽屉是整窗宽,`w-full` 会把列摊满整行,现在列按内容宽度挨在一起(单元格上限 320px 截断),超出抽屉宽度由 `ResultsPanel` 的 `ScrollArea` 横向滚动(Radix 挂上横向 bar 后 viewport 才会 `overflow-x: scroll`)。**未做**: 画布折角(用自动打开页签替代发现入口)。typecheck / eslint(0 error) / vite build / 全量 76 文件 894 例通过。原型 `docs/design/prototypes/084/` |
| `docs/design/085_csv-diff-workspace.md` | 对比差异改成工作区视图 + 顶部「结果优先」(**已实现 2026-11-28,第二轮采用 D**;unslop): 一轮把 `fixed inset-0` + 遮罩 + `aria-modal` 的模态框改 `absolute inset-x-0 top-9 bottom-0 z-floating`(`top-9` = 菜单栏高度, floating 40 在 chrome 45 之下、modal 50 之上, 菜单栏与下拉始终可用、对比不退出), 删遮罩/圆角/阴影, `role=region`, Esc 让位给菜单/对话框, 工具菜单二次点「对比差异」改 no-op。**二轮 D「结果优先」**: 顶部不再是常驻表单 —— 未对比时**空状态就是设置面**(居中 680: 标题 + 两个 44px 文件槽 + 分隔符/键列 + 开始对比 + 四行图例, × 浮右上); 对比完成后顶部只剩 **36px 摘要行**(A↔B 文件名 · 关键列 · +新增/−移除/~修改/≈相同 · 耗时(≥1080) · 分页 · 重设 · ×), 统计行并入, 表格从 36px 开始(原 194px)。配置收进 520px 浮层(点文件名/关键列/重设打开, 点外或 Esc 关闭, 浮层开着时 Esc 只关浮层; 对比成功自动收起), 首次对比期间设置面保留并显示计时。新增 i18n `csvDiffEdit`; 测试 7 例 + 原型 `prototypes/085/{01,02}`。typecheck / eslint / 全量通过 |
| `docs/design/086_multi-pipeline-execution.md` | 多管道运行(**P0 已实现 2026-11-28**;unslop): 诊断现有多分支执行 —— 分支 = 源→汇完整路径(`buildBranches.ts`), 公共前缀重复跑、多入边无汇聚语义、`output` 注入每条分支末步导致同名覆盖、失败后只报一个总状态; 进度是单值 `{current,total,name}`(`HomeView.tsx`), 节点只有 `error` 态(`PipelineStepNode.tsx`), 结果按成功分支堆成「结果 N」页签(`App.tsx`), 执行前没有计划预览。给三案: **A 运行清单**(执行菜单 drill-in: 空闲多分支行尾「分支 ›」进入选择级, 默认全选, 可勾选任意子集或只跑一条; 单分支保持一键运行; 底栏只做进度/结果与「运行剩余」; 节点五态 + 结果改「分支 NN」, 后端零改动) / **B 分段 DAG**(节点只跑一次, 扇出/扇入切段, 段级并行, 中间结果物化临时文件, 多入边先按边序拼接, `{segment}` 输出占位) / **C 管道作业台**(跨标签页作业列表; 因会引入标签页→运行→分支→作业第四层, 建议不单独做)。推荐 **P0 做 A, P1 做 B1(段划分 + 共享段只跑一次), P2 段级并行与输出占位**。原型: `docs/design/prototypes/086/{01-audit,02-option-a-run-list,03-option-b-segment-dag,04-option-c-pipeline-jobs,05-run-menu-branch-picker}.html`。**实现**: `buildRunPlan` 选择模型、`BranchPicker`(菜单第二级, 320px)、`RunPanel`/`RunRow`(底栏运行页签)、`executionStates` 节点态、结果页签「分支 NN」与失败页; 新增 `RunPanel.test` 4 例与 `ExecuteMenu.test` 3 例。**未做**: 按分支取消、680 宽完整计划页第二入口。 |
| `docs/design/087_palette-audit-and-fixes.md` | 配色收尾(design 034 的 P3/P4 末段)(**已实现 2026-11-29**): 全量 token 对比度审计(oklch→sRGB→WCAG)查出的都是**色值错误不是风格问题** —— `processChartData.ts` 的 `DEFAULT_COLORS` hex 在渲染前写进 series,压过 `ChartPanel` 的 `var(--chart-N)`(暗色 `#4f46e5` 对画布 2.96:1,暗色档 7.2–8.9 的 token 一次没用上);`#8884d8`(recharts 出厂紫)当默认值 4 处;`--flow-line-color` 对画布 **1.94:1**;`--muted-foreground` 在暖画布 4.28:1(chip 叠 `/70`+9px 后约 2.4:1);热力图按 `ratio>0.55` 换白字导致 heat-2/3/4 白字 2.84/3.79/**2.34:1**;`.animate-pulse-once` 的 `rgba(var(--primary),.4)` 对 oklch 无效,光圈从未出现过。**改法**: 新增 `hooks/charts/palette.ts`(唯一色板,`chart-1` 跟随 accent)与 `utils/cssColor.ts`(`resolveCssColor`/`resolveThemeColor`,canvas 2D 当转换器);`--flow-line-color` 亮 `oklch(0.62 0.006 85)`/暗 `0.66`(与画布同 h=85)、`--muted-foreground` `0.54`、`--chrome` 亮 12%→**6%** 暗 16%→**9%**(外壳不再随 accent 大面积变色);**2026-11-30 二次订正**: 浅色 6% 算出的 L 0.9652 与画布 0.9650 只差 **1.001:1** —— 壳与桌面同明度、只差 90° 色相,所以改为**中性压深** `--chrome: color-mix(in oklab, var(--foreground) 3.5%, var(--canvas-bg))`(实测 `#eceae6`,对画布 1.084:1)+ `--chrome-hover` 5.5% + `--chrome-border` 22%→14%(暖灰底下主题色细线会显冷),`--muted-foreground` 0.54→0.52 以保住栏上键帽的 4.5;**别再加主题色浓度** —— brand 色相(250°/200°/50°…)与画布 85° 相反,掺进去会抵消彩度,栏反而变成全窗最灰的面,且 10% 就让栏上次要文字跌到 4.27。暗色不动(0.202 对 0.185 已是 1.035:1 一档)。细节见 087 §7.6。**2026-11-30 深色整条阶梯订正(§7.7)**: 页面 0.145 中性近黑 → **0.185 暖**(h=85),画布 0.185→0.205、卡片 0.205→0.235、浮层 0.235→0.27、控件底 0.269→0.30、正文 0.985→**0.96**(对纸面 17.2:1→14.8:1,去眩光)、次要文字 0.708→0.735;深色 `--chrome` 改成与浅色同一条声明(`foreground 3.5% 叠画布` = 向墨色走一档,不再掺 accent)。**阶梯别照抄浅色的 ΔL** —— 近黑区段同样的 ΔL 换来的对比度更大,这里按对比度配(页→桌 1.04 / 桌→纸 1.07 / 纸→浮 1.11)。备选「再亮一档」(0.215/0.235/0.265/0.30)未采用、暗色 `--input` 由 `neutral-500` 改 `oklch(1 0 0 / 18%)`(与其他边线同档)、新增 `--heat-ink: oklch(0.22 0.012 250)`(heat-3 上 4.56:1)+ `heatLabelColor` 按**插值亮度**选字色(只有最暗一档用白);删零引用的 `--canvas-line`/`-strong` 与 `.animate-pulse-once`;`check:theme-colors` 修掉两条失效 allowlist、排除测试目录、**新增「禁止裸 hex」**(豁免 `#fff`/`#000` 与导出用的固定文档色)。**导出坑**: `XMLSerializer` 不解析 `var()`,导出前必须 `getComputedStyle` 回写实色,否则文件里留 `fill="var(--chart-1)"`(PPT/Word 全黑)。原型 `docs/design/prototypes/087/01-palette-audit.html`(现状/建议 × 浅色/深色 双开关) |
| `docs/design/088_canvas-step-spacing.md` | 画布步骤间距(**已实现 2026-11-29**): 添加步骤时新卡片与已有卡片叠在一起 —— 四个问题叠加: ①`usePipelineLayout` 只读 `step.position`(拖动前一直是空),画布上已渲染卡片的位置没回传,打包器每轮从空网格开始,把「第一个空位」给新卡片 = 第一张卡的位置;②`COLUMN_WIDTH 220` 恰等于卡片宽 `w-[220px]` → 列间 0 间隙;③`ROW_HEIGHT 75` 小于卡片实际高度(1 行 66 / 3 行 86 / 5 行 126)→ 高卡片被压掉最多 51px;④网格起点 x=0 与输入表右缘(-500+520=20)重叠 20px。附带: `node.width` 写 240 而卡片 220;`dagre.layout()` 的结果**从未被使用**(`stepIndex===-1` 分支对步骤节点不可达)。**改法**: `estimateStepHeight()`(46 + rows×20 + errorLines×16)统一 dagre 盒子/React Flow 首帧/打包器三处尺寸;列距 252、行距 = 卡片高 + 18、起点 64;打包器改为**矩形碰撞**(已占用矩形含输入表与所有已有位置),被挡就滑到其下方;`usePipelineLayout` 把画布位置补回 `step.position`(tidy 仍全清)。不做: 自动 fitView、真正启用 dagre、改 5 张一列的上限。测试 +5 例(高度增长/堆叠 18px/列间 32px/不重叠/避开输入表) |
| `docs/design/089_simple-mode.md` | 简易模式(**已实现 2026-12-09**;unslop): 画布保留为高级模式, 标题栏新增 `简易 / 高级` 切换(日志左侧, 无「模式」字样); 简易模式精简标题栏(隐藏命令输入、日志、AI、停靠面板、查看菜单、运行按钮)并隐藏底部结果停靠/右侧停靠/AI/图表。工作区为**左工作单 + 右输入预览**: 文件头、短动词+参数摘要的步骤行、可滚动 15 操作下拉框(筛选/去重/排序/透视/窗口/选择列/删除列/重命名/替换/整理文字/日期/数值/补齐/填充空值/DuckDB)、底部 52px 操作条(空闲无状态;运行中 `运行中 · N 步 · 计时`;失败时左侧显示 `01 · 错误信息`;成功后显示 `导出到 路径`,均省略超长部分; 运行并导出对话框: CSV/Excel, 仅 CSV 显示分隔符, 保存位置自动生成且只读展示 —— 源文件同目录 + 源文件名 + `_easycsv_` + 时间戳); 无步骤时给 3 个建议, 右侧显示输入预览。**共用同一条管道**, 运行并导出复用 `handleSaveIntermediateAsInput`(一次运行不截断写出完整结果, CSV 使用自动生成的保存路径与所选分隔符, XLSX 先写临时 CSV 再 `csv_to_xlsx`, 不弹系统保存框), 右侧始终是打开文件的输入预览, 不再回填运行结果。新增 `hooks/useViewMode.ts`(localStorage, 默认 advanced)与 `modules/simple-mode/`(SimpleWorkspace/SimpleAddStepMenu/SimpleExportDialog/SimpleTable/describeStep/simpleOperations/simpleExport); 11 个操作复用设计 031 引导浮窗, 步骤编辑也打开同一浮窗并回填(`simpleDraft`), 去重/保留列/计算/截取仍用参数面板。**已知差距**: 每步行数差需后端在步骤间计数(当前整条分支一次跑完), 去重/保留列/计算/截取仍无引导表单, 分组汇总引导表单一次一个聚合。原型 `docs/design/prototypes/089/01-simple-mode.html` + 7 张 PNG。测试 87 文件 / 967 例全绿。 |
| `docs/design/090_gitee-update-source.md` | **更新源(Gitee)**:应用更新与插件共用一个源(**已实现 2026-12-17**): 应用更新——Gitee 只有裸安装包附件、没有 `latest.json` + `.sig`,故不走 `tauri-plugin-updater` endpoint 覆写,改由后端 `update.rs` 的 `check_gitee_update`(Gitee 公开 API 列表 → 最高 semver → 平台资产选择)/ `install_gitee_update`(校验 `gitee.com` URL 与 `.exe`/`.msi` 文件名 → 流式下载到 temp + `gitee-update-progress` 事件 → 仅 Windows 以 `/P /UPDATE` 启动 NSIS 安装器后退出)提供。插件跟随同一个 `AppConfig.update_source`:Gitee 源清单读 `https://gitee.com/tansen87/easy-csv-plugins/raw/main/catalog.json`(GitHub/jsDelivr 兜底,同一签名),资产下载先试 Gitee 对应 release 路径再回退目录原 URL;`ALLOWED_HOSTS` 加入 `gitee.com`/`raw.giteeusercontent.com`/`foruda.gitee.com`;缓存按 `source` 区分。设置页「更新」组只有**一个**「更新源」分段器(GitHub/Gitee),不再有独立插件源 switch / Gitee 令牌行;保存后递增 `catalogRevision` 让已挂载的插件列表重读。配置只有 `AppConfig.update_source`(`get/set_update_source`),不保存任何令牌。前端 `services/update` 按 `source` 分流,`UpdateSession` 增加 `source`/`releasePageUrl`/`giteeDownload?`,「有新版本」改判 `available`;更新弹窗按来源显示 `GitHub Releases` / `Gitee Releases`。非 Windows 与无平台安装包时禁用一键更新、保留手动下载页 |
| `docs/design/091_settings-autosave.md` | 设置自动保存(**已实现 2026-12-20**): 取消设置对话框的「保存设置」步骤 —— `useAppSettings` 的每个 setter 立即 `setState`,再经 **300ms 按设置项防抖**后 `invoke` 对应 `set_*` 命令(同项连续改动合并为一次写、取最后值;同一命令按 Promise 链串行写;失败 toast;`loadAll` 走内部状态 setter 不触发写);`flushPending()` 在设置对话框关闭、`beforeunload`/`pagehide` 与卸载时立即写出待写项;`SettingsDialog` 删 `onSave` 与保存按钮、底栏只留「恢复默认」+「改动即时生效并自动保存」;`App.tsx` 删 `handleSaveSettings`,更新源 await 后递增 `pluginCatalogRevision`,日志保留天数 await 后调 `refreshRetention()`;删 i18n `saveSettings`。插件下载前缀行不在此列(保留行内保存按钮) |
| `docs/design/092_daily-auto-update-check.md` | 自动更新检查改为每天一次(**已实现 2026-12-20**): 启动 5s 后的静默检查由「每次启动」改为**每个本地日历日最多一次** —— 新增 `src/utils/autoUpdateSchedule.ts`(`localStorage` key `easy-csv-auto-update-last-check` 存 `YYYY-MM-DD`,`localDateKey`/`hasCheckedUpdateToday`/`markUpdateChecked`,存储异常降级为每次启动检查);`App.tsx` 的 `checkForUpdates` 入口记日期(手动检查也算今天已查),启动 effect 当天已查则不挂 5s 定时器、回调再查一次;手动检查不节流 |
| `docs/design/093_unified-file-conversion.md` | 统一文件格式转换工具(**P0 已实现 2026-12-20**): 工具菜单第二组新增「**格式转换**」—— 三步对话框(选文件/文件夹[含递归]→ 目标格式 9 项主列表[Excel/CSV/JSON/JSONL/Markdown/HTML/TXT/LaTeX/NumPy]→ 默认源文件同目录或指定目录),一键转换、磁盘同名覆盖、逐文件进度与错误隔离、运行中可**取消**(`cancel_convert`)、上次记录 `easy-csv-convert-last`;底层 xan `from`/`to`(CSV→其它 `to`、其它→CSV `from`、其它→其它 `from`→临时 CSV→`to`,仅第一个 sheet);后端 `crates/core/src/convert.rs`(`scan_convert_sources`/`convert_files`/`cancel_convert`,`convert-progress` 事件、`.part` 原子落盘,Rust 11 例含真实 xan 集成);前端 `ConvertFormatDialog.tsx` + `utils/convertFormats.ts`(格式表)+ `utils/convertHistory.ts` + `useToolRuns`/`useUIState`/`App.tsx`/`MainMenu.tsx` + i18n;前端测试 `ConvertFormatDialog.test.tsx`(10 例)+ `convertFormat.test.ts`(7 例);保留「转为 Excel」「合并工作簿」与画布 `from`/`to`/`batch-*`;未做: 拖放、高级 JSON/分隔符选项(P1) |
| `docs/design/094_native-ui-migration-assessment.md` | **原生 UI 迁移评估(评估稿,未实施 2026-12-24)**: 回答「Tauri + React 能否换成原生 UI」—— 后端 Rust 20 文件/约 1.7 万行(约 100 个 Tauri 命令)可复用;前端 363 文件/约 7.57 万行 TS/TSX + 94 测试文件/约 1.65 万行需重写;最难的是 ReactFlow 画布、Recharts 图表(含词云/导出)、设计系统与 i18n;对比 GPUI/egui/iced/Slint/Dioxus/平台专属方案;估算单人 34–53 人周(约 8–12 个月,AI 辅助 3–6 个月;MVP 垂直切片 6–10 周);推荐 2 周 PoC + `easycsv-core` 拆分 + 双轨垂直切片;含低风险替代(现有 Tauri 性能/瘦身)与待确认问题 |
| `docs/design/095_cpui-flow-canvas.md` | **CPUI 版 ReactFlow 画布设计(设计稿,未实施 2026-12-24)**: 用 CPUI 0.4 的 `.scale()/.translate()` 缩放子树(节点为真实 CPUI 控件)+ 底层 `ui.canvas`(Painter 画点阵/贝塞尔边/箭头/虚线)+ 顶层 `pointer_events_none` canvas(连线预览/框选/切割)+ `Gesture` 状态机与纯几何模块(`resolve_handles`/`pick_start_handle`/`getBezierPath` 控制点/切割几何移植);覆盖节点拖动、多选/框选、Copy/Paste/Delete、fit/左上工具轨「平移」/滚轮缩放、聚焦步骤、菜单/参数浮层(`dropdown_menu`/`overlay`/`floating_panel`)、`cpui-test` 测试与 4–6 周分阶段计划;**交互拍板: 去掉鼠标交换与中键, 左键只做节点拖拽/画布平移(左侧工具轨「平移」)/框选(「框选」工具), 右键为节点上拖出连线与空白画布拖出切割删除**;因此唯一前置缺口是 CPUI 0.4 右键只上报按下(`Input.secondary` 单帧, 无 `secondary_down/released`), 需补 ~30–60 行(方案见 §8.1);按键按住集合/WASD/Space 平移不再需要;切割 `clip-path` 分片动画需简化。**已复核 GitHub `v0.4.3`(2026-12-24, §0.1): 右键按住状态与旋转/多边形裁剪仍未提供(补丁仍必须), 但 0.4.1 修了缩放容器内 select/combobox 弹层宽度(#552)/圆角裁剪边框(#524)并加 `Ui::reveal`/`Ui::spring`/`MotionEffect`/`set_decorations`, 0.4.2 改分数 DPI 文本与 `CellSpan`/`Frame::cell_char_in`, 0.4.3 回滚 0.4.2 的 Windows DXGI 呈现回 GDI softbuffer 并复 0.4.0 文本基线 → Windows 直接用 0.4.3, 跳过 0.4.2**;§0.2 增与 GPUI 0.3.0 对比: GPUI 原生支持右键拖拽(`MouseMoveEvent.pressed_button`)与 GPU 自绘更强, 但无 `.scale/.translate` 真实控件子树(节点卡需全自绘)、体积更大;结论仍是 Easy CSV 用 CPUI + 补右键状态更合适 |
| `docs/design/096_native-ui-migration-plan.md` | **原生 UI 迁移实施计划(M0/M1/M2 第一刀/M3 第一刀已实施 2026-12-24)**: 基于 094/095 与 CPUI 0.4.3 + 右键补丁 + `flow_canvas` PoC, 采用「双轨渐进 + 垂直切片」——旧版 Tauri/React 迁移期冻结只修阻断 bug;后端抽 `easycsv-core`(无 tauri/cpui, 4 类事件改 `EventSink`, 旧 Tauri 命令留薄壳转发, 保留 SQLite/数据目录兼容与 golden 测试);新增同仓 workspace `crates/core` + `crates/app`(CPUI 原生壳: NativeApp 状态、tokio+mpsc 任务/事件通道、主题/i18n、`flow/` 画布、workbench、simple、commands、tools、charts、settings、ai、help、platform);数据目录/SQLite schema 不变, localStorage 偏好审计导入;切刀按 PoC 对齐并明确**松手后两片掉落必须保留卡片文字**(推荐 Offscreen 卡片快照 + 软件旋转/多边形裁剪成 `Bitmap` + `ui.image`, 含性能预算与备用方案);给出 React→原生模块映射表、M0–M7 阶段(合计约 23–37 人周, 首个两周排期)、测试金字塔/P0 切换验收/性能基线、风险应对、切换与回退(原生预发布独立渠道, data 兼容可回退)以及 6 项待确认问题。**§11 M0 已落地**: workspace + 14 个模块迁入 core + 旧壳薄 wrapper + 原生壳(文件对话框/后台任务/CSV 预览 50 行/主题/中英文) + `native.yml` CI; core 217 测 / 旧壳 22 测通过。**§12 M1 已落地**: 原生壳 filter 步骤(多步增删/表达式输入/回车运行) → `execute_xan_pipeline` → 结果表(5 万行上限) / 源文件切换 / 取消 / 多行错误卡单行状态摘要 / 导出 CSV(默认 `<stem>_filtered.csv` + 后台写盘); 修复 core `pipeline.rs` 单命令同步喂 stdin 导致大输出死锁且取消无效的 bug(改 feeder 线程 + 回归测试); core 218 测 / app 4 测 / 旧壳 22 测通过; 实测 46MB/200 万行 filter 188ms、取消/错误/导出/中文样本预览与 Unicode 粘贴均通过; 遗留: 结果整段读内存(流式留 M3)、`cpui-test` 待 M2 接入、真实 IME 候选窗人工确认。**§13 M2 第一刀已落地**: CPUI fork `easycsv-secondary` 右键补丁 pin 到 app 依赖; `flow/{model,geometry,cut,snapshot,canvas}` 实现真实控件节点(输入卡+filter 表达式框)、贝塞尔连线/环检测、拖动/框选/多选/剪贴板/撤销重做、平移/缩放/双击 fit、右键切刀(Offscreen 卡片快照逆变换+多边形裁剪 Bitmap 两片掉落保留文字)、`Ctrl+F` 命令面板(先接 filter)、拓扑排序执行顺序并接回 M1 运行/结果/导出; app 12 测通过; 实机验证连线/切割/撤销/缩放/环拒绝/运行 16 行 77ms 通过; 遗留: 61+ 命令、版本/模板/血缘/变量、`cpui-test`、100 节点性能与亮暗/DPI 截图对照。**§14 M3 第一刀已落地**: `workbench/{mod,render}` + `app.rs` 重构为多标签 Workbench(TabState 独立 file/flow/result/logs/dock)、并发调度(上限读 config 默认 4、FIFO 排队/取消/按 run_id 路由补位)、底部单槽 dock(日志: 当前/全部标签+级别+搜索+写 core JSONL / 结果 / 运行历史: 读写 core `execution_history.db`+清空)、简易模式(左预览+右线性 filter 步骤共享 FlowState+运行并导出自动保存)、空状态打开示例数据、`true` 位置参数被误当 flag 的 core pipeline bug 修复; core 219 测 / app 20 测通过; 实机验证 600 万行运行 428ms、max_concurrent=1 排队/自动补位/跨 tab 结果路由、简易导出 7,905 bytes; 遗留: 右侧 ViewDock、简易引导浮窗、流式输出、session 持久化、并发设置 UI、拖拽/最近文件等。**§15 M2 第二刀已落地**: core 内嵌 61 命令/446 参数目录(`crates/core/src/commands.rs` + `crates/core/assets/commands.json`)并加计数/默认值/native 校验 3 测; Flow 模型泛化为 Input/Filter/Command + `command_id`/`params` + `StepCommand`, 卡片快照保留文字; 画布命令面板搜索 61 命令(native 禁用提示、Ctrl+F 自动聚焦), Command 节点卡显示参数摘要与缺参红字, 「参数」按钮弹出锚定面板(flag/select/文本, 1.2s 分组撤销, Esc/× 关闭), 通用步骤共用选择/复制/删除/切刀; `step_commands()` 拓扑排序并按元数据顺序序列化 `PipelineCommand`; `TaskEngine::run_commands` 统一执行, `Workbench::start_run` 缺必填参数时打开面板并提示 `step_params_required`; 画布高 268、dock 高 232; core 222 测 / app 24 测通过; 实机添加 `sort` 填 `select=金额` + `--reverse` 运行 219 行降序、缺参阻断并弹面板。**§16 M3 第二刀已落地**: 右侧单槽 ViewDock（设计 076 A：概览/版本/血缘/变量）+ 文件路径 FNV pipeline id 版本持久化 + `{{name}}` 变量替换 + `graph_json`/`load_graph_json` + 外部文本框聚焦让出快捷键; app 30 测。**§17 M4 第一刀已落地**: 顶栏工具下拉菜单（格式转换/转为 Excel）+ 原生格式转换对话框（源文件/文件夹、递归、9 目标格式含 LaTeX/NumPy/TXT、源目录/指定目录、同名覆写提示、进度/取消/逐文件状态/汇总/打开输出目录、上次记录存 config.db）+ TaskEngine `ConvertSink` 进度转发; core 222 测 / app 33 测通过; 实机验证 CSV→Excel、JSON→CSV 批量转换与跳过/失败隔离。**§18 M4 第二刀已落地**: 补齐合并工作簿/分离好坏行/按行拆分/编码转换/CSV 对比/清洗特殊字符/按组枚举 7 个工具（统一 480px 表单对话框 + `TaskEngine::run_simple_tool` + `SimpleToolJob` 7 变体），工具菜单共 9 项；app 35 测通过；实机按行拆分示例 219 行→3 个 part 文件 |
| `docs/design/097_cpui-ui-vs-tauri-0.8.10-diff.md` | **CPUI 原生 UI 与 Tauri v0.8.10 UI 差异清单（2026-12-27，第一轮+第二轮对齐已实施）**：对照 v0.8.10 `src/**` 与 `crates/app/src/**`，按 12 个区域逐项列出差异并标注 ✅/◐/⏳；第一轮完成主题 token/标题栏菜单/标签条/空状态/画布/底部停靠栏/ViewDock；第二轮完成 P0 视口结构（底部停靠栏浮层可拖高/最大化、画布左侧浮动竖栏替换顶部工具栏、简易模式重排）与 P1 主题色 8 套+外观/语言/主题色持久化、文件菜单保存管道/导入/导出工作流（`workflow.rs`）、帮助中心/报告问题/检查更新版本号/关于；第三轮补齐 P1 剩余：工具「批量筛选」「合并 CSV」（`tools/batch_cat.rs`，真实 xan 冒烟）、空状态「最近文件」（`recent.rs`）与「导入工作流」链接；第四轮落地 P2 首批：标签双击内联重命名、命令面板「当前管道/最近文件/标签页」分组 + 悬停跟随、500px 输入表格节点（前 5 行预览）、首步引导卡/手势提示开关/多选浮条、结果区步骤链 + 行×列 meta + 复制 CSV/Markdown 下拉、设置 960×620 居中模态（替代右侧 Sheet）；第五轮：停靠栏头部 meta 槽托管日志范围/级别/搜索/复制/清空，标签成功/失败圆点与结果未读点，标题图标激活下划线与日志错误红点；第六轮：步骤节点动作条新增「…」更多菜单（创建副本/删除步骤），设置新增「窗口与通知」分组（最小化到托盘/执行完成通知，共 7 组）；第七轮：面板停靠状态（底栏开关/高度/最大化 + ViewDock 面板/宽度）持久化到 `data/panel-state.json`，ViewDock 左侧新增 4px 拖拽调宽 280–420；第八轮：日志头部新增「导出」到 `data/logs/export-*.log` 与打开日志目录按钮；第九轮：结果错误改用 danger 卡片（run_error/执行失败/parse_error），命令面板标签支持查询子串 accent 高亮；第十轮：日志级别列传按 INFO/WARN/ERROR 着色，日志头部新增「历史」切换运行 tab；第十一轮：参数浮层标题栏可拖动移动（偏移锚定并限制画布内，切换节点重置）；第十二轮：步骤节点支持内联重命名（`FlowNode.label` 持久化/回退命令名），画布竖栏新增锁定/解锁；第十三轮：ViewDock 四面板头部统一为 34px 标题 + Close 图标 + 分隔线；第十四轮：画布 More 菜单新增「交换鼠标键」并重排主/副键手势；第十五轮：步骤节点按运行状态描边（`RunVisualState`：Running accent / Success success / Error danger）；第十六轮：设置每个分组改为外层圆角卡片 + 卡内平铺行；第十七轮：参数浮层标题栏新增 Help 按钮打开帮助中心；第十八轮：命令面板标签支持整段 + 按空白拆分多词高亮；第十九轮：设置左侧目录改为 React 风格（176px、当前项 surface+border、非当前项 muted hover）；第二十轮：设置行改为 150px 标题列 + 描述 + 控件单行布局并加行间分隔线；第二十一轮：7 个布尔设置改为自定义 Switch 开关（`setting_switch`）；第二十二轮：语言/外观改为分段控件（`setting_segmented`）；第二十三轮：并发数/日志保留天数改为数字步进器（`setting_stepper`）；第二十四轮：设置新增「维护与数据」分组（清空执行历史/打开日志目录/清除最近文件，共 8 组）；第二十五轮：画布 More 菜单新增「整理画布」（`FlowState::tidy` 按管道顺序单行排列并记 undo）；第二十六轮：结果/预览表数值列自动右对齐（`render_table`）；第二十七轮：设置搜索非空时 Esc 先清搜索再关闭，标签关闭改为 Close 图标按钮；第二十八轮：设置搜索时无命中分组灰化（`matched_groups`）；第二十九轮：设置底部动作行上方增加分隔线；第三十轮：画布/步骤节点新增右键上下文菜单（无拖动右键；拖动仍连线/切刀），画布菜单含整理/适应/点数/锁定/交换鼠标键，节点菜单含重命名/副本/删除；第三十一轮：版本控制面板每项新增时间线圆点（最新 accent）；第三十二轮：数据概览字段卡片改为可点击折叠（`TabState.profile_expanded`）；第三十三轮：标签运行中药丸加入 9px Spinner 旋转指示；第三十四轮：数据概览新增字段搜索框（`profile_search`）；第三十五轮：概览搜索无匹配时显示空提示（`profile_no_match`）；第三十六轮：设置新增「AI」分组（服务商/默认模型/接口地址/显示名称，读写 `ai_config` 表，共 9 组）；第三十七轮：画布手势提示文案随锁定/交换鼠标键/框选工具动态切换；第三十八轮：设置新增「插件」分组（插件下载前缀 + 插件目录展示）；第三十九轮：设置分组重组为与 React 一致的 9 组（数据与画布 / 并发与日志合并原运行与日志组）；第四十轮：设置搜索框移至右列顶部（目录贯穿左列）；第四十一轮：运行入口右侧新增下拉菜单（运行当前标签页/运行并导出/取消当前运行）；第四十二轮：日志行双击/Enter 可复制整行为制表符文本；第四十三轮：设置「恢复默认」改为二次确认（danger 确认按钮）；第四十四轮：运行菜单新增「运行所有空闲标签页」（按并发上限排队）；第四十五轮：设置维护组「清空执行历史」「清除最近文件」改为二次确认；第四十六轮：回写 097 文档中滞后状态（8.1–8.5、9.3、10.7）；第四十七轮：命令面板打开时 CommandBar 增加 2px accent/12 外环；第四十八轮：未选中标签 hover 底色改为 accent/10；第四十九轮：运行中在画布顶边绘制 2px accent 运行进度轨；第五十轮：管道变量名改为 muted 底色 mono 胶囊样式；第四十九轮：运行中在画布顶边绘制 2px accent 运行进度轨；第五十轮：管道变量名改为 muted 底色 mono 胶囊样式；第五十一轮：设置打开时自动聚焦搜索框（快捷键录制中除外）；第五十二轮：进度轨按 Running accent / Success success / Error danger 着色；第五十三轮：结果表数据单元格字号统一 12.5px；第五十四轮：日志为空时禁用头部复制/清空/导出，并完成 app 71 + core 228 + check:index 全量校验；第五十五轮：多分支数据结构 `FlowState::branches`/`branch_commands_with_vars`、`BranchStatus`/`BranchRun`、`TabState.branches`/`active_branch`/`selected_branches`、分支顺序执行/取消/收尾汇总、结果区分支页签与运行菜单分支勾选，app 75 tests 通过；第五十六轮移除底部状态栏；第五十七轮标签条改为画布顶部悬浮（含关闭 X、简易模式顶部留白）；遗留按标签分组运行菜单/分支时间线等 P2 细项；第五十八轮滚轮区域隔离（画布交互区排除顶部 36px 标签条与底部停靠栏）；第五十九轮命令面板鼠标悬停高亮（滚动区手动指针命中 + 悬停优先合并）；第六十轮（2026-12-28）：完整功能迁移——AI 对话面板（`ai_parse.rs` 响应解析、会话覆盖层/分组/重命名/删除确认、时间线、复制/赞/踩与纠正、有 Key 发送/错误气泡/自动标题、命令写画布、打开设置）、设置 AI 与 API Key（服务商/模型/自定义提供商/Key 显隐与保存清除/令牌与余额外链）、设置插件清单/下载取消/更新/卸载确认模态与下载加速前缀、独立可拖拽执行历史对话框（`pipeline_snapshot_hash`/`version_id`/`OutputSummary`/搜索/展开五列+输出预览/旧记录回退）；修复设置自定义绝对模态被 CPUI 帧清理导致打开即消失、设置左侧目录误拉伸挤压右列、AI 会话覆盖层半透明透字；app 82 tests 通过 |

| `docs/design/098_cpui-ui-vs-main-alignment.md` | **CPUI 原生 UI 与 main（v0.8.10）二次对齐清单（2026-12-28）**：对照 main `b3ed213` 的 React UI 与 `crates/app`，列出 097 之后仍不一致的项（ViewDock 面板头部/版本/概览/变量内部、画布状态与手势图例、运行页签分支时间线、设置底部动作栏、运行菜单分组、标签完成/失败药丸、目标格式卡片等）。**批次 1 已实施**：ViewDock 删除「血缘」面板（与 main 移除 lineage 对齐）、拖拽条双击恢复 320 宽；画布左下状态改为「步数 │ 已保存/未保存 │ 相对时间」（`FlowState.dirty/last_saved_unix/mark_saved`，运行/保存脚本/导出工作流/保存版本时标记已保存），右下改为键帽手势图例并移除缩放读数；底部停靠栏「运行」页签改为分支时间线（RunPanel：序号/步骤链/状态/耗时/结果/重跑 + 未运行分支「运行剩余」或「取消执行」+ 头部运行/完成/失败计数），历史表移出（仍由日志头部「历史」打开对话框）；设置底部删除「关闭」按钮、恢复默认即时生效并显示 3s「已恢复默认」、文案改 `settings_live_note`。`cargo test --offline -p easycsv-app` 83 passed（原 85，删 2 条血缘单测）。**批次 2 已实施**：`dock_header` 统一 ViewDock 面板头部（36px 标题 + meta 行 + actions 槽）；数据概览面板改为行样式 + 完整度标尺 + 缺失计数 + 列序/缺失排序 + 展开 min/mean/max 或长度条详情 + 头部刷新/meta；版本控制面板改为头部「保存版本」打开 composer、meta（版本数 + 未保存提示）、搜索、空态/无匹配态、当前版本徽标（标签/行菜单/时间线/清空仍待做）；画布顶部运行进度轨运行中扫光、成功 2.5s 淡出、失败保持；结果元信息移入停靠栏头部 meta（分支徽标 + 步骤链 + 行×列 + 复制 CSV/Markdown 下拉），正文仅表格/错误卡，移除导出 CSV / 查看源按钮。**批次 3 已实施**：变量面板重写（空态、添加表单含名称校验与类型下拉、待填写/已就绪/仅引用三组、引用展开、默认值就地编辑、行菜单类型/复制/删除、声明、清除全部变量确认、底部汇总）；版本面板补标签（composer 输入、行内 `#标签`、搜索匹配、JSON 兼容）与「清除所有版本」确认；停靠栏结果页签按分支生成（`分支 01`，行数/前 N 行/失败计数 + 未读点，移除正文分支子页签）；标签完成/失败改为药丸；命令面板支持非连续子序列模糊高亮；复核设置滚动联动与目标格式卡片无需改动。**批次 4 已实施**：版本面板改为日志行（时间线圆点/元信息/标签/差异汇总/`…` 行菜单：编辑描述、编辑标签、恢复、删除），行展开 diff（对比基准下拉 + `+ − ~` 步骤与连线 + 无变化提示），内联编辑器（Enter/保存提交、Esc 取消，写回并持久化），`VersionEntry.parentId` 与底部「列表/时间线」切换嵌套缩进、底部清除全部；AI 竖栏图标改用 `Sparkle`；运行菜单改为 320px popover 按标签页分组（当前标签置顶、运行中/排队中/空闲、状态点 + 进度/失败/分支数 + 停止/分支/执行按钮、多分支选择子视图、底部并发提示 + `Ctrl R` 键帽，保留「运行并导出当前标签页」）。**批次 5 已实施**：版本恢复/删除改用 CPUI `alert_dialog` 二次确认（删除带版本名 + danger）、行内标签胶囊带 `×` 点击移除并持久化、对比基准改用可搜索 `combobox`；标题栏菜单触发按钮展开态高亮（`NativeApp.open_menu` 跟踪 File/Edit/Tools/Help/运行 popover，`menu_trigger` 展开 `accent/12` 底 + accent 文字）；Help「检查更新」自绘行显示新版本 success 绿点 + 版本号；最小化/最大化改为 46×36 自定义 hover 按钮。**批次 6 已实施**：C3 日志表标签页列改为自绘胶囊徽标（`TableRow::cell`，hover + tooltip），单击复制标签页名并弹 toast；C4 结果表正文 13px，复核 CPUI `ui.table` 表头固定（虚拟滚动体外）与双向按需滚动条。`cargo check` 无警告，`cargo test --offline -p easycsv-app` 83 passed，`pnpm check:index` 182 paths OK。 |

> 设计文档 001–015 已按「序号_主题」命名(见 `docs/design/` 目录),但尚未逐条登记于本表;016–046 已登记; 090–098 已登记.

---

## Rust 后端 (`src-tauri/src/`)

后端按职责拆分为 8 个模块:

| 文件 | 职责 |
|------|------|
| `main.rs` | 二进制入口,注册插件(opener/dialog/fs/shell/window_state/notification/http/prevent_default),系统托盘,窗口事件处理 |
| `lib.rs` | 模块声明 + `invoke_handler()` 函数(注册全部 63 个命令) |
| `config.rs` | `AppConfig` 类型、SQLite 持久化(app_config/ai_config 表)、AES-256-GCM 加密存储 API Key、per-provider API Key 管理、自定义 AI provider 配置(provider=custom 时存 name/base_url/models)、配置相关命令 |
| `xan.rs` | xan.exe 解压与查找、`check_xan_installed` 命令 |
| `pipeline.rs` | `PipelineCommand`/`ExecutionResult` 类型、`execute_xan_pipeline` 核心命令(`input_table` 参数 + 入口分派:全链 duckdb → `run_duckdb_chain` 单进程串联;首步 duckdb + 非 CSV → 原生 `SourceRef` 直读 `pipeline_seq`;否则非 CSV 先 `materialize_input_to_csv` + `TempFiles` RAII 清理)、`pipeline_seq`(`current_input` 为 `SourceRef`;**相邻 duckdb 步骤用 `COPY → tmp.parquet` 交接**,duckdb→xan 边界照旧 CSV)、`build_duckdb_args`(按 `next_is_duckdb` 分派)、`cancel_pipeline(run_id)` 取消**单次运行**(`RUN_FLAGS` 注册表 + `RunGuard`,design 028;每个 run 一个 `Arc<AtomicBool>`,替代已删除的全局 `set_pipeline_cancelled`) |
| `plugin_catalog.rs` | 插件清单(设计 023 / **090 共用更新源**):按 `config::update_source()` 选择 `catalog_urls_for(source)`(GitHub: releases + jsDelivr;Gitee: `gitee.com/tansen87/easy-csv-plugins/raw/main/catalog.json` 优先,GitHub/jsDelivr 兜底)+ minisign 验签(**支持多把公钥**,轮换不锁死老版本)、`parse_catalog` 形状校验(插件名/文件名白名单、sha256 格式、平台枚举)、12h 磁盘缓存(**记录 `source`,只复用同源缓存**)+ 离线回退标 `stale`、`generatedAt` 防回滚;`ALLOWED_HOSTS` 含 GitHub/jsDelivr/`gitee.com`/`raw.giteeusercontent.com`/`foruda.gitee.com`;`is_newer` 用 semver 判可更新;按 `PLATFORM_DIR` 选资产 |
| `plugin_install.rs` | 插件下载安装(设计 023 / **090 Gitee 插件源**):逐 URL 回退下载(边下边算 sha256、超过清单声明大小即中止)、size + sha256 双校验、`.staging/<name>.part` 同盘 `rename` 原子替换、Unix 置 0o755、写安装记录、`plugin://progress` 进度事件;`source == "gitee"` 时把 `github.com/tansen87/easy-csv-plugins/releases/download/...` 资产 URL 映射成同路径的 `gitee.com/tansen87/easy-csv-plugins/...` 先试、原 URL 兜底(`gitee_mirror_url`);同插件并发安装用进程内 claim 拦截 |
| `plugins.rs` | 外部 CLI 插件管理: `plugins` 表(plugins.db)持久化、`list_plugins`/`check_plugins` 命令、`command_executable` 按命令名解析可执行文件(插件命令走插件二进制,其余走 xan.exe)。`xan` 与 `pinyin`、`duckdb` 默认注册进插件表,列表按 xan 置顶排序。⚠️ **插件二进制不在仓库里**(`src-tauri/.gitignore` 的 `*.exe` 排除了它们,仓库内只有 `readme.md`),用户在 `<数据目录>/plugins/<平台>/` 手工放置(或装到 `PATH`)。解析顺序: 路径 → `plugins/` 目录(含 `.exe` 补全)→ `PATH`,**插件目录优先于 `PATH`**。插件目录: Windows/Linux 为 `<安装目录>/plugins/<平台>/`(安装目录恒为 `<用户选择路径>/EasyCsv`,AppImage 为 `.AppImage` 所在目录下的 `EasyCsv/`),macOS 为 `~/Library/Application Support/EasyCsv/plugins/<平台>/`。应用内下载见 `docs/design/023_plugin-repository-and-in-app-install.md` |
| `csv.rs` | `CsvData` 类型、`read_csv_file`(自动检测分隔符)/`profile_csv`/`diff_csv_files`/`convert_csv_encoding`/`separate_csv`/`probe_csv_file` 命令;`parse_csv_text`(设计 029)按 CSV 文本解析出 `headers`+`rows`,复用同一个 `csv` crate(引号/内嵌换行/`""` 转义都正确),并回传 `truncated`/`total_rows`,供图表分支取数(替代原先在 JS 里 `split("\n")` 的手写解析)。`read_csv_sync` 为 `pub(crate)`,被 `tabular.rs` 的 `read_tabular_file` 复用(024) |
| `tabular.rs` | 非 CSV 表格输入(024):`InputFormat`(`detect_input_format` 按扩展名判 parquet/duckdb/csv,未知一律 Csv)+ `SourceRef`(Csv/Parquet/Duckdb{path,table})+ SQL 转义(`quote_literal`/`quote_ident`/`path_literal`/`qualified_ident`)+ `list_duckdb_tables`(只读 ATTACH 列表)+ `read_tabular_file`(`TabularData` = CsvData 超集 + `format`/`source_table`;CSV 委托 `read_csv_sync`)+ `materialize_input_to_csv`(xan 只吃 CSV,`-separator` 对齐 default_delimiter)+ **`build_duckdb_chain_sql`**(全链 duckdb 单进程脚本:临时表 + 重定义 `input` 视图 + DROP,返回行号→步骤映射)+ `step_for_line`/`first_error_line`(错误归因)。所有 DuckDB 调用走 `plugins::resolve_plugin_executable("duckdb")` |
| `storage.rs` | 历史记录、最近文件、数据概况缓存、版本/血缘存储、窗口标题、开发者工具命令 |
| `ai.rs` | AI 对话代理: `call_ai` 命令,转发到 DeepSeek / Qwen / GLM |
| `ai_memory.rs` | AI 记忆持久化(SQLite): 对话历史、反馈记录、纠正规则的 CRUD + 清除 |
| `session.rs` | 会话快照持久化(SQLite): 标签页快照 + 选中标签的保存/恢复 |
| `build.rs` | Tauri 构建脚本,生成平台特定代码 |

### 排错手册 (`docs/QA/`)

| 文件 | 内容 |
|------|------|
| `docs/QA/borderless-window.md` | 无边框窗口(Windows)排错手册: 蓝线边框 / 阴影预留的透明带 / 启动闪原生标题栏 / 最大化压住任务栏 / 四角浅色线,五类症状的根因、修法与取舍,附像素探针验证手法 |

### 各模块职责详解

#### config.rs — 配置管理

| 内容 | 说明 |
|------|------|
| `AppConfig` 结构体 | `default_delimiter`, `no_headers`, `auto_detect_delimiter`(默认 `true`,打开文件时是否自动检测分隔符), `show_execution_notification`, `minimize_to_tray`, `double_click_fit_view`, `auto_check_update`(默认 `true`,启动后静默检查更新), `update_source`(默认 `"github"`,可选 `"gitee"`,**应用更新、插件清单与插件下载共用的唯一源**) |
| `load_config()` / `save_config()` | JSON 配置文件读写 |
| `get_resources_dir()` | 资源/数据根目录。**2026-09-27 修订:Windows/Linux 为「exe 所在目录」本身**,即 `EasyCsv.exe` 与 `data/` `plugins/` `templates/` `versions/` 平级 —— 前提是安装器强制安装目录为 `<用户选择路径>\EasyCsv`(`nsis/hooks.nsh`,AppImage 无安装器,用 `.AppImage` 所在目录下的 `EasyCsv/`);**macOS 例外**维持 `~/Library/Application Support/EasyCsv`(写进 `.app` 会破坏代码签名)。安装目录**不可写时回退**集中式 `%LOCALAPPDATA%\EasyCsv` / `~/.local/share/EasyCsv`,不再出现「装到 `Program Files` → `get_db()` 静默失败」。用 `data_local_dir()` 而非 `data_dir()` 是因为 Windows 上 Roaming 会同步 SQLite。结果用 `OnceLock` 记忆。所有 db 数据目录经它派生,插件目录经 `plugins::get_plugin_dir()` 派生。设计:`docs/design/022_github-auto-update-and-admin-free-install.md`(文首「修订」) |
| 数据目录布局与一次性迁移 | 数据目录 = exe 所在目录;**仅在还没有 `data/config.db` 时**才尝试迁移,来源优先级 = 集中式 `%LOCALAPPDATA%\EasyCsv`(有库、不是目标本身、无 `.moved-to-exe-dir` 标记)→ `<数据目录>\EasyCsv_resources` / `<数据目录上一级>\EasyCsv_resources`(0.4/0.5 的两处老位置,**只在无集中式目录时**才作数,否则会读进开发机 `target/<profile>/EasyCsv_resources` 的过期残留)。**复制而非移动**,源目录保留;成功后写 `.in-place-layout`,集中式目录写 `.moved-to-exe-dir`;失败则继续用旧位置、下次重试。判断「已有数据」只看 `data/config.db`(`get_db()` 会立即建库)。⚠️ 复制要跳过「包含目标的那一项」(`would_nest_into_itself()`),且只从源根取目录 —— 否则会递归进自己的输出或把 `EasyCsv.exe` 复制进数据目录 |
| `get/set_default_delimiter` | 默认分隔符配置命令(自动检测关闭时读取文件使用,也是检测失败时的兜底值) |
| `get/set_no_headers` | 无表头配置命令 |
| `get/set_auto_detect_delimiter` | 分隔符自动检测总开关(设置页与输入节点徽标共用同一个值) |
| `get/set_system_notification` | 系统通知配置命令 |
| `get/set_minimize_to_tray` | 最小化到托盘配置命令 |
| `get/set_max_concurrent_runs` | 同时执行的管道数上限(默认 4;落库前 clamp 1~16)。设计:`docs/design/028_multi-tab-concurrent-execution.md` §7.1 |
| `get_ai_config()` / `set_ai_config()` | AI 配置读写(provider、model、baseUrl、providerName、models) |
| `save_api_key()` / `load_api_key()` / `delete_api_key()` / `has_api_key()` | Per-provider API Key 加密存储(AES-256-GCM) |

#### xan.rs — xan 可执行文件管理

| 内容 | 说明 |
|------|------|
| `XAN_EXE_BYTES` | 编译时嵌入的 xan.exe 二进制 |
| `extract_xan_executable()` | 解压 xan.exe 到资源目录 |
| `find_xan_executable()` | 查找可用的 xan.exe |
| `check_xan_installed` | 检查命令 |

#### pipeline.rs — 管道执行(核心)

| 内容 | 说明 |
|------|------|
| `PipelineCommand` / `CommandParameter` | 管道步骤类型定义 |
| `ExecutionResult` | 执行结果类型 |
| `execute_xan_pipeline` | 核心函数: 构建 CLI 参数、单/多命令管道、进程管理、错误处理 |
| `set_pipeline_cancelled` | 设置全局取消标志(AtomicBool),执行中轮询并 kill 子进程 |
| `wait_with_cancel()` | 可取消的进程等待轮询(替代阻塞式 `wait_with_output`) |

#### csv.rs — CSV 操作

| 内容 | 说明 |
|------|------|
| `CsvData` | CSV 数据类型(headers + rows + `delimiter`/`delimiter_source`/`delimiter_confidence`/`columns`) |
| `read_csv_file` | 读取 CSV 文件,返回表头 + 前51行预览。`delimiter` 为 `null`/空串时**自动检测分隔符**(只采样 64 KiB),并回传 `delimiter`/`delimiter_source`/`delimiter_confidence`/`columns`,供输入节点展示与执行复用。设计:`docs/design/018_open-file-delimiter-detection.md` |
| `resolve_read_delimiter` / `read_csv_sync` | 内部分隔符决策(强制 → 检测 → 兜底)与可单测的同步读取体;检测复用 `read_head_sample` + `detect_delimiter_with_fallback`(与 `probe_csv_file` 同源) |
| `profile_csv` | 调用 `xan stats` 生成数据概况统计 |
| `diff_csv_files` | 双文件对比(共享内存 Table + 字符串驻留 + Myers diff,`spawn_blocking` 防阻塞) |
| `convert_csv_encoding` | 编码转换(auto/BOM 检测、UTF-8、GBK、GB18030、UTF-16 LE/BE、Latin-1,64KB 分块流式转码) |
| `separate_csv` | 将 CSV 拆分为 good/bad 两文件(共享 `flexible(true)` reader/writer 重新序列化,坏行不丢失;支持 expected_columns 覆盖 / skiprows / quoting / out_dir / streaming / no_headers)。`streaming=true` 走 `separate_stream` + `separate_csv_to_files` 的 `BufReader`/`BufWriter` 单趟常量内存实现(超大文件),默认 false 为整文件读入内存;`no_headers=true` 视为无表头文件:首行按普通数据行分类、两输出均不写表头行(默认 false,首行作为表头复制进两个输出) |
| `CsvProbe` / `DelimiterCandidate` | 文件探测结果(第一行列数、表头预览、实际分隔符、`source`: detected/forced/fallback、`confidence`、各候选得分) |
| `probe_csv_file` | 探测文件头部:只读 64 KiB,自动检测分隔符(`,` `;` `\t` `\|` `^`,表头权重 60 > 正文一致度 30)并返回第一行列数/表头预览;`delimiter=None` 检测、`Some` 强制;检测不出时用 `fallback_delimiter` 且 `confidence="none"` |

#### storage.rs — 持久化存储

| 内容 | 说明 |
|------|------|
| `save_recent_files` / `load_recent_files` | 最近文件列表 |
| `load_profile_cache` / `save_profile_cache` | 数据概况缓存(LRU 淘汰,上限50条) |
| `save_pipeline_versions` / `load_pipeline_versions` | 管道版本持久化 |
| `save_lineage_data` / `load_lineage_data` | 数据血缘持久化 |
| `save_execution_history` / `load_execution_history` / `clear_execution_history` | 执行历史持久化(SQLite `execution_history` 表,只存统计摘要,LRU 保留最近100条) |
| `file_exists` | 文件存在性检查 |
| `reveal_paths` | 在系统文件管理器中定位一个或多个路径(过滤已不存在的路径后交给 `tauri_plugin_opener::reveal_items_in_dir`;**需 capability `opener:default`**,缺失会静默失败并把路径当错误文案弹出) |
| `toggle_devtools` | 切换开发者工具 |
| `get_app_info` | 应用构建信息(版本 / Tauri 版本 / 平台 / 架构) |

#### session.rs — 会话持久化 (SQLite)

| 内容 | 说明 |
|------|------|
| `tab_snapshots` 表 | 标签页快照(tab_id, snapshot, updated_time),每次保存先清空再写入 |
| `session_meta` 表 | 会话元数据(selected_tab_id、panel_states 面板停靠状态) |
| `save_session` | 序列化全部标签页快照 + 选中标签 ID + 面板停靠状态 |
| `load_session` | 恢复标签页快照列表 + 选中标签 ID + 面板停靠状态 |

#### ai.rs — AI 对话代理

| 内容 | 说明 |
|------|------|
| `call_ai` | 核心命令,按 provider 路由到 DeepSeek/Qwen/GLM 或自定义 base URL |
| `call_deepseek` / `call_qwen` / `call_glm` | OpenAI 兼容 Chat Completions 调用(已统一为 `call_openai_compatible`,内置 provider 使用默认 URL,自定义 provider 使用请求中的 base_url) |

#### ai_memory.rs — AI 记忆持久化 (SQLite)

| 内容 | 说明 |
|------|------|
| `ai_conversations` 表 | 对话历史(session_id, role, content) |
| `ai_feedback` 表 | 反馈记录(user_query, ai_response, feedback_type, correction) |
| `ai_corrections` 表 | 纠正规则(pattern, wrong_command, correct_command) |
| `save_conversation` / `load_conversation_history` | 对话历史读写 |
| `save_feedback` | 保存用户反馈(自动清理旧数据,保留最近1000条) |
| `load_feedback_rules` | 从反馈中提取纠正规则 |
| `save_correction` | 保存纠正规则 |
| `clear_conversations` / `clear_feedback` / `clear_corrections` | 清除对应表全部数据 |

### Tauri 命令清单(前端可调用,共 63 个)

| 命令 | 模块 | 功能 |
|------|------|------|
| `read_csv_file` | csv | 读取 CSV 文件,返回表头 + 前51行预览;`delimiter` 为空时自动检测分隔符并回传来源/置信度/列数。设计:`docs/design/018_open-file-delimiter-detection.md` |
| `read_tabular_file` | tabular | 按 `TabularData`(`CsvData` 超集 + `format`/`source_table`)读取任意表格输入(024):CSV 委托 `read_csv_file` 同源逻辑;`.parquet`/`.duckdb` 经 DuckDB CLI `SELECT * … LIMIT` 有界预览,`.duckdb` 需传选中表。设计:`docs/design/024_parquet-duckdb-file-reading.md` |
| `list_duckdb_tables` | tabular | 列出 `.duckdb` 文件的用户表/视图(只读 `ATTACH` + information_schema),供打开时的选表对话框;0 张表报错、1 张自动选中、多张弹 `DuckdbTableDialog`。设计:`docs/design/024_parquet-duckdb-file-reading.md` |
| `execute_xan_pipeline` | pipeline | 执行多步骤 xan 管道(核心命令);`inputTable` 携带 `.duckdb` 输入选中的表。024 分派见 `pipeline.rs` 模块行 |
| `cancel_pipeline` | pipeline | **取消指定的那一次运行**(design 028):`RUN_FLAGS: HashMap<runId, Arc<AtomicBool>>` 注册表 + `RunGuard` RAII 注销,取消只作用于本 runId,不再误杀其它标签页。**取代了已删除的全局 `set_pipeline_cancelled`** |
| `profile_csv` | csv | 调用 `xan stats` 生成数据概况统计 |
| `diff_csv_files` | csv | 对比两个 CSV 文件(Myers diff,分页返回) |
| `convert_csv_encoding` | csv | 转换 CSV 文件编码(64KB 流式转码),返回输出路径/读写字节数/后端耗时 |
| `separate_csv` | 将 CSV 拆分为 good/bad 两文件(共享 `flexible(true)` reader/writer 重新序列化,坏行不丢失;后续连续坏行会连同前一合法行一并进 bad;支持 expected_columns 覆盖 / skiprows / quoting / out_dir / streaming / no_headers;核心为泛型 `separate_stream`,默认内存路径与 `streaming` 流式路径共用同一逻辑)。设计:`docs/design/016_separate-good-bad-rows.md` |
| `split_lines` | 按**原始行**把文本文件切成 `{stem}_part{N}{ext}`(N 从 1、保留输入扩展名;不解析 CSV、不涉及分隔符,`read_until(b'\n')` 字节保真 + 常量内存,可处理超大文件);返回 `SplitLinesResult`(output_dir/output_paths/file_count/lines_per_file/total_rows/header_written/elapsed_ms);`no_headers=true` 时首行按数据行、输出不写表头,默认首行作为表头复制进每一份。核心 `split_lines_stream`(泛型 writer 工厂)、`split_lines_to_files`、`split_part_path`/`split_lines_target`。设计:`docs/design/021_split-lines-by-line-count.md` |
| `scan_excel_sources` | excel_merge | 扫描来源(文件/目录混选、递归可选、扩展名过滤): 列出工作簿 + 各自 sheet 名(`from --list-sheets`)+ sheet 名并集 + warnings;只扫描不转换 |
| `merge_excel_sources` | excel_merge | Excel 多文件合并(设计 025): 逐 sheet `xan from` 转临时 CSV(需要来源列时用 csv crate 自建首列,绕开 `--source-column` 在 `-U` 下静默消失)→ 写前预检(`plan_alignment` + `union_summary`)→ `cat rows [-U\|-I] --paths` 流式拼接 → `to xlsx`/`fmt` 原子落盘;单线程,峰值内存 = max(单个 sheet) |
| `read_excel_header` | excel_merge | 取某工作簿某 sheet 的表头行(对话框列名按需展开用);`sheet_to_csv` + 首行解析,空 sheet 返回空数组 |
| `probe_csv_file` | csv | 探测文件头部(64 KiB):自动检测分隔符 + 返回第一行列数与表头预览,供拆分对话框显示文件信息。设计:`docs/design/017_separate-dialog-ux.md` |
| `parse_csv_text` | csv | 把 CSV **文本**解析为 `headers`+`rows`(设计 029 §3.1):`flexible(true)`、`has_headers` 可选(无表头时合成 `column_N`)、上限 `CHART_MAX_ROWS=50000` 并回传 `truncated`/`total_rows`。图表分支用它替代前端手写 `split`,使图表与预览表同源 |
| `load_profile_cache` / `save_profile_cache` | storage | 数据概况缓存(基于文件 mtime,LRU 淘汰,上限50条) |
| `check_xan_installed` | xan | 检查 xan.exe 是否已解压 |
| `get/set_default_delimiter` | config | 读写默认分隔符配置(检测关闭时使用 / 检测失败时兜底) |
| `get/set_no_headers` | config | 读写无表头配置 |
| `get/set_auto_detect_delimiter` | config | 读写分隔符自动检测总开关。设计:`docs/design/018_open-file-delimiter-detection.md` |
| `get/set_system_notification` | config | 读写系统通知配置 |
| `get/set_minimize_to_tray` | config | 读写最小化到托盘配置 |
| `get/set_ai_config` | config | 读写 AI 配置(provider/model/baseUrl/providerName/models) |
| `save/load/delete/has_api_key` | config | Per-provider API Key 加密存储(AES-256-GCM) |
| `save_session` / `load_session` | session | 会话快照保存/恢复(标签页 + 选中标签 + 面板停靠状态 panel_states) |
| `call_ai` | ai | 调用 AI 大模型代理(DeepSeek/Qwen/GLM) |
| `save_conversation` | ai_memory | 保存对话历史 |
| `load_conversation_history` | ai_memory | 加载对话历史 |
| `save_feedback` | ai_memory | 保存用户反馈 |
| `load_feedback_rules` | ai_memory | 加载纠正规则 |
| `save_correction` | ai_memory | 保存纠正规则 |
| `clear_conversations` | ai_memory | 清除全部对话历史 |
| `clear_feedback` | ai_memory | 清除全部反馈记录 |
| `clear_corrections` | ai_memory | 清除全部纠正规则 |
| `save_recent_files` / `load_recent_files` | storage | 最近文件列表持久化 |
| `save_pipeline_versions` / `load_pipeline_versions` | storage | 管道版本持久化 |
| `save_lineage_data` / `load_lineage_data` | storage | 数据血缘持久化 |
| `save_execution_history` / `load_execution_history` / `clear_execution_history` | storage | 执行历史持久化(SQLite,只存摘要,LRU 100条) |
| `file_exists` | storage | 检查文件是否存在 |
| `reveal_paths` | storage | 在系统文件管理器中定位路径(拆分结果「打开路径」按钮用) |
| `toggle_devtools` | storage | 切换开发者工具面板 |
| `get_app_info` | storage | 应用构建信息(版本 / Tauri 版本 / 平台 / 架构) |
| `plugins::list_plugins` | plugins | 列出已注册的 CLI 插件 |
| `plugins::check_plugins` | plugins | 检查插件可执行文件是否可用(PATH + 读取 `--version`);版本参数现取自缓存清单(新增插件无需改代码) |
| `plugin_catalog::get_plugin_catalog` | plugin_catalog | 取插件清单:按 `update_source` 选源(GitHub 双源 / Gitee raw 优先)→ 验签 → 12h 同源缓存 → 离线回退旧缓存 → 拒绝回滚;返回各插件在本平台的可用性/大小/已装版本/可更新状态。设计:`docs/design/023_plugin-repository-and-in-app-install.md`、`docs/design/090_gitee-update-source.md` |
| `plugin_install::install_plugin` | plugin_install | 下载插件并原子落盘到 `<数据目录>/plugins/<平台>/`:逐 URL 回退(Gitee 源先试 Gitee release 映射 URL 再试目录原 URL)、边下边算 sha256、size+sha256 双校验通过才 rename;进度走 `plugin://progress` 事件 |
| `plugin_install::uninstall_plugin` | plugin_install | 删除本应用安装的插件二进制(解析到 PATH 或手工放置的会拒绝删除并说明原因) |
| `get_install_form` | update | 返回运行形态(`InstallForm`)与 `can_self_update`:按 `current_exe()` 路径与 `APPIMAGE` 环境变量判定,用于对 deb / `/Applications` 下的安装**禁用一键更新**。设计:`docs/design/022_github-auto-update-and-admin-free-install.md` |
| `check_gitee_update` | update | Gitee 更新源(设计 090):取 `tansen87/easy-csv` 的 releases(公开 API,无令牌),按 semver 选最高版本与当前版本比较,按平台挑选安装包附件,返回 `GiteeUpdateInfo`(camelCase) |
| `install_gitee_update` | update | 下载 Gitee 发行版附件到 `<temp>/EasyCsv/updates/`(进度走 `gitee-update-progress`),仅 Windows 以 `/P /UPDATE` 启动 NSIS 安装器并退出进程;校验 URL 必须在 `gitee.com` / `*.gitee.com`、文件名为 `.exe`/`.msi` |
| `get/set_auto_check_update` | config | 启动后静默检查更新的总开关(默认开;只提示,不自动安装)。设计:`docs/design/022_github-auto-update-and-admin-free-install.md` |
| `get/set_update_source` | config | 唯一源设置(`update_source`,`"github"` 默认 / `"gitee"`,只接受这两个值):应用更新、插件清单与插件下载都读它(`config::update_source()`)。设计:`docs/design/090_gitee-update-source.md` |
| `get/set_max_concurrent_runs` | config | 同时执行的管道数上限(`max_concurrent_runs`,默认 4,落库前 clamp 1~16),超出排队。设计:`docs/design/028_multi-tab-concurrent-execution.md` §7.1 |

---

## 测试基础设施

项目使用 **vitest 4.x** + **jsdom** + **@testing-library/jest-dom** 进行前端单元测试。

| 文件 | 职责 |
|------|------|
| `vitest.config.ts` | vitest 配置: jsdom 环境、`@/` 别名、`src/test/setup.ts` 作为 setup、**`test.env` 钉住 `NODE_ENV=test`**(见下方「React.act 陷阱」) |
| `src/test/setup.ts` | Mock 全局 API: `@tauri-apps/api/core` (invoke)、`@tauri-apps/plugin-dialog`、`@tauri-apps/plugin-fs`、localStorage、matchMedia、scrollIntoView、**`ResizeObserver` 桩**(jsdom 没有,图表面板等挂载时要用);开头有**守卫**:React 若解析到 production 构建(无 `React.act`)立即抛出可执行报错 |

运行测试: `pnpm test`

### ⚠️ React.act 陷阱(2026-10-01 已修复)

**症状**:大量渲染类用例同时失败,统一报 `TypeError: React.act is not a function`。

**根因**:`@testing-library/react` 依赖 `React.act`,而它**只存在于 React 的开发构建**。当 shell/profile 已导出 `NODE_ENV=production` 时,React 解析到 production 构建,`React.act` 为 `undefined` → 每个基于 `render()` 的用例都炸。

**修复**:`vitest.config.ts` 的 `test.env` 声明 `NODE_ENV: "test"`,使 `pnpm test` 在任何 shell 下行为一致;`src/test/setup.ts` 另加守卫,把同类回归变成一条可执行的报错,而不是几百条相同的失败。

**排查命令**(确认是否被该问题影响):

```bash
NODE_ENV=production node -e "console.log(typeof require('react').act)"  # undefined = 命中该陷阱
NODE_ENV=test       node -e "console.log(typeof require('react').act)"  # function  = 正常
```

**注意**:CI workflow 未设 `NODE_ENV`,本身不受影响;该问题只在**本地 shell 已导出 `NODE_ENV=production`** 时出现(此前记录为 84 个用例失败,修复前已扩大到 205 个)。

### 测试文件 (`src/__tests__/`)

| 文件 | 职责 | 测试数 |
|------|------|--------|
| `commands.test.ts` | **核心测试**: 覆盖全部 59 个 xan 命令的参数构建正确性(命令名、参数名、值、isPositional、默认值) | ~76 |
| `invoke.test.ts` | App.tsx 中所有 invoke 调用模式验证(read_csv_file、read_tabular_file、配置读写、历史记录、错误处理、历史重建) | ~21 |
| `BatchFilterHooks.test.ts` | Batch Filter 执行逻辑: 文件名清理、正则构建、文本/数值筛选 invoke 形状、频率提取、多值批处理 | ~31 |
| `BatchConvertHooks.test.ts` | 批量格式转换: globToRegex、getBaseName、getOutputDir、CSV↔XLSX↔JSON 转换 invoke 模式 | ~37 |
| `CommandPalette.test.tsx` | 命令面板: 分组渲染、过滤、相关度排序(前缀 > 子串、整词优先、命令优先于文件)、拼音首字母、命中高亮、键盘导航与回环、IME 组字不执行、悬停/键盘所有权、空态文案、Esc/点击关闭 | 18 |
| `PaletteScore.test.ts` | 命令面板的纯排序层(`modules/logs/lib/scoreItem.ts`): 五档分数、描述/关键词/快捷键命中、描述多处命中区间、拼音首字母只在纯字母查询上生效、空查询保序且丢弃 disabled、同分命令优先于文件 | 10 |
| `CsvEncodingDialog.test.tsx` | 编码转换对话框: 编码选择、invoke 形状、结果摘要 | ~5 |
| `CsvDiffDialog.test.tsx` | 对比差异是工作区视图(设计 085): 位于菜单栏下沿(`top-9`)、停在 floating 层、无 `aria-modal` 与遮罩;空状态即设置面(标题 + 两个文件槽 + 开始对比, 无常驻工具栏);对比后顶部收成一行摘要(文件名 + 计数)且表格紧跟;`重设` 打开浮层, `Esc` 先关浮层再关视图;点浮层外关闭;菜单开着时 `Esc` 不关视图 | 7 |
| `HelpDialog.test.tsx` | 帮助对话框搜索与打开 | ~2 |
| `HelpMarkdown.test.tsx` | 自定义 Markdown 渲染器 | ~3 |
| `layout.test.ts` | 连线布局工具: `resolveHandles` 四方向选择、`handleAnchor`/`getEdgeEndpoints`、`pickStartHandle`、`buildConnectPreviewPath`(贝塞尔预览)、`transformBezierPath` | ~27 |
| `useTabsDelimiter.test.ts` | 打开文件的分隔符解析(设计 018)+ 表格格式分派(设计 024): 018 的自动检测开关/模式重读/一次性覆盖/非 CSV 不读;024 的 parquet 无分隔符簿记、非 CSV 不随分隔符重读、duckdb 单表自动选/非 main schema 限定名/多表回调/取消打开/空库报错/**打开失败经 `onOpenError` 可见**(缺插件、parquet 读取失败;用户取消不算错误) | 15 |
| `fileFormat.test.ts` | `detectTabularFormat` 扩展名识别(大小写、`.db` 别名、未知 → null)、`isCsvFile`、`duckdbTableName`(设计 024) | 6 |
| `delimiterMode.test.ts` | 分隔符单一状态的换算(设计 018 §3.9): 设置 ⇄ 界面值、六种模式往返一致(锁住设置页与输入节点不漂移) | 6 |
| `SettingsDelimiterControl.test.tsx` | 设置页分隔符控件(设计 018 §3.9): auto/锁定两种显示、6 个选项与顺序、选择回调、「恢复默认」复位为 auto | 6 |
| `quickCommandParams.test.ts` | 右键快速操作的参数构建(设计 031): 11 类草稿 → 命令/参数/别名;筛选文本与数值、正则转义、strip 控制字符、replace 正则字面量、split 多索引、pivot 的 agg/groupby/pivot 分派、window 表达式、无效输入返回 null | 17 |
| `quickPosition.test.ts` | 浮窗锚点定位(设计 031): 原位、右溢出左翻、下溢出上翻、右下角双向翻转、负值夹取、自定义边距 | 6 |
| `QuickActionDialog.test.tsx` | 快速操作浮窗(设计 031): 非模态无遮罩、右键坐标定位、Apply 回调、无列时禁用、高级参数交接、Esc/外点关闭、点内部不关闭、筛选浮窗高度与滚动容器、透视列/行列表使用 ScrollArea、筛选文本/数值切换、编辑模式回填草稿并显示更新 | 11 |
| `csv.test.ts` | CSV 工具函数: 引号/逗号/换行、行数截断、空白输入 | 5 |
| `versionDiff.test.ts` | 版本差异计算 |  |
| `chartReadability.test.ts` | 图表可读性纯函数(设计 029): `parseNumericCell` 区分「缺失」与真 0、千分位解析、`processChartDataWithIssues` 三类 issue(列不存在/无数据/无可用数值)、null 不归零、`defaultSortFor` 与三态排序、饼图重复类目聚合、`colorForIndex` 颜色稳定、`formatNumber` 各模式与 em dash | 20 |
| `ChartPanelRender.test.tsx` | 图表面板渲染(设计 029): 单系列也出 Y 轴图例、图表类型显示中文而非 `heatmap` 原始 id、缺列渲染错误卡并列出可用列、数据表视图入口、跳行/截断提示、词云字号说明、热力图色阶图例与整数单元格;数据表用 `ScrollArea`(断言 Radix viewport + 两向 `overflow:scroll` + sticky 表头);**「actually draws a chart」用例组** —— 5 种 recharts 图各断言 `.recharts-surface`/`.recharts-wrapper` 存在,专防「图例在、图没了」这类回归(见 029 修复记录);**「图例单行滚动 + 分类筛选」用例组**(多分类图例不折行、`筛选 n/m` 计数、取消全选→提示并保留筛选入口、全选→恢复、复选框与图例同步);另含 `ChartLegend`/`ChartTooltip` 单测 | 27 |
| `SampleFileChart.test.tsx` | 内置示例文件端到端(设计 029): 以 `crates/core/samples/easy-csv-sample-sales.csv`(经 Vite `?raw` 导入)驱动真实塑形 + 渲染,断言中文表头(`日期,地区,品类,金额,数量`)、219 行、`地区 vs 金额` 成单系列且 `droppedRows=4`(该文件 4 行金额为空)、渲染出 `.recharts-wrapper`/`.recharts-surface` 且有柱体、7 种图不崩;即用户报障「x=地区/y=金额 无图像」的回归防线 | 4 |
| `executionHistory.test.ts` | 执行历史持久化 |  |
| `panelDock.test.ts` | 面板停靠状态 |  |
| `params.test.ts` | 参数构造工具 |  |
| `separateHistory.test.ts` | 拆分结果 localStorage |  |
| `SeparateCSVDialog.test.tsx` | 拆分好/坏行对话框(设计 016/017): 流式/无表头选项、探测、上次结果、打开路径 |  |
| `splitLinesHistory.test.ts` | 按行拆分结果 localStorage(设计 021): 往返、坏 JSON / 缺选项字段 / 类型不符、超长跳过、清除 | 6 |
| `SplitLinesDialog.test.tsx` | 按行拆分对话框(设计 021): 行数/无表头/输出目录选项、校验拦截、上次记录回填与展示、打开路径、目录失效 | 9 |
| `excelMergeHistory.test.ts` | Excel 合并结果 localStorage(设计 025): 往返、坏 JSON / 缺选项字段 / 类型不符 / 未知枚举值 / 摘要结构错误、超长跳过、清除 | 9 |
| `MergeExcelDialog.test.tsx` | Excel 合并对话框(设计 025): 默认 payload(union/first/无 sheetIndex)、三模式互斥与按需渲染、名称留空拦截、扫描预览且不预取列名、按需展开、严格报错透传、并集加宽提示、xlsx 单 sheet 提示、打开路径、输出失效 | 12 |
| `UpdateDialog.test.tsx` | 更新对话框: 发布时间只显示 `YYYY-MM-DD`、进度条落在标题栏(不在可滚动正文里)、字节数展示、未安装时无进度、安装中 Esc 与遮罩点击均不关闭 | 7 |
| `ExecuteMenu.test.tsx` | 「执行」标签页菜单(设计 028 §5.6 / §9.2 T9+T10): 两种状态下按钮 DOM 结构一致(不加图标,只有 `data-busy`)、当前标签页置顶 + 其后紧跟小横线、切换当前标签页后重排、运行中的行只有「取消」+ 分支进度且点行仅切换、排队中的行同理、空闲行点整行 = `onRunTab`、`待确认` 行不给执行入口;另含**检查更新期间「帮助」按钮的进行中反馈**(设计 022 §5.4:`data-checking` + `.update-busy`、**检查中仍可点击且不置灰**、菜单三行入口仍在(查看示例 + 帮助中心 + 检查更新)、空闲时不带该标记、且不占用执行按钮的 `data-busy`),以及**工具栏「设置」入口**(图标化 + `aria-label`、位于右侧按钮组末尾即 AI 右侧、点击调 `onShowSettings`、**对话框打开期间高亮 + 与三个面板开关完全相同的小横线**、关闭时不渲染横线、`aria-expanded`) | 19 |
| `ExecutionConcurrency.test.tsx` | 并发上限(设计 028 §7.1,上限 4): 第 5 个标签页进入 `queued` 而不是起第 5 条进程链、`runPipeline` 只被调 4 次;`queued` 也算「占用中」;取消排队中的 run 直接从队列摘除、不起后端进程(mock `runPipeline` 永不 settle) | 2 |
| `LogPanel.test.tsx` | 日志按标签页(设计 028 §5.4): 每行带标签页徽标、默认全部可见、「仅当前标签页」只留该标签页的行(无标签的 app 级日志一并隐藏)、切回「全部」恢复、未选标签页时不过滤 | 2 |
| `SettingsConcurrencyControl.test.tsx` | 设置页并发上限(设计 028 §7.1): 回显存储值(含 min/max)、编辑后上报新值、越界输入就地 clamp(99→16、0→1) | 3 |
| `SettingsUpdateSourceControl.test.tsx` | 设置页更新源(设计 090): 更新源分段器回显选中态、选 Gitee / 切回 GitHub 上报、全页只有一个源 switch(无 `plugin-source` / `gitee-token` 行)、搜索 `gitee` / `插件源` / `插件` 都命中 `update-source` | 5 |
| `updateSource.test.ts` | 更新源服务分支(设计 090): 未设置默认 GitHub、读取 Gitee、Gitee 检查走 `check_gitee_update` 不调插件并映射 `giteeDownload`、GitHub 仍走插件;Gitee 安装先 `listen("gitee-update-progress")` 再 `install_gitee_update({ url, fileName })` 并清理监听、后端拒绝文案原样抛出 | 6 |
| `settingsSearch.test.ts` | 设置搜索纯函数(设计 030 §4.3): 分词与大小写、命中标题 / 描述 / `keywords` 别名(如 `dark` → 主题)、**逐词 AND(跨行的两词不相加)**、分组名命中则整组保留、无行的摘要组(插件)靠分组名可搜、空查询原样返回、顺序不变、零命中;`highlightSegments` 多段命中 / 重叠区间合并 / 正则元字符按字面 / 空串 | 19 |
| `SettingsRow.test.tsx` | 一行 = 一项设置(设计 030 §4.2): `id` / `data-settings-row` / `tabIndex`、点行触发委托、**点控件不重复触发**(开关不被切两次)、无委托时没有 `cursor-pointer`、命中子串包 `<mark>` | 7 |
| `SettingsNav.test.tsx` | 设置目录(设计 030 §4.4): 每分组一条、只有当前项带 `aria-current`、点击上报 id、不匹配项**降灰但保留**、文本里**不含任何数字**(旧有的底部提示行已按反馈删除)、`↑↓`/`Home`/`End` 移动焦点 | 5 |
| `PluginSection.test.tsx` | 插件组(设计 030 §4.1 / §11.11): 标题摘要(计数 `2/3`、打开插件目录调 `reveal_paths`、获取最新版本以 `refresh: true` 重取清单)+ 行: 每个目录条目一行并显示状态、点「下载」调 `install_plugin`、「更新」只在后端说 `update_available` 时出现、卸载入口只给 `source: "registry"` 的二进制、下载前缀行存在 | 7 |
| `SettingsDialog.test.tsx` | 设置弹窗(设计 030): **两条契约测试**(每个定义的行都渲染 / 目录组数与内容标题一一对应)、按标题与 `keywords` 别名过滤且保留分组标题、空状态、`Esc` 先清空搜索再关闭、`/` 聚焦搜索、目录点击滚动并聚焦组标题、底部「恢复默认」(六个值)与**无手动保存按钮 + 自动保存说明**(设计 091)、关闭时不渲染;设计 083 的快捷键组: 一行一个键帽(12 行,`Mod` 显示为平台键)、录制新组合、冲突拒绑并提示、裸键拒绑、`Esc` 取消、仅在改过时出现「全部恢复默认」。mock 掉 `@/modules/plugins` | 18 |
| `shortcuts.test.ts` | 快捷键注册表纯函数(设计 083): `comboFromEvent`(Ctrl/⌘ → `Mod`、字母大写、组合修饰键)、单按修饰键返回 null、`isUsableCombo`(裸键/仅 Shift 拒绝,`Mod`/`Alt`/`F5` 接受)、`comboMatches` 修饰键精确匹配、`comboTokens`(Mod 走平台符号、`ArrowUp` → `↑`)、`mergeShortcuts`(未知 id 丢弃、缺失回默认、坏值忽略)、`conflictingAction`(排除自身)、`shortcutsDiffer` | 8 |
| `simpleStepDescription.test.ts` | 简易模式步骤摘要(设计 089): 数值 filter 表达式、search 的空值/等值、sort 方向、dedup 全列、groupby、map 表达式反推 replace/date/text/number、slice/top、未知命令回落 alias | 8 |
| `SimpleWorkspace.test.tsx` | 简易模式工作区(设计 089): 文件头、短动词 + 参数、打开文件的输入预览、`运行并导出` 启用/禁用、导出对话框格式/分隔符(仅 CSV)/自动生成的保存路径(源文件同目录 + `_easycsv_` + 时间戳)、`buildExportPath` 的路径拼接与扩展名切换、页脚添加步骤列出 15 个操作并回调 quick、点行编辑、行尾删除、空状态显示输入预览 | 8 |
| `saveIntermediateExport.test.ts` | 简易运行并导出(设计 089): CSV 使用所选分隔符与输入路径且不调用系统保存框, XLSX 写临时 CSV 调用 `csv_to_xlsx` 后复制到目标路径并清理临时文件 | 2 |
| `simpleEdges.test.ts` | 简易模式自动连线(设计 089): 步骤按数组顺序接成单链(首步接输入表)、运行只有 1 条分支、完整链/前缀判定, 高级分支图不被误判为简单前缀 | 4 |
| `simpleDraft.test.ts` | 简易模式编辑回填(设计 089): search/filter/sort/groupby 步骤反推引导草稿, 正则/多值/数值比较保留, 反推草稿可再经 buildQuickCommand 还原 | 4 |
| `viewMode.test.ts` | 简易/高级偏好(设计 089): 默认 advanced、切换 simple 落 localStorage、启动读取已存偏好 | 3 |

> 全量以 `pnpm test` 为准(当前 87 个文件 / 967 例)。`check:index`(`pnpm check:index`)会校验本文件登记的路径真实存在。

---

## React 前端 (`src/`)

> **019 重构后**目录按「业务模块 `modules/` / 通用件 `components/`」分层;业务代码进 `src/modules/<功能域>/`,零业务语义的基础件留在 `src/components/ui/`,跨域共享类型放 `src/types/`。
> 行数标注已移除(易漂移,见 019 §4.4);**结构快照:2026-09-20**。验证命令:`pnpm typecheck` / `pnpm lint` / `pnpm test`。

### 业务模块总览 (`modules/`)

| 目录 | 职责 |
|------|------|
| `modules/pipeline/` | 管道画布域: `FlowPanel`、`nodes/`、`overlays/`、`hooks/`、`lib/`(布局/切割几何)、`panels/`(版本控制/血缘) |
| `modules/simple-mode/` | 简易模式(设计 089): `SimpleWorkspace`(两栏工作单 + 输入预览 + 状态条)、`SimpleAddStepMenu`(15 操作可滚动下拉框)、`SimpleExportDialog`(运行并导出: CSV/Excel、仅 CSV 显示分隔符、自动生成的保存位置只读展示)、`SimpleTable`(账页表)、`lib/describeStep.ts`(命令+参数→短动词与摘要)、`lib/simpleOperations.ts`(操作→quick/command)、`lib/simpleEdges.ts`(单链连边/前缀判定)、`lib/draftFromStep.ts`(旧步骤→引导草稿)、`lib/simpleExport.ts`(导出请求类型 + `buildExportPath` 自动保存路径) |
| `modules/data-preview/` | 数据查看域: `HomeView`(主工作区)、`EmptyState`(空白页,设计 032)、`DataProfilePanel` + `DataProfileRow` + `profileStats.ts`(数据概览,设计 042)、`charts/ChartPanel` |
| `modules/dialogs/` | 对话框域,四分: `command/`(统一命令入口 + 61 个表单)、`quick/`(右键引导式浮窗 + 11 个表单,设计 031)、`file/`、`app/`、`common/` |
| `modules/ai/` | AI 助手面板 |
| `modules/variables/` | 变量管理面板 |
| `modules/logs/` | 日志面板、命令列表、全局命令面板 |
| `modules/plugins/` | 插件管理域(设计 023;**2026-10-11 起设置页改用 `components/setting/PluginSection*`,本目录里旧的列表 UI 已删除**): `PluginSetupDialog`(启动引导缺 xan)、`DownloadPrefixSetting`(已改成一行的下载前缀设置) |

### 入口与全局

| 文件 | 职责 |
|------|------|
| `main.tsx` | 应用入口,包裹 ThemeProvider 和 LanguageProvider |
| `App.tsx` | **根组件**,管理所有状态: 标签页、管道、撤销/重做、日志、配置、历史记录、更新检查、拖拽打开、数据概况、历史记录上限、AI 面板、版本控制、数据血缘、会话恢复、命令面板、CSV 对比/编码转换 |
| `index.css` | 全局 CSS,定义亮色/暗色主题变量、动画关键帧 |

### 数据与类型 (`data/` · `types/` · `utils/`)

| 文件 | 职责 |
|------|------|
| `data/commands/index.ts` | **聚合出口** `xanCommands`(61 个命令)+ `commandCategories`;13 个分类文件(`explore`/`searchFilter`/`sortDedup`/`aggregate`/`combine`/`transform`/`format`/`transposePivot`/`partition`/`generate`/`scripting`/`custom`/`plugins`)按 019 §4.5 拆出,`commands.test.ts` 经此出口覆盖全部命令 |
| `data/functions.ts` | xan 表达式函数定义(200+),含分类、关键字、运算符,供表达式编辑器补全和高亮使用 |
| `types/xan.ts` | 核心类型: `XanCommand`, `XanParameter`, `PipelineStep`, `PipelineEdge`, `LogEntry`, `PipelineTab`, `PipelineVersion`, `DelimiterSource`, `DelimiterMode`, `CsvReadResult`, `ChartType`, `ChartConfig`, **`BatchFilterConfig` 及其运算符类型**(019 §1.7 从被删的 BatchFilterDialog 迁入) |
| `types/dialog.ts` | **对话框共享类型**(019 §3.2 下沉,解除 `CommandDialog` ⇄ `commands/` 循环依赖): `CommandDialogType`(61 个命令联合类型)、`CommandDialogState`、`CommandFormProps`、`COMMAND_LABELS`;以及画布入口上下文 `CommandEntryContext` 与 `TextTransformKind`/`NumberTransformKind`/`SliceKind`/`PadKind`/`MapScaffold` |
| `generated/help-docs.ts` | 自动生成的命令帮助文档(中英文),由 `scripts/generate-help-docs.js` 生成,**禁止手改** |
| `utils/delimiterMode.ts` | 分隔符单一状态的两个换算: `delimiterModeFromSettings(autoDetect, delimiter)`(设置 → 界面值)与 `settingsPatchForMode(mode)`(界面值 → 要落库的设置) |
| `utils/fileFormat.ts` | 表格输入格式的唯一真相(024): `detectTabularFormat`(csv/parquet/duckdb,未知 → null)、`isCsvFile`、`duckdbTableName`(非 main schema 补限定名)、`listDuckdbTables`(invoke `list_duckdb_tables`) |
| `utils/session.ts` | 会话快照序列化: `stripStepCommand`/`reconstructStep`/`serializeTabSnapshot`/`deserializeTabSnapshot` |
| `utils/format.ts` | `formatDateTime` / `formatElapsed` / `formatBytes`(后两者由 020、022 从业务文件上提复用) |
| `utils/cssColor.ts` | 把主题色变成字面色(设计 087): `resolveCssColor(value, fallback)` 用 canvas 2D 解析任意 CSS 颜色(oklch / `color-mix` / `var()`)成 sRGB 字符串,`resolveThemeColor("--brand")` 先读 `:root` 上的自定义属性再解析。用途只有两个 —— `<input type="color">` 只吃 `#rrggbb`,导出的 SVG 只认字面色 |
| `utils/lineageSchema.ts` | 聚合表达式的保守解析(设计 045): `parseAggregations`(`sum(col("金额")) as 金额合计` → 别名 + 函数 + 参数,**拿不到别名就返回空数组**,调用方退回旧行为)、`pickSourceColumn`(参数里第一个真实存在的输入列)、`aggregationColumns`(groupby / agg 的输出列,带来源与表达式) |
| `utils/settingsSearch.ts` | **设置搜索的纯函数**(设计 030 §4.3): `parseQuery` / `filterSettings`(空查询原样返回、逐词 AND、跨分组过滤并丢弃零命中分组、命中分组名则整组保留)/ `countMatches` / `highlightSegments`(按字面匹配,正则元字符不当模式;重叠区间合并) |
| `utils/pinyinInitials.ts` | **自动生成,禁止手改**(`scripts/gen-pinyin-initials.mjs`): 711 个汉字的拼音首字母,写成两张并行字符串 + 首次调用时构一次 Map;`pinyinInitials(text)` 只取汉字、其余字符丢弃,查不到的字跳过(只会少匹配不会错匹配)。命令面板用它匹配中文标签页 / 文件名 |
| `utils/params.ts` · `utils/platform.ts` · `utils/separateHistory.ts` · `utils/executionHistory.ts` · `utils/versionDiff.ts` · `utils/panelDock.ts` · `utils/csv.ts` · `utils/batchFilterValues.ts` | 其余纯函数工具(参数构造、平台判断、拆分结果/执行历史持久化、版本差异、面板停靠、CSV 工具;`batchFilterValues.ts` = 解析 `xan frequency` 的 `field,value,count` 表:按表头嗅探输出分隔符 + 引号感知拆行,供 Batch Filter「从列取值」用) |

### 服务层 (`services/`)

**`services/update/index.ts`** — 自动更新(设计 `docs/design/022_github-auto-update-and-admin-free-install.md`、`docs/design/090_gitee-update-source.md`)。唯一直接 import `@tauri-apps/plugin-updater` / `plugin-process` 的地方:

| 导出 | 职责 |
|------|------|
| `getUpdateSource()` | 调 `get_update_source`,返回 `"github"` / `"gitee"`(未设置按 GitHub) |
| `checkForUpdate()` | 按更新源分流:Gitee 调 `check_gitee_update`(返回 `giteeDownload`,无插件句柄);GitHub 调官方 `check({ timeout: 30_000 })`。返回 `UpdateSession`(`available` / `version` / `currentVersion` / `notes` / `date` / `update` / `source` / `releasePageUrl` / `giteeDownload?`);无更新不是错误 |
| `installUpdate(session, onProgress)` | GitHub:下载并安装,把插件事件归一成 `UpdateProgress`(started / downloading / installing);Gitee:订阅 `gitee-update-progress` 后调 `install_gitee_update({ url, fileName })` |
| `getInstallForm()` | 调后端 `get_install_form`,拿到运行形态与 `canSelfUpdate` |
| `relaunchApp()` | 安装后重启(`plugin-process` 的 `relaunch`) |
| `RELEASES_PAGE_URL` · `GITEE_RELEASES_PAGE_URL` | 手动下载兜底页地址(GitHub / Gitee) |

默认更新源为 GitHub Releases(端点在 `tauri.conf.json` 的 `plugins.updater.endpoints`);设置页「更新源」可切换为 Gitee,由后端 `update.rs` 查 Gitee API 并下载发行版安装包。

**`services/plugins/index.ts`** — 插件清单与应用内安装(设计 `docs/design/023_plugin-repository-and-in-app-install.md`)。唯一直接 invoke 插件命令、唯一订阅 `plugin://progress` 的地方:

| 导出 | 职责 |
|------|------|
| `getPluginCatalog(refresh?)` | 调后端 `get_plugin_catalog`,返回 `CatalogView`(`entries` / `plugin_dir` / `platform` / `stale`);离线时后端给缓存并置 `stale` |
| `installPlugin(name)` · `uninstallPlugin(name)` | 下载安装 / 卸载,返回卸载后的 `PluginStatus` |
| `cancelPluginInstall(name)` · `isInstallCancelled(error)` | 请后端停止下载(后端逐 chunk 检查);后者判断失败是否为用户取消而非真故障 |
| `getPluginDownloadPrefix()` · `setPluginDownloadPrefix(prefix)` | 读取/保存「下载加速前缀」(传 `null` 即清除);后端校验必须是 `https://` |
| `checkPlugins()` · `listPlugins()` | 探测可执行文件是否可用 / 只列注册表(不启动子进程) |
| `isXanInstalled()` | `check_xan_installed`,用于启动引导 |
| `onPluginProgress(handler)` | 订阅 `plugin://progress`,事件按插件名路由到各自行;`phase` 有 `downloading`/`verifying`/`done`/`cancelled`/`failed` |
| `revealPaths(paths)` | `reveal_paths`,打开插件目录或定位二进制 |
| `describePluginError(error)` | 归一化 `invoke` 的拒绝(`Err(String)` / `Error` / 其他),避免渲染 `[object Object]` |
| `progressPercent(progress)` | 进度百分比(总长未知时返回 `null`) |

⚠️ `CatalogEntry` / `CatalogView` 的字段名是 **snake_case**(`latest_version` / `installed_path` / `update_available` / `fetched_at` / `plugin_dir`)—— Rust 侧 derive `Serialize` 未加 `rename`,写成 camelCase 会编译通过但运行时读到 `undefined`。

AI 助手前端逻辑,RAG 检索与提示词构建(`services/ai/`):

| 文件 | 职责 |
|------|------|
| `services/ai/index.ts` | `sendAIMessage()` 入口: 校验 API Key、加载纠正规则、澄清检测、构建消息、调用 `callAI`; 对话历史/反馈/纠正规则 CRUD; Per-provider API Key 管理 |
| `services/ai/context.ts` | **提示词工程核心**: 意图路由(含同义词)、命令索引、RAG 检索、模糊匹配、纠正规则加权、意图澄清检测、对话历史上下文注入 |
| `services/ai/api.ts` | `callAI()` 各 provider 调用 + `parseJSONBlock()` 多行编号JSON解析器 |
| `services/ai/types.ts` | `AIConfig`/`AIMessage`/`AIResponse`/`AICommand`/`AIFeedback`/`CorrectionRule` 类型 + provider/模型常量 |

### Hooks (`hooks/`)

跨功能域共享的 hook,统一 `useXxx` 命名(019 §5.1):

| 文件 | 职责 |
|------|------|
| `usePipelineTabs.ts` | 原 `MainMenuHooks.ts`(019 §4.2 已拆分删除)的标签页/管道状态助手: getCurrentTab、getCurrentPipeline、resolveRunDelimiter、updateTabPipeline、addNewTab |
| `hooks/execution/` | 执行引擎(design 028 起按**执行会话**隔离): `useExecution`(**`runsByTab` 注册表**:`runTab` / `cancelRun(tabId)` / `handleTabClosed` / 按 runId 的对话框 FIFO 排队 + `finishRun` 的 5s 收尾计时 + **并发上限 4**(`MAX_CONCURRENT_RUNS`,超出进 `queued`,`activeRunsRef`/`runQueueRef` + drain effect 补位))+ `runPipeline` / `executeBranch`(依赖显式注入,**一律经 `RunContext`(runId + tabId + inputFile + delimiter + isCancelled + log)寻址,不再读「当前标签页」**)+ `buildBranches` / `buildPrefixToStep` / `serializeStepParams` / `resolveDelimiter` 纯函数(+`buildBranches.test.ts`)。设计: `docs/design/028_multi-tab-concurrent-execution.md` |
| `hooks/fileIO/` | `useFileOpen`/`useFileSave`/`useImportExport` + `pipelineScript.ts`(.sh/.ps1 内容纯函数生成) |
| `hooks/charts/processChartData.ts` | 图表数据后处理纯函数(`parseNumericCell` / `processChartDataWithIssues` / 排序与聚合;系列色经 `palette.ts` 取 token) |
| `hooks/charts/palette.ts` | 图表系列色板的**唯一来源**(设计 087): `CHART_COLORS` = `var(--chart-1..8)`,`chart-1` 跟随 accent;`colorForSeries(index)` 按序号稳定取色(隐藏系列不重排)。渲染与数据层共用它 —— 之前两套色板并存,hex 那套永远赢 |
| `useSession.ts` | 会话持久化: 启动恢复标签页、防抖自动保存(800ms)、beforeunload 兜底保存;导出 `flushSession()`(跳过防抖,更新安装前调用) |
| `useTabs.ts` | 标签页管理: 标签增删改、当前标签、管道状态读写、**文件读取的格式分派**: `loadCsvData(tabId, path, forcedDelimiter?)` 经 `read_tabular_file` 统一读 CSV/parquet/duckdb(024),分隔符簿记与重读 effect 仅限 CSV;`.duckdb` 走 `list_duckdb_tables` → 单表自动选 / 多表经注入式 `requestTableSelection` 回调弹 `DuckdbTableDialog`。设计: `docs/design/018_open-file-delimiter-detection.md` + `docs/design/024_parquet-duckdb-file-reading.md` |
| `usePipelineState.ts` | 管道状态: `updateTabPipeline` 单点更新管道+edges,撤销/重做状态管理 |
| `usePipelineVersions.ts` | 管道版本控制: 保存/恢复/删除版本、标签管理、步骤序列化与重建 |
| `usePipelineTemplates.ts` | 管道模板库(F4) |
| `useDataLineage.ts` | 数据血缘: 列类型推断、变换分析、schema 快照(`StepLineage[]`)与持久化。**groupby / agg 按聚合表达式解析出真正的输出列**(别名 + 来源列 + 表达式,见 `utils/lineageSchema.ts`),rename 步骤给输出列留 `previousName`,这样列级血缘才能跨步骤回溯;绘制与分组在 `pipeline/panels/lib/columnLineage.ts` |
| `useExecutionHistory.ts` | 执行历史(F6) |
| `useUpdater.ts` | 自动更新状态机: 静默/交互检查、下载进度、安装交接(`beforeInstall` 先落盘会话)、错误态;对话框可见性留在调用方(静默检查不得自己弹窗,但**新版可用时由 `App.tsx` 发常驻 Toast**,2026-12-11)。设计: `docs/design/022_github-auto-update-and-admin-free-install.md` |
| `usePluginCatalog.ts` | 插件清单状态: 加载/强制刷新、按插件名路由的安装进度、失败回读权威清单;另导出 `useRequiredPluginCheck`(启动延迟 1.2s 探测 xan,只对"确定缺失"返回 true)。设计: `docs/design/023_plugin-repository-and-in-app-install.md` |
| `useAppSettings.ts` | 应用配置: 分隔符、无表头、通知、托盘设置、并发上限、更新源、日志保留天数/自动弹出日志(design 071)与更新源(090);**改动即自动保存 + 300ms 防抖**(design 091): 每个 setter 先 `setState` 再按设置项防抖 300ms 后 `invoke` 对应 `set_*`(同项连续改动合并、同一命令 Promise 链串行、失败 toast),`flushPending` 供关设置/页面隐藏/卸载时立即写出,`loadAll` 走内部状态 setter 不落库。新增测试 `src/__tests__/useAppSettings.test.ts` |
| `useCsvProbe.ts` | 拆分对话框的文件探测(防抖 + 过期响应丢弃) |
| `useOnboarding.ts` | 首次使用引导状态(027): localStorage `easy-csv-onboarding-v1` 单个标记 + 复位;读写均 try/catch 降级(存储不可用时视为「已看过」,避免每次打开都弹)。另导出 `useAutoDismissOnboarding`(用户自己加了第一个步骤即标记已看过) |
| `useToast.ts` | Toast 通知;`showToast(msg, type, { action, duration, persistent })` 支持可选的**动作按钮**(027 §4.3 完成提示的「查看结果」)与**常驻**(`persistent: true` = 不自动关闭,只能点关闭按钮或动作按钮;更新提醒用) |
| `useLogs.ts` | 执行日志(design 028/071): `addLog(type, message, tabId?, runId?)` —— 内存上限 500 行、逐行异步落盘(`append_log`,失败静默降级)、启动回填昨天+今天(`fromDisk` 只读)、`refreshRetention` 在保存设置后重读保留天数 |
| `useUIState.ts` | UI 状态: 对话框/面板开关(含命令面板、CSV 对比、编码转换) |
| `useViewMode.ts` | 简易/高级工作区偏好(设计 089): localStorage `easy-csv-view-mode`,`ViewMode = "simple" \| "advanced"`,默认 `advanced`; 只决定渲染哪套工作区, 不触碰管道数据 |
| `useBatchFilter.ts` | Batch Filter 执行逻辑(原 `BatchFilterHooks.ts`,019 §5.1 改名): 文件名清理、正则构建、批量筛选执行。**「从列取值」必须走 `xan frequency --all --no-extra`** —— 默认 `--limit 10` 只会拿到最常见的 10 个值;输出是 `field,value,count` 三列且**沿用输入分隔符**,解析交给 `utils/batchFilterValues.ts` |
| `useBatchConvert.ts` | 批量格式转换(原 `BatchConvertHooks.ts`): globToRegex、getBaseName、CSV↔XLSX↔JSON 转换 invoke 调用 |
| `useKeyboardShortcuts.ts` | 全局快捷键**分发器**(设计 083): 按 `lib/shortcuts.ts` 的 `ShortcutMap` 匹配 —— 动作 id → combo(`Mod` = Ctrl/⌘),不再硬编码按键;命令面板是唯一在输入框内也生效的动作(对话框内不触发),其余让位给 `input`/`textarea`;保存/导出/执行/撤销/重做仍带原有 guard |
| `useShortcuts.ts` | 快捷键绑定的读写(设计 083): 启动 `get_shortcuts` → `mergeShortcuts`,变更即时 `set_shortcuts`(整个 JSON blob),**不等设置页「保存」**;写入失败静默(本节新绑定仍生效),返回 `{ shortcuts, setShortcut, resetShortcuts }` |
| `useDraggable.ts` | 通用拖拽 hook — **019 §3.1 后已无引用,待删除** |

### 国际化 (`i18n/`)

| 文件 | 职责 |
|------|------|
| `i18n/index.tsx` | 语言上下文 Provider,持久化到 localStorage |
| `i18n/translations/types.ts` | `Language`/`EffectiveLanguage`/`Translations` 接口(**807 key** 的类型契约,2026-10-01 实测(`Object.keys(translations.zh|en)` 各 807,两语言数量一致);最近新增的是图表可读性(029)的类型名/图例/排序/数值格式/空状态文案) |
| `i18n/translations/{en,zh}/<domain>.ts` | 按域拆分的字符串(019 §4.6): `common`/`pipeline`/`canvas`/`dialog`/`ai`/`settings`/`help`/`update`/`plugins`/`onboarding`,各域 `satisfies Partial<Translations>` |
| `i18n/translations/{en,zh}/index.ts` | 合并回一个扁平对象,类型为 `Translations`(缺 key 直接编译报错) |
| `i18n/translations/index.ts` | `translations` 聚合出口,`@/i18n/translations` 路径不变 |

### 工具函数 (`lib/`)

| 文件 | 职责 |
|------|------|
| `lib/utils.ts` | `cn()` — 合并 Tailwind CSS 类名 |
| `lib/shortcuts.ts` | **快捷键注册表**(设计 083,纯函数): `ShortcutActionId` / `SHORTCUT_ACTION_IDS`(顺序即设置页顺序)/ `DEFAULT_SHORTCUTS`(平台中立 combo,`Mod+S`、`Alt+Q`);`comboFromEvent`、`isUsableCombo`(裸键与仅 Shift 不可绑)、`comboMatches`、`comboTokens`(键帽文本)、`mergeShortcuts`(未知 id 丢弃)、`conflictingAction`、`shortcutsDiffer` |

### 业务模块 — 管道画布 (`modules/pipeline/`)

| 文件 | 职责 |
|------|------|
| `pipeline/FlowPanel.tsx` | **可视化管道编辑器主组件**,组合子组件,管理状态和事件处理;右键拖拽连线(贝塞尔实时预览)、右键划线切割删除、节点拖拽(右键划线/连线不再需要模式切换);步骤菜单只从卡片 ⋯ 或 Shift F10 打开(设计 078,右键菜单已移除);**输入表右键只打开列菜单,不启动切割或连线**(命中 `table-node` 时手势直接放行,切刀不会跟着弹出);**输入数据表格的右键菜单**(`tableContextMenu`)把 `QuickActionRequest` 交给 HomeView 打开快速浮窗(设计 031);**多选操作托盘**(设计 082): 选中 ≥ 2 步时在画布底边居中显示(随 `--bottom-dock-height` 上移), 计数 + `Ctrl C` / `Del` 键帽, 删除默认灰、hover 才 danger; 除按钮外 pointer-events none, 剪切/连线/右键框选中隐藏; 锁定画布时不出现 |
| `pipeline/nodes/TableNode.tsx` | 输入数据表格节点,支持表头重命名和右键菜单;四方向连接点;表头行的**分隔符徽标**(设计 018);非 CSV 输入(parquet/duckdb)改为只读格式徽标、不显示分隔符控件(设计 024) |
| `pipeline/nodes/PipelineStepNode.tsx` | 管道步骤节点,支持别名编辑、参数展示;外部悬停工具条(参数 / 重命名 / ⋯)。**执行态只在标题行左侧给 6px 圆点**(running 带 `ring-primary/10` 光圈、done 绿、error 红)+ 运行中卡片描边 `border-primary/45`;**左缘那条 2px 竖条已于 2026-11-30 按用户要求删除,不要加回来**(它和圆点、描边说同一件事,且运行时整列步骤都多一条边) |
| `pipeline/nodes/ResultTableNode.tsx` | 结果表节点(F1) |
| `pipeline/nodes/index.ts` | 节点类型注册表(nodeTypes) |
| `pipeline/lib/layout.ts` | dagre 自动布局 + 节点/边生成与连接方向解析(`getLayoutedElements`/`createEdgeConfig`/`resolveHandles`/`handleAnchor`/`pickStartHandle`/`buildConnectPreviewPath`/`transformBezierPath`) |
| `pipeline/lib/cutGeometry.ts` | 切割几何计算: 交点检测、clip-path 生成、坠落方向 |
| `pipeline/hooks/useCanvasKeyboardPan.ts` | 画布键盘平移(**仅 WASD**, Shift 加速; 方向键已交还菜单/列表/命令面板, 2026-11-27) |
| `pipeline/hooks/useCanvasSpaceKey.ts` | 追踪 Space 是否按住:Space 是 React Flow 的临时平移键,自定义鼠标手势在此期间让位 |
| `pipeline/overlays/SearchOverlay.tsx` | 画布搜索框 UI(Ctrl+F) |
| `pipeline/overlays/CutVisualization.tsx` | 切刀轨迹 SVG 渲染 |
| `pipeline/overlays/ConnectionVisualization.tsx` | 右键连线贝塞尔实时预览 SVG |
| `pipeline/panels/VersionControlPanel.tsx` | 管道版本控制面板(设计 044): 提交日志式列表(56px 一行)、头部(保存版本/关闭/版本数+是否有未保存改动)、搜索、保存区(描述+标签 chips)、空状态、底部列表/时间线切换与清除入口、行菜单与三个确认框 |
| `pipeline/panels/VersionLogRow.tsx` | 版本日志的单行: 竖轨节点、行内展开 diff(基线切换 + 恢复/删除)、行内重命名/加标签编辑器。表现层组件,动作由 `RowActions` 注入 |
| `pipeline/panels/DataLineagePanel.tsx` | 数据血缘面板(设计 045): 320px 里只做「列清单 + 列路径」——按「结果中的列 / 中途被移除」分组、选中列原地展开路径、未选列时给「本次改动」四行摘要;头部只留全屏/⋯/关闭,保存血缘降级到 `⋯` 的导出血缘 JSON |
| `pipeline/panels/LineageColumnPath.tsx` | 一列的血缘路径: 源 → 每步 → 结果,一条竖轨串起来;没动过这一列的步骤压成一行(只写"保留"),动过的展开成两行(类型/生成/改名/移除) |
| `pipeline/panels/LineageColumnRow.tsx` | 面板列表的分组标题与列行: 名称 + 类型(等宽小字)+ 一行元信息(几步 / 第几步生成 / 改名几次 / 第几步移除) |
| `pipeline/panels/LineageFullscreen.tsx` | 全屏血缘图外壳: 覆盖画布区(保留标题栏)、头部(步骤与行数、搜索、导出、关闭)+ 泳道图 |
| `pipeline/panels/LineageGraph.tsx` | **全屏泳道图**渲染(设计 045,不再是 ReactFlow 节点图): 列是泳道、步骤是竖线,只有发生变化的列在竖线上留节点(改类型/生成/改名/移除);被追踪列 2px 品牌色,其余 1px 灰线;行数只写在竖线下方(变过的用正文色) |
| `pipeline/panels/lib/columnLineage.ts` | 列级血缘的推导层(纯函数): `diffStep`(单步增删改类型/改名)、`buildColumnTrace`(从结果列回溯到源列并给出每步 kind)、`summarizeColumns`(结果/移除分组)、`summarizeSteps`(本次改动)、`buildLanes`(泳道图数据)。输入只有 `StepLineage[]`,按 schema 差集 + `sourceColumnName` 链推断 |

### 业务模块 — 其他域 (`modules/`)

| 文件 | 职责 |
|------|------|
| `data-preview/HomeView.tsx` | **主工作区**,管理命令对话框状态、标签页、快速操作浮窗(设计 031)、表格列重命名 |
| `data-preview/DataProfilePanel.tsx` | 数据概况右侧栏(**设计 042 改版**):标题 + `行 · 列 · 有缺失的列数`、搜索、列序/缺失排序、骨架加载与失败重试;列表按行渲染 `DataProfileRow`(完整度刻尺,缺失段为琥珀虚线),点击行展开统计。`profileStats.ts` 负责解析 `xan stats` 与派生数字(**行数 = count + count_empty**,`types` 取首个 token),新增统计项一律先进该文件 |
| `data-preview/charts/ChartPanel.tsx` | 图表面板(recharts),折线/散点/柱状/直方图/饼图/词云/热力图,支持拖拽、最大化/还原、SVG 导出、dark mode。**029 起**:统一图例(单系列也显示)、排序三态、数值格式(轴向缩写/tooltip 完整值)、数据表视图(**表体用共享 `ScrollArea`**;`min-w-full` 以保留横向滚动)+ 复制 CSV;**图例为单行横向 `ScrollArea`**(分类多时不折行、不挤占图表区)+**分类多选筛选下拉**(`CategoryFilter`,含全选/取消全选,与图例共用 `hiddenSeries`)、截断与跳行提示、按原因区分的空/错状态;隐藏系列统一为过滤数据;导出走白底深色的「文档配色」;图表类型名走 i18n |
| `ai/AIPanel.tsx` | **AI 助手面板**: 聊天 UI、命令生成、一键插入管道、👍/👎反馈、意图澄清对话框、对话历史加载 |
| `variables/VariablePanel.tsx` | 变量管理面板(**设计 046 改版**):卡片表单 → 变量台账 —— 按「待填写 → 已就绪 → 仅管道引用」分组(48px 两行行:`{{名}}` + 引用数/箭头 + 第二行「默认」+ 值);空默认值置顶并带 2px 琥珀标记;点值行就地改默认值(⏎ 保存/esc 取消),点名称行原地展开引用清单;**只写 defaultValue、不再被 `inferVariableType` 覆盖手选类型**(原 `setDefault` 每次输入都重推断);类型(共享 `ui/Select`)/复制 `{{名}}`/删除收进行内 `⋯` 菜单(点击外部关闭);「全部清除」改为头部 `⋯` + 行内确认;新增变量就地展开表单,**名称按 `params.ts` 的 `[A-Za-z_][A-Za-z0-9_]*` 实时校验**(修掉「中文名加得进去但 `{{}}` 永不匹配」的死变量);空状态承载 `{{名}}` 语法说明;底部 36px 计数条 |
| `variables/VariableRow.tsx` | 台账行组件(设计 046):行内编辑(Enter/Escape/失焦提交,`cancelledRef` 防 Esc 后 blur 误提交)、引用清单展开、行菜单(复制/类型三选/删除);`TYPE_OPTIONS` 与 `typeLabel` 由它导出 |
| `logs/LogPanel.tsx` | **底部停靠日志抽屉**(design 071): 一次执行 = 一个可折叠运行组(组头状态点/标签名/开始时间/行数/级别小计/复制全部/重跑);级别 chips + 「仅当前标签页 / 全部」+ 全文搜索三者 AND,命中 `<mark>` 与回车跳转;顶部拖拽调高(高度持久化)、最大化;磁盘回填行只读、按天分隔;导出当前过滤行 / 打开日志目录 / 清空(仅内存)。design 028 §5.4 的标签页 scope 语义保留 |
| `logs/lib/logGroups.ts` | 日志抽屉的纯逻辑层(design 071): `buildLogGroups`(runId → 运行组,无 run 按标签页,无 tab 归「应用」组,新组在上,状态 = 最重级别)、`filterLogs`(级别 × 标签页 × 逐词 AND 搜索)、`levelTotals`、`highlightMessage`(复用 settingsSearch 的字面高亮) |
| `logs/CommandPalette.tsx` | **全局命令面板**(Ctrl F): `›` 提示符 + 等宽查询 + 搜索态命中/可用计数;空查询直接按 `01–14` 分类目录浏览(组头吸顶 + 序号 + 计数),命令之后是当前管道 / 文件 / 标签页,**不含应用操作与模板**(打开、运行、设置、模板等走菜单栏与快捷键);有查询跨组按分数单列排序并把来源压成右列 10px 标签;命中片段上色、`↑↓` 回环、IME 组字不执行 |
| `logs/lib/scoreItem.ts` | 命令面板的排序与高亮区间(设计 053,纯函数): `matchItem`(整词 100 / 前缀 80 / 任意位置 60 / 拼音首字母 55 / 描述·关键词·快捷键 30)+ `searchItems`(丢 disabled、同分按来源 命令→当前管道→标签页→最近) |
| `logs/lib/paletteTypes.ts` | `PaletteItem` / `PaletteSource` 类型(从组件里搬出来,避免 `scoreItem.ts` 反向依赖组件造成循环) |
| `modules/plugins/PluginSetupDialog.tsx` | 启动时缺 xan 的引导: 一键下载安装 + 打开插件目录的手动兜底;不走 `usePluginCatalog`(只管一个插件) |
| `modules/plugins/DownloadPrefixSetting.tsx` | 「下载加速前缀」输入框(设计 023 §6): 读/存 `get_/set_plugin_download_prefix`,保存后回读后端规范化结果,清除时发 `null`;校验失败由后端文案透出 |
### 业务模块 — 对话框 (`modules/dialogs/`)

按 019 §3.3 四分:**命令参数配置 / 文件级操作 / 应用级 / 通用原子**。

#### `command/` — 统一命令入口

| 文件 | 职责 |
|------|------|
| `command/CommandDialog.tsx` | **唯一入口**(设计 081 B): 锚定步骤卡的参数浮层(贴卡 12px, 480 宽, 最高 560)。位置从 React Flow store 的节点坐标 × 视口 transform 纯数学算出, 只写 `translate3d`(不 rAF 轮询、不读 `getBoundingClientRect`); 无卡片时落画布中心; 无遮罩, Esc / × / 取消 / 提交关闭; 表单仍挂 `CommandFormBody`(页脚与提交由 `CommandFormShell`/`ParamSheet` 负责) |
| `command/CommandFormShell.tsx` | 可复用表单包装器(原 `CommandFormWrapper.tsx`): ScrollArea + Cancel/Add/Update 按钮 + `handleCommandSubmit` |
| `command/index.ts` | `COMMAND_FORMS` 映射表(命令 id → 表单组件)+ 桶文件导出 |
| `command/lib/helpers.ts` | `handleCommandSubmit()` 提交处理 + `updateParam()` |
| `command/lib/parameterDescriptions.ts` | `getParameterDescription()` 参数描述查询,支持中英文 |
| `command/forms/<命令 id>.tsx` | **61 个命令表单,一个命令一个文件**(019 §3.4),文件名即命令 id;`_shared.tsx` 收纳 `SearchForm` 专用的 `Checkbox`/`TextField`/`PatternListInput` |

> 输入数据右键(筛选/排序/透视/日期/文本/数值/切片/补位/替换/窗口/批量筛选)经 `FlowPanel` 的 `tableContextMenu` → `ContextMenu.onSelect(QuickActionRequest)` → `HomeView` → `QuickActionDialog`(设计 031)打开引导式浮窗;底部「高级参数」把同一份 `buildQuickCommand()` 结果交给 `CommandDialog`,统一层仍是原始参数的唯一编辑入口。019 时代的 `command/lib/initialParams.ts` 已随 031 删除。

#### `quick/` — 右键引导式浮窗(设计 031)

| 文件 | 职责 |
|------|------|
| `quick/QuickActionDialog.tsx` | 按 `kind` 分发 11 个引导表单 |
| `quick/QuickActionShell.tsx` | 非模态浮窗外壳:右键坐标定位、视口避让、标题栏拖动、Esc/外点关闭、「取消 / 高级参数 / 应用」 |
| `quick/types.ts` | `QuickDraft` 判别联合、`QuickBuildResult`、`QuickAliasLabels`(`QuickActionRequest` 在 `src/types/dialog.ts`) |
| `quick/lib/buildQuickCommand.ts` | **唯一**把引导字段换算成 xan 参数与别名的纯函数 |
| `quick/lib/position.ts` | `computeAnchoredPosition()`:右/下溢出翻转 + 边距夹取 |
| `quick/lib/labels.ts` | `useQuickAliasLabels()`:别名与运算符文案走 i18n |
| `quick/lib/dateFormats.ts` · `quick/lib/windowFunctions.ts` | 旧日期格式表 / 窗口函数表与表达式生成 |
| `quick/forms/*` | 筛选/排序/替换/透视/日期/文本/数值/切片/补位/窗口/批量筛选(批量筛选字段体与统一表单共用 `BatchFilterFields`) |

#### `file/` · `app/` · `common/`

| 文件 | 职责 |
|------|------|
| `file/SeparateCSVDialog.tsx` | 拆分好/坏行: 输入探测、分隔符自动检测/手选/设为默认、期望列数/跳过行/引号/无表头/流式、上次结果(localStorage)+ 打开路径 |
| `file/SplitLinesDialog.tsx` | 按行拆分(设计 021): 输入文件、输出目录、每个文件行数、无表头、上次记录(回填选项 + 打开输出目录 + 清除记录 + 目录失效提示);不解析 CSV,故无分隔符/探测选项 |
| `file/MergeExcelDialog.tsx` | Excel 多文件合并(设计 025): 来源(文件/目录混选可多条)+ 递归 + 扩展名多选 + 取 sheet 三选一(第 1 个/所有/指定名称)+ 列对齐(默认并集)+ 来源列 + 输出格式(csv/xlsx);扫描预览(sheet 名常显、列名按需展开)、并集加宽/疑似同列琥珀提示、xlsx 单 sheet 说明、上次记录(选项回填 + 打开路径 + 清除记录 + 输出失效提示) |
| `file/DuckdbTableDialog.tsx` | `.duckdb` 选表对话框(设计 024): 打开多表数据库时由 `useTabs` 的注入式回调唤起,列出 `schema.table` + 类型;单表库自动选中不经此对话框,Esc/遮罩取消 = 放弃打开 |
| `file/CsvDiffDialog.tsx` | CSV 双文件对比(工具菜单),分页避免卡顿。**设计 085 起是工作区视图而非模态框, 且顶部「结果优先」**: 从菜单栏下沿铺满(`top-9 bottom-0 z-floating`,在 chrome 之下、modal 之上),无遮罩/圆角/阴影,菜单栏可继续操作且不退出对比;**未对比时空状态就是设置面**(两个文件槽 + 分隔符/键列 + 开始对比 + 图例),对比后顶部只剩 **36px 摘要行**(A↔B · 关键列 · 四个计数 · 耗时 · 分页 · 重设),表格紧跟其后;配置收进 520px 浮层(`data-diff-edit` 触发器, 点外/Esc 关闭, Esc 优先于关闭视图)。菜单里再次点「对比差异」不重置文件与结果 |
| `file/CsvEncodingDialog.tsx` | CSV 编码转换(auto/BOM 检测、UTF-8、GBK、GB18030、UTF-16 LE/BE、Latin-1);上次记录(完成时间/耗时/编码对/字节数 + 打开路径 + 清除记录 + 输出文件失效提示),打开时回填输入输出路径与源/目标编码。设计:`docs/design/020_encoding-conversion-history.md` |
| `file/PipelineTemplateDialog.tsx` | 管道模板库对话框(F4) |
| `app/ExecutionHistoryDialog.tsx` | 执行历史(F6) |
| `app/UpdateDialog.tsx` | 应用更新通知。**进度条在标题栏正中**(左右各一个 `flex-1` 槽位实现真正居中),不放在可滚动正文里 —— release notes 再长也不会把进度挤出视野;字节数在标题栏放不下,窄窗口下由 `hidden sm:inline` 收起、始终可用 tooltip 查看;**安装中 Esc 与遮罩点击都不关闭**(仅禁用 X 挡不住,关掉就没进度可看了) |
| `common/ConfirmDialog.tsx` | 通用确认对话框 |
| `common/VariableValuesDialog.tsx` | 管道变量取值对话框(F3) |

### 通用组件 (`components/`)

零业务语义,禁止 import `modules/`、`data/`、`services/`(019 §5.2)。

#### `ui/` — 基础件(已统一 PascalCase)

> ⚠️ **文件名必须与 import 的大小写完全一致。** Windows 文件系统不区分大小写,两者不一致时本地照样能解析、`vite build` 也照常通过,但 **`tsc` 会报 `TS1261 Already included file name ... differs ... only in casing`,而 Linux/macOS 上会直接找不到模块**。2026-09-26 这 6 个 shadcn 来源的文件(`button`/`card`/`input`/`select`/`textarea`/`tooltip`)在 git 里是小写、导入却写 PascalCase(且 git 在 Windows 上看不出大小写差异),导致 `pnpm build` 失败;已用 `git mv` 全部对齐为 PascalCase。**改这类文件前先确认 `git ls-files` 记录的名字。**

| 文件 | 职责 |
|------|------|
| `Button.tsx` | 按钮 |
| `Card.tsx` | 卡片容器 |
| `Input.tsx` | 输入框 |
| `Textarea.tsx` | 多行文本域 |
| `ScrollArea.tsx` | 滚动区域 |
| `ResizeHandle.tsx` | 面板拖拽调整大小手柄 |
| `Tooltip.tsx` | Tooltip 提示组件 |
| `Select.tsx` | 可搜索下拉选择框 |
| `MultiValueInput.tsx` | 多值输入(标签式) |
| `DelimiterModeSelect.tsx` | 分隔符控件(6 项: 自动检测 + `, ; \t \| ^`),**设置页与输入节点徽标共用**(设计 018 §3.9) |
| `VariableHint.tsx` | `{{var}}` 提示(019 §3.3 从 `commands/` 迁入,属通用 UI) |

#### `expression/` · `menu/` · `setting/` · `help/`

| 文件 | 职责 |
|------|------|
| `expression/ExpressionEditor.tsx` | 主组件: textarea + 同步高亮层 + 自动补全下拉 |
| `expression/highlight.ts` · `autocomplete.ts` | 语法高亮分词器 / 补全引擎 |
| `menu/MainMenu.tsx` | 顶部工具栏: **文件菜单**、撤销/重做、**工具菜单**、执行、命令面板、帮助、**设置**。菜单栏顺序为 文件 / 编辑 / 查看 / 工具 / 帮助。**「工具」菜单承载一次性文件工具**(对比差异、转换编码、拆分坏行、按行数拆分、组内编号 ｜ 转为 Excel、合并工作簿;命名规范见设计 054:去 CSV 前缀、动词+对象),它们只开对话框 + 调一个后端命令、不进画布也不参与管道生命周期,故与「文件」菜单的打开/新建标签/模板/保存/导入/导出分开。**帮助菜单第一行为「查看示例」**(调用 `onLoadDemo` → `App.tsx` 的 `handleLoadDemo`,与空状态「看看示例」同一个 action,design 027 §4.1),其后依次是「帮助中心」「检查更新」。运行中的「执行」按钮挂 `data-busy` + `.exec-busy`(设计 028 §5.6.1);**检查更新期间「帮助」按钮挂 `data-checking` + `.update-busy`**(设计 022 §5.4,复用同一条底部横条;标记刻意不复用 `data-busy`,见 `ExecuteMenu.test.tsx` 的定位方式)。**「帮助」按钮任何状态都可点击**(横条是纯叠加,不置灰、不 `disabled`、不 `cursor-not-allowed`),慢检查不得把「帮助中心」锁在门外。**五个下拉统一外壳(设计 054)**:`MENU_PANEL` 常量 = 宽随内容(`min 208 / max 268`,原死写 180)、圆角 10、内边距 6、距触发器 6;行 `px-2.5`、可点项 `text-foreground`(原来全是 muted,只有禁用才 40%,整屏像半禁用)、悬停 8% 墨蓝、禁用整行 40% 且键帽一起降(`group-disabled:opacity-50`);分组只用一条 `mx-2.5 my-1.5 border-t border-foreground/15` 的内缩线(**无分组小标**):文件 3+3、查看 `命令面板∣4 个开关∣搜索`、工具 5+2,编辑与帮助不切。触发器打开态只叠 12% 墨蓝底、**字色仍是 ink**(原来变 `bg-accent + text-foreground`,一打开就丢品牌色);「查看」在有面板开着时补 12px 底轨(与右侧图标开关同一套),与「菜单开着」互不覆盖。键盘:↑↓/Home/End 在项间走(跳过 disabled)、Esc 关闭并把焦点还给触发器(`data-menu-trigger`),五个下拉都挂了 `role="menu"`/`aria-haspopup`。原型 `docs/design/prototypes/054/01-menu-submenus.html`。**「设置」入口在右侧按钮组末尾(AI 右侧)、只出图标 + tooltip**(`aria-label` 承载可访问名);**对话框打开期间用 `commandButtonClass(true)` 高亮 + 同款 12px 底部小横线**(与命令面板/日志/AI 三个面板开关的激活态完全一致:同底色、同横线类名,另配 `aria-expanded`) |
| `titlebar/TitleBar.tsx` | 自定义窗口标题栏(设计 043,**仅 Windows**):`WindowControls`(46×48 的最小化/最大化·还原/关闭,10px 线性图标,关闭悬停 #c42b1c)。最大化图标靠 `onResized` + `isMaximized` 同步,窗口失焦时给 `body[data-window-active=false]` 让整条降透明度。**拖动与双击最大化一律走 `useWindowDrag(headerRef)`(2026-11-30 起),不要再交给 Tauri 的 drag region 脚本**:Tauri 的脚本只看 `mousedown` 且要求 `detail===2`,而第一次按下已经被它自己推进系统拖动循环,第二次按下的 `detail` 永远回不到 2(且 `detail===3` 时连拖动都不认);两个实现同时生效还会让窗口在松开鼠标后继续跟手。这个 hook 在 header 的 capture 阶段接管:按下先 `preventDefault`+`stopPropagation`(掐掉 Tauri 的 `start_dragging`、也不让浏览器起选区),**位移超过 3px 才调 `startDragging()`**,450ms/±6px 内的二次按下**先登记、松开才 `toggleMaximize()`**(第二次「按下」那一刻分不出「双击」还是「单击后开始拖」,只有松开才知道;mousemove 超阈值就把待定双击作废并改为拖动);按钮/菜单/输入框/`[data-command-anchor]`(中间的命令输入框)按 `INTERACTIVE_SELECTOR` 让位。**调 `startDragging()` 前必须先 `await isMaximized()`,最大化时一个字节都别发** —— tao 的 `drag_window()` 里 `dragging` 闩只在 `WM_EXITSIZEMOVE` 清,而最大化窗口进不了系统 move loop,拖一次就把这个进程的拖动**永久**打死(只能重启;2026-11-30 用户反馈的「双击几次后拖不动」就是它,详见 `docs/QA/borderless-window.md` 2.12)。`data-tauri-drag-region` 属性保留为声明与测试锚点,不再是机制。已实测(合成鼠标事件 + `GetWindowRect` 比对):空白拖 → 位移;单击后立刻拖 → 位移且不最大化;双击 → 最大化/还原;最大化时拖 → 不动且不污染后续;菜单与搜索框 → 各自正常。**注意 `TitleBar.tsx` 同时导出组件和 hook,react-refresh 无法热更新该模块("export is incompatible"),改它之后应用里可能仍是旧代码 —— 验证前务必重启应用。**落地版与原型 043 的差异:行高 **40px**(原型 48);标题栏最左侧现在是 `menu/ViewModeSwitch.tsx` 的简易/高级切换(设计 089),原 "Easy Csv" 文字与悬停点阵已移除 |
| `menu/ContextMenu.tsx` | 表格列右键菜单: 快速筛选、替换、透视、变换、排序;**只上报** `QuickActionRequest`(列 + 子类型 + 右键坐标),由快速浮窗负责参数(设计 031) |
| `menu/CanvasContextMenu.tsx` | 步骤 ⋯ 菜单(从此步运行 / 导出此步结果 / 复制 / 粘贴 / 删除,设计 078) |
| `setting/ThemeProvider.tsx` | 主题上下文(dark/light/system)— 019 §2.1 计划迁往 `app/providers/` |
| `setting/SettingsDialog.tsx` | 设置弹窗外壳(设计 030 / **040 重做** / **091 自动保存**): 头部标题 + 两栏(左目录 / 右内容)+ **底部 56px 分隔带**(左「改动即时生效并自动保存」,右仅「恢复默认」; **无保存按钮** —— 每个控件经 `useAppSettings` 的 setter 改动即落库);灰画布 `bg-muted dark:bg-background` + 白卡、`max-w-5xl` × `h-[min(680px,86vh)]`;`/` 聚焦搜索、有查询时 `Esc` 先清空再关闭 — 019 §2.1 计划迁往 `modules/dialogs/app/` |
| `setting/SettingsTabContent.tsx` | 设置内容(**设计 040**: 组序号 + 尾部细线的组标题 + 无阴影卡片): 每分组一组名一行卡片 + 每个设置一行 + 搜索空状态 + 清除数据确认框;控件 —— 开关(`SettingsSwitch`)、步进器、分段器(滑块只动 `transform`)、`AccentChips`(颜色在 `index.css`)、密钥显隐;**描述列第二行**(`SettingsRow` 的 `extra`)承载分隔符样例与 API 控制台外链;只负责「每种控件怎么渲染」,结构与文案在 `settingsSections.ts` |
| `setting/settingsSections.ts` | **设置目录的单一数据源**(设计 030 §0.4): 10 组 / 23 行,顺序 `界面 · 数据 · 窗口 · 快捷键 · 运行 · 日志 · 插件 · AI · 更新 · 维护`(040 把插件提到 AI 前:装 xan 是运行前提,AI 可选;083 在窗口后插入快捷键) + `keywords` 别名表 + `dangerous` 标记 + `summary`(`"plugins"` / `"shortcuts"` 两类无行、由专属面板渲染的组)+ `SettingsGroupModel.index`(组序号 `01`…`10`,取自**定义顺序**而非渲染下标,过滤后不重排);`buildSettingsModel(t)` 解析文案;`sectionElementId` / `rowElementId` 供锚点、目录与契约测试共用 |
| `setting/SettingsNav.tsx` | **设置目录**(设计 030 §4.4 / 040 §3): 6 条分组 + 当前项=**浮起的面**(`bg-card` + 细线,不再用强调色行 + 2px 竖条) + 点击跳转 + 搜索期间降灰(不隐藏、不重排);序号走 `data-index` + `::before`,不进 `textContent` |
| `setting/SettingsRow.tsx` | **一行 = 一项设置**(设计 030 §4.2 / 040 §3): `190px 标题 · 描述(可截断,可带第二行 `extra`)· 控件右对齐`,行高 **44px**(`min-h-11`)、`px-4 py-2`;整行点击委托给控件、**危险行例外**;搜索命中包 `<mark>` |
| `setting/SettingsSwitch.tsx` | 设置用的开关(设计 040): `<button role="switch">` + `aria-checked`,轨道 `transition-colors`、滑块 `transition-transform`;开=强调色 + `primary-foreground` 滑块,关=`foreground/15` + 画布色滑块(深色下强调色是浅色,滑块必须跟着反过来) |
| `setting/SettingsGroupCard.tsx` | 分组卡片容器(设计 030 §11.15 方案 B / 040): `rounded-xl border bg-card`,**无阴影、无内边距**(深度靠对话框的灰画布分出面阶,内边距由行自己出),最后一行去底边线 |
| `setting/SettingsSectionHeading.tsx` | 分组小标(设计 030 §11.15 / 040 §3): 卡片外的 `12px muted` 一行 + **等宽序号 + 尾部细线**(把六个组名读成一张目录),**不再吸顶**;序号同样走 `data-index`;通用分组与插件组共用同一份,天然不会漂 |
| `setting/PluginSection.tsx` | **插件组**(设计 030 §11.11 / 040): 唯一持有插件目录的地方(`usePluginCatalog`),标题行 = `05 插件 ─── 2/3 [目录][刷新]`(刷新改图标按钮,`aria-label` 沿用 `pluginRefreshHint`),下面一插件一行 + 下载加速前缀行 |
| `setting/PluginEntryRow.tsx` | **一个插件 = 一行**(设计 030 §11.11): 标题=插件名,描述=一行状态(已安装 / 未安装 · 有新版 · 版本 · 体积;**不再显示「必需」徽标**,`entry.required` 仍有值但不上屏),控件=项目主页 / 打开目录 / 卸载 / 下载 / 更新(下载中改显取消 + 百分比);状态全部由后端字段决定 |
| `setting/SettingsSearch.tsx` | **设置搜索框**(设计 030 §4.3 / 040): 清空用输入框内的 ✕(**刻意不用「清除」二字**);空查询时右侧显示 `/` **键帽**(快捷键早就绑了,界面以前没说);界面不显示任何计数,结果条数只走 `sr-only` 的 `aria-live` 播报 |
| `setting/ShortcutsSection.tsx` | **快捷键组**(设计 083): 复用 `SettingsRow` 的一行一动作,右侧是 84×28 的等宽键帽;点击进入录制(窗口 **capture** 阶段 `preventDefault` + `stopPropagation`,录制期间不会触发全局快捷键),`Esc` 取消,裸键/仅 Shift 拒绝,与其他动作冲突则拒绑并在卡下提示「与『X』冲突」,改过任意一项才出现「全部恢复默认」 |
| `setting/Toast.tsx` | Toast 通知系统(`ToastProps.persistent`: 不排 `setTimeout`,必须用户关闭) — 019 §2.1 计划迁往 `components/ui/` |
| `help/HelpContent.ts` · `HelpContentCn.ts` | 英文/中文帮助内容(Markdown) |
| `help/HelpDialog.tsx` | 帮助对话框,支持 Ctrl+F 搜索 |
| `help/HelpMarkdown.tsx` | 自定义 Markdown 渲染器,支持搜索高亮 |

> `setting/` 的三个文件按 019 §2.1 属 P1 迁移项,与 `app/` 装配层(§4.4 `App.tsx` 拆分)一并落地。

---

## 快速索引: 按修改场景查找

| 我想修改… | 看这些文件 |
|-----------|-----------|
| 新增/修改 xan 命令定义 | `src/data/commands/index.ts` |
| 新增/修改命令参数类型 | `src/types/xan.ts` |
| 新增/修改命令表单 | `src/modules/dialogs/command/` 目录,按分类选择对应 Form 文件,在 `index.ts` 注册到 `COMMAND_FORMS` |
| 新增/修改右键引导表单 | `src/modules/dialogs/quick/forms/<kind>QuickForm.tsx` + `quick/QuickActionDialog.tsx` 分发 + `quick/lib/buildQuickCommand.ts`(参数/别名唯一实现)+ `src/__tests__/quickCommandParams.test.ts`。设计:`docs/design/031_quick-action-dialogs.md` |
| 修改命令参数描述 | `src/modules/dialogs/command/lib/parameterDescriptions.ts` + `src/data/commands/index.ts`(参数 description 字段) |
| 新增对话框 | 参考 `src/modules/dialogs/command/CommandDialog.tsx`,并在 `HomeView.tsx` 中注册状态和渲染 |
| 修改管道执行逻辑 | `crates/core/src/pipeline.rs` 中的 `execute_xan_pipeline` 函数 |
| 修改管道执行取消 | `crates/core/src/pipeline.rs`(`RUN_FLAGS` 注册表 + `cancel_pipeline(run_id)` + `RunGuard`;`execute_xan_pipeline` 收 `run_id`,**无全局取消标志**) + `src/hooks/execution/useExecution.ts`(`cancelRun(tabId)` → `invoke("cancel_pipeline", { runId })`,前端 per-run 标志) + `src/hooks/execution/runPipelineDeps.ts`(`RunContext.isCancelled`)。设计:`docs/design/028_multi-tab-concurrent-execution.md` |
| 修改 CSV 预览读取 | `crates/core/src/csv.rs` 中的 `read_csv_file` 函数 |
| 修改打开文件的分隔符检测(工作流输入节点) | `crates/core/src/csv.rs`(`read_csv_file` 的 `resolve_read_delimiter`/`read_csv_sync`)+ `src/hooks/useTabs.ts`(`loadCsvData` + 全局模式重载规则)+ `src/components/ui/DelimiterModeSelect.tsx`(共用控件)+ `src/modules/pipeline/nodes/TableNode.tsx`(徽标)+ `src/modules/pipeline/FlowPanel.tsx`/`src/modules/data-preview/HomeView.tsx`/`src/app/App.tsx`(透传)+ `src/utils/delimiterMode.ts`(设置 ⇄ 界面值换算)+ `src/hooks/execution/resolveDelimiter.ts` + `src/hooks/usePipelineTabs.ts`(`resolveRunDelimiter`,保证执行与预览同源)。设计:`docs/design/018_open-file-delimiter-detection.md` |
| 修改分隔符自动检测总开关 / 默认分隔符(设置页 ⇄ 输入节点同步) | `crates/core/src/config.rs`(`auto_detect_delimiter` + `get/set_auto_detect_delimiter`、`get/set_default_delimiter`)+ `src/hooks/useAppSettings.ts` + `src/components/setting/SettingsTabContent.tsx`(分隔符区块)+ `src/components/ui/DelimiterModeSelect.tsx` + `src/app/App.tsx`(`delimiterMode`/`onDelimiterModeChange`,含即时落库)。设计:`docs/design/018_open-file-delimiter-detection.md` §3.9 |
| 修改 Parquet / DuckDB 文件读取(打开/预览/选表) | `crates/core/src/tabular.rs`(`detect_input_format`/`read_tabular_file`/`list_duckdb_tables`)+ `src/utils/fileFormat.ts` + `src/hooks/useTabs.ts`(`loadCsvData` + 注入式选表回调)+ `src/modules/dialogs/file/DuckdbTableDialog.tsx` + `src/modules/pipeline/nodes/TableNode.tsx`(格式徽标)+ `src/hooks/fileIO/useFileOpen.ts`(DuckDB filter)+ `src/app/App.tsx`(回调装配与对话框渲染)+ `src/utils/session.ts`(`inputFormat`/`sourceTable` 快照)。设计:`docs/design/024_parquet-duckdb-file-reading.md` |
| 修改 duckdb SQL 串联 / 管道输入物化 | `crates/core/src/pipeline.rs`(`execute_xan_pipeline` 入口分派 + `run_duckdb_chain`/`build_duckdb_args`/`pipeline_seq` 的 `SourceRef` 与 parquet 交接)+ `crates/core/src/tabular.rs`(`build_duckdb_chain_sql`/`materialize_input_to_csv`/`source_view_sql`/`chain_query_sql`)+ `src/hooks/execution/executeBranch.ts`(`inputTable`)。设计:`docs/design/024_parquet-duckdb-file-reading.md` |
| 修改 CSV 对比功能 | `src/modules/dialogs/file/CsvDiffDialog.tsx` + `crates/core/src/csv.rs`(`diff_csv_files`)。**摆放与层级**见设计 `docs/design/085_csv-diff-workspace.md`(工作区视图,`z-floating`,菜单栏保持可用) |
| 修改 CSV 编码转换 | `src/modules/dialogs/file/CsvEncodingDialog.tsx` + `crates/core/src/csv.rs`(`convert_csv_encoding`)+ `src/utils/encodingHistory.ts`(上次记录持久化)。设计:`docs/design/020_encoding-conversion-history.md` |
| 修改拆分好/坏行 | `src/modules/dialogs/file/SeparateCSVDialog.tsx` + `crates/core/src/csv.rs`(`separate_csv`/`separate_stream`/`probe_csv_file`)+ `src/hooks/useCsvProbe.ts` + `src/utils/separateHistory.ts` + `crates/core/src/storage.rs`(`reveal_paths`) |
| 修改按行拆分(按行数切成多份) | `src/modules/dialogs/file/SplitLinesDialog.tsx` + `crates/core/src/csv.rs`(`split_lines`/`split_lines_stream`/`split_lines_to_files`)+ `src/utils/splitLinesHistory.ts` + `src/components/menu/MainMenu.tsx`(工具菜单入口)+ `crates/core/src/storage.rs`(`reveal_paths`)。设计:`docs/design/021_split-lines-by-line-count.md` |
| 修改 Excel 多文件合并(多工作簿/sheet 合成一张表) | `src/modules/dialogs/file/MergeExcelDialog.tsx` + `crates/core/src/excel_merge.rs`(`scan_excel_sources`/`merge_excel_sources`/`read_excel_header`)+ `src/utils/excelMergeHistory.ts` + `src/components/menu/MainMenu.tsx`(工具菜单入口)+ `src/components/ui/Select.tsx`(可选 `ariaLabel`)。设计:`docs/design/025_excel-multi-file-merge.md` |
| 修改会话保存/恢复 | `src/hooks/useSession.ts` + `src/utils/session.ts` + `crates/core/src/session.rs` |
| 修改自动更新 / 免提权安装 | `src-tauri/tauri.conf.json`(`bundle.targets`/`installMode`/`createUpdaterArtifacts`/`plugins.updater`)+ `src-tauri/src/update.rs`(`get_install_form` + Gitee 源 `check_gitee_update`/`install_gitee_update`)+ `crates/core/src/config.rs`(`get_resources_dir` 的就地布局、不可写回退与反向迁移;`update_source` 唯一源)+ `src-tauri/nsis/hooks.nsh`(装入 `<用户选择路径>\EasyCsv` + 卸载时按「删除应用数据」勾选框删除该目录,配合 `bundle.windows.nsis.installerHooks`)+ `src/services/update/index.ts` + `src/hooks/useUpdater.ts` + `src/modules/dialogs/app/UpdateDialog.tsx` + `src/components/setting/{settingsSections,SettingsTabContent,SettingsDialog}.tsx`(更新组:更新源 / 自动检查更新)+ `src/hooks/useAppSettings.ts` + `src/utils/autoUpdateSchedule.ts`(自动检查每天一次: `easy-csv-auto-update-last-check` 本地日历日)+ `src/app/App.tsx`(`checkForUpdates`: 静默/手动检查发现新版本都发**常驻 Toast** + 「查看详情」;启动静默检查当天已查则跳过)+ `src/hooks/useToast.ts`/`src/components/setting/Toast.tsx`(`persistent`)+ `src/hooks/useSession.ts`(`flushSession`)+ `.github/workflows/release.yml`。设计:`docs/design/022_github-auto-update-and-admin-free-install.md`、`docs/design/090_gitee-update-source.md`、`docs/design/092_daily-auto-update-check.md` |
| 修改首次使用引导 / 示例数据(027 §4.1/§4.2, **P0 已实现**) | 后端: `crates/core/src/samples.rs`(`ensure_sample_data`,幂等写入 `<数据目录>/samples/`)+ `crates/core/samples/easy-csv-sample-sales.csv`(嵌入的示例数据,**LF 字节由 `.gitattributes` 钉住**)+ `src-tauri/src/lib.rs`(注册命令)。前端: `src/hooks/useOnboarding.ts` + `src/components/onboarding/FirstStepGuide.tsx`(画布空态引导卡 + 手势卡,覆盖层,`pointer-events-none`)+ `src/data/templates/builtin.ts`(「示例」演示管道,仅供「查看示例」/空状态卡使用,**不再进模板库**,文案走 i18n)+ `src/hooks/usePipelineTemplates.ts`(用户模板存储)+ `src/modules/data-preview/HomeView.tsx`(「看看示例」卡 + 三步流程条 + 渲染引导层)+ `src/app/App.tsx`(`handleLoadDemo` + 示例自动执行一次 + `showOnboardingGuide`)+ `src/components/menu/MainMenu.tsx`(置灰「执行」的 Tooltip、入口图标高亮、**帮助菜单第一行「查看示例」**)+ `src/components/setting/SettingsTabContent.tsx`(重新显示引导)。设计: `docs/design/027_first-run-onboarding.md` |
| 修改执行完成提示(027 §4.3, **P1 已实现**) | `src/components/setting/Toast.tsx`(`ToastProps.action` + 关闭按钮 + `pointer-events-auto`)+ `src/hooks/useToast.ts`(透传 action/duration)+ `src/hooks/execution/runPipeline.ts`(`finally` 里按 `pipelineFailed`/`wasCancelled` 发成功/失败 Toast;**不改**既有的 `setShowLogPanel(true)` 与进度条行为)+ `src/hooks/execution/runPipelineDeps.ts`(labels)。**不做**结果节点高亮/fitView 定位/每步成功标记(失败红框是现状 `PipelineStepNode.tsx:265-280`) |
| 修改菜单栏 / 子菜单 | `src/components/menu/MainMenu.tsx`(`MENU_PANEL` 外壳、`OPEN_UNDERLINE`、五个下拉的键盘 effect、`data-menu-trigger`)。设计与诊断: `docs/design/prototypes/054/01-menu-submenus.html` |
| 修改命令面板 | `src/modules/logs/CommandPalette.tsx` + `src/modules/logs/lib/scoreItem.ts`(排序/高亮区间)+ `src/modules/logs/lib/paletteTypes.ts` + `src/utils/pinyinInitials.ts`(生成物)+ `src/hooks/useUIState.ts` + `src/hooks/useKeyboardShortcuts.ts`(Ctrl F)。设计: `docs/design/053_command-palette.md` |
| 修改日志面板/日志落盘 | `src/modules/logs/LogPanel.tsx`(停靠抽屉)+ `src/modules/logs/lib/logGroups.ts`(分组/过滤纯函数)+ `src/hooks/useLogs.ts`(内存/落盘/回填)+ `crates/core/src/logs.rs`(append_log / read_recent_logs / prune_log_files / reveal_logs_dir)+ `crates/core/src/config.rs`(`log_retention_days` 设置)。设计: `docs/design/071_logs-panel-and-storage.md` |
| 修改管道可视化布局 | `src/modules/pipeline/FlowPanel.tsx`(主逻辑) + `pipeline/lib/layout.ts`(布局) + `pipeline/nodes/`(节点样式) |
| 修改结果表(版式 / 位置) | `src/components/layout/BottomDock.tsx`(底部抽屉: 页签、高度、最大化) + `src/modules/results/`(`ResultTable` 表格、`ResultsPanel` 链条/复制/页脚、`lib/resultTable.ts` 数值判定与文本) + `src/hooks/execution/runPipeline.ts`(500 行预览与 `steps`) + 文案 `src/i18n/translations/zh/pipeline.ts`。设计: `docs/design/084_result-table-redesign.md` |
| 修改连线方向/锚点(上下/左右连接点) | `src/modules/pipeline/lib/layout.ts`(`resolveHandles`/`handleAnchor`) + `pipeline/nodes/`(Handle 定义) |
| 修改右键连线交互/预览 | `src/modules/pipeline/FlowPanel.tsx`(`handleCutStart`/`handleCutMove`/`handleCutEnd`) + `pipeline/overlays/ConnectionVisualization.tsx`(贝塞尔渲染) + `layout.ts`(`pickStartHandle`/`buildConnectPreviewPath`/`transformBezierPath`) |
| 修改窗口标题栏 / 窗口外观 | `src-tauri/src/main.rs` 的 `setup`(**Windows** 调 `set_decorations(false)`,再用 `DwmSetWindowAttribute(DWMWA_BORDER_COLOR, NONE)` 去掉 Win11 的 1px 强调色边框,然后 `show()`;窗口在 `tauri.conf.json` 里 `visible:false` + `transparent:true`,避免原生边框闪一下、并让 CSS 圆角露出桌面) + `src/components/titlebar/TitleBar.tsx`(品牌块 / 窗口按钮) + `src/lib/platform.ts`(`usesCustomTitleBar`,UA 判定,只有 Windows 走自绘) + `src/app/App.tsx`(header 拼装) + `src/components/menu/MainMenu.tsx`(中部 spacer 的 `data-tauri-drag-region`) + `src/components/titlebar/TitleBar.tsx` 的 `useWindowDrag`(真正的拖动/双击最大化实现,见该行) + `src/index.css`(`.app-titlebar` / `.titlebar-btn`,含 `:has(button:hover)` 取消整条高亮;`.app-window` 负责窗口底色 + **8px 圆角**——Windows 窗口 `transparent:true`,圆角靠 CSS 画,但 CSS 只裁 webview,`main.rs` 的 `apply_rounded_window_region()` 用 `SetWindowRgn` 把窗口本身也裁成稍小半径的圆角(6px vs CSS 8px,避免切掉 CSS 抗锯齿边;最大化时清空),最大化时由 `html[data-window-maximized]` 取消;`transform:translateZ(0)` 让 `fixed` 弹层也被圆角裁切) + `src/main.tsx`(设 `data-custom-chrome`)。原型: `docs/design/prototypes/043/01-titlebar.html` |
| 修改菜单/快捷键 | `src/components/menu/MainMenu.tsx` + `src/hooks/useKeyboardShortcuts.ts`(分发规则) + `src/lib/shortcuts.ts`(动作、默认值与 combo 纯函数) |
| 修改快捷键绑定 / 设置里的快捷键组 | 注册表与默认值: `src/lib/shortcuts.ts`;读写: `src/hooks/useShortcuts.ts`(`get_shortcuts`/`set_shortcuts`);分发: `src/hooks/useKeyboardShortcuts.ts`;UI: `src/components/setting/ShortcutsSection.tsx` + `settingsSections.ts`(`summary: "shortcuts"`);持久化: `crates/core/src/config.rs`(`shortcuts` 一个 JSON 字符串,前端持有 schema)。设计: `docs/design/083_shortcuts.md` |
| 修改右键菜单 | `src/components/menu/ContextMenu.tsx`(菜单项 → `onSelect(QuickActionRequest)`)+ `src/modules/dialogs/quick/QuickActionDialog.tsx`(浮窗分发) |
| 修改主题/样式 | `src/index.css` + `src/components/setting/ThemeProvider.tsx` |
| 修改设置选择器样式 | `src/components/setting/SettingsTabContent.tsx` |
| 修改国际化文本 | `src/i18n/translations/` |
| 修改设置项 | `src/components/setting/SettingsTabContent.tsx`(**卡片是 `overflow-hidden`,里面的下拉必须传 `portal` + `listClassName="z-[110]"`,否则列表被裁/被弹窗盖住**) |
| 修改设置目录 / 搜索 / 行布局 | 结构: `src/components/setting/settingsSections.ts`(**唯一数据源**)+ `src/components/setting/{SettingsNav,SettingsRow,SettingsSearch,SettingsTabContent,SettingsDialog}.tsx`;搜索纯函数: `src/utils/settingsSearch.ts`;滚动联动: `src/hooks/useScrollSpy.ts`;文案: `src/i18n/translations/{zh,en}/settings.ts`。设计: `docs/design/030_settings-navigation.md` |
| 修改空白页(空状态) | `src/modules/data-preview/EmptyState.tsx`(唯一实现;示例表与管道条常量在其中)+ `HomeView.tsx` 早返回 + 文案 `src/i18n/translations/{zh,en}/common.ts`(`emptyTitle`…)+ 纸面/墨蓝变量 `src/index.css`。设计: `docs/design/032_empty-state-redesign.md` |
| 修改应用配置持久化 | `crates/core/src/config.rs` 中的 `load_config`/`save_config` 函数 |
| 修改 Batch Filter 功能 | `src/hooks/useBatchFilter.ts` + `src/modules/dialogs/command/forms/batch-filter.tsx` + `src/data/commands/index.ts` |
| 修改 Batch Convert 功能 | `src/hooks/useBatchConvert.ts` + `src/hooks/execution/`(deps 注入 `executeBatchConvert`) |
| 修改导出管道脚本 (.sh/.ps1) | `src/hooks/fileIO/useFileSave.ts` + `src/hooks/fileIO/pipelineScript.ts`(脚本内容纯函数) |
| 修改 AI 面板 UI/交互 | `src/modules/ai/AIPanel.tsx` |
| 修改 AI 反馈/澄清逻辑 | `src/modules/ai/AIPanel.tsx` + `src/services/ai/index.ts` |
| 修改 AI 提示词/意图路由 | `src/services/ai/context.ts`(`INTENT_ROUTES`/`retrieveRelevantCommands`/`buildSystemPrompt`) |
| 修改 AI 模糊匹配/同义词 | `src/services/ai/context.ts`(`fuzzyMatch`/`expandWithSynonyms`) |
| 修改 AI 纠正规则逻辑 | `src/services/ai/context.ts` + `src/services/ai/index.ts` + `src-tauri/src/ai_memory.rs` |
| 修改 AI 意图澄清逻辑 | `src/services/ai/context.ts`(`detectClarificationNeed`/`CLARIFICATION_PATTERNS`) |
| 修改 AI 大模型调用/代理 | `src-tauri/src/ai.rs`(后端代理) + `src/services/ai/api.ts`(前端调用) |
| 修改 AI 多行JSON解析 | `src/services/ai/api.ts`(`parseJSONBlock`) |
| 修改 AI 记忆持久化 | `src-tauri/src/ai_memory.rs` + `src/services/ai/index.ts` |
| 修改 AI 配置(provider/model/key) | `src/services/ai/types.ts`(常量) + `src/components/setting/SettingsTabContent.tsx`(UI) + `crates/core/src/config.rs`(持久化) |
| 修改自定义 AI provider 配置 | `src/components/setting/SettingsTabContent.tsx`(provider 选 custom 时显示 name/baseUrl/models) + `src/services/ai/index.ts`(配置读写) + `crates/core/src/config.rs`(ai_config 表持久化) |
| 修改 AI 学习数据管理 | `src/components/setting/SettingsTabContent.tsx` + `src-tauri/src/ai_memory.rs` |
| 修改命令使用文档 | `docs/AI_usage/*.md`(生成源: `scripts/generate-ai-usage-docs.ts`) / 合并版: `docs/AI/USAGE.md` |
| 修改命令帮助文档(英文) | `src/docs/cmd/*.md` |
| 修改命令帮助文档(中文) | `docs/cmd_zh/*.md` |
| 修改管道版本控制 | `src/modules/pipeline/panels/VersionControlPanel.tsx`(列表/头部/保存区/空状态/底部)+ `src/modules/pipeline/panels/VersionLogRow.tsx`(单行与展开 diff)+ `src/hooks/usePipelineVersions.ts` + `src/utils/format.ts`(`relativeStamp`)+ `crates/core/src/storage.rs`。设计: `docs/design/044_version-control-panel.md` |
| 修改数据血缘 | `src/hooks/useDataLineage.ts`(schema 快照)+ `src/modules/pipeline/panels/lib/columnLineage.ts`(推导)+ `src/modules/pipeline/panels/DataLineagePanel.tsx`(清单/路径)+ `crates/core/src/storage.rs`。设计: `docs/design/045_data-lineage-panel.md` |
| 修改血缘图渲染 | `src/modules/pipeline/panels/LineageGraph.tsx`(泳道图)+ `src/modules/pipeline/panels/LineageFullscreen.tsx`(全屏外壳) |
| 修改帮助内容 | `src/components/help/HelpContent.ts` (英文) / `HelpContentCn.ts` (中文) |
| 修改帮助菜单入口(查看示例 / 帮助中心 / 检查更新) | `src/components/menu/MainMenu.tsx`(Help 菜单,第一行为「查看示例」`onLoadDemo`)+ `src/app/App.tsx`(`onLoadDemo={handleLoadDemo}` → `openSampleTemplate(getBuiltinDemoTemplate(t))`)+ `src/data/templates/builtin.ts`+ `src/i18n/translations/{zh,en}/pipeline.ts`(`viewSample`)+ `src/__tests__/ExecuteMenu.test.tsx`(帮助菜单入口数量)。设计: `docs/design/027_first-run-onboarding.md` §4.1 |
| 修改命令帮助文档 | 运行 `node scripts/generate-help-docs.js` 重新生成 |
| 修改 Tauri 插件/权限 | `src-tauri/tauri.conf.json` + `src-tauri/capabilities/default.json` |
| 修改系统托盘/窗口行为 | `src-tauri/src/main.rs` 中的 `setup()` 和 `on_window_event` |
| 修改数据概况功能 | `src/modules/data-preview/DataProfilePanel.tsx`(面板框架/状态)+ `src/modules/data-preview/DataProfileRow.tsx`(单列与展开详情)+ `src/modules/data-preview/profileStats.ts`(解析与派生数字)+ `crates/core/src/csv.rs` 中的 `profile_csv` + `crates/core/src/storage.rs` 中的缓存函数。设计: `docs/design/prototypes/042/01-data-profile.html` |
| 修改图表功能 | `src/modules/data-preview/charts/ChartPanel.tsx`(图表渲染+拖拽+导出+图例/排序/表视图) + `src/modules/data-preview/charts/ChartPrimitives.tsx`(共享 `ChartLegend`/`ChartTooltip`) + `src/hooks/charts/processChartData.ts`(纯函数塑形 + `ChartDataIssue` 诊断 + `defaultSortFor`) + `src/hooks/execution/executeBranch.ts`(chart 分支取数,经后端 `parse_csv_text`) + `crates/core/src/csv.rs`(`parse_csv_text`) + `src/utils/format.ts`(`formatNumber`) + `src/types/execution.ts`(`TabChartState`) + `src/modules/dialogs/command/forms/chart.tsx`(ChartForm) + `src/types/xan.ts`(ChartConfig 等类型)。设计与验收: `docs/design/029_chart-readability.md` |
| 修改图表命令文档 | `src/docs/cmd/chart.md`(英文) / `docs/cmd_zh/chart.md`(中文) |
| 管道步骤复制粘贴 | `src/modules/pipeline/FlowPanel.tsx` 中的 `handleCopyStep`/`handlePasteStep` |
| 管道步骤自动连线 | `src/app/App.tsx` 中的 `handleCommandClick`(仅 AI 添加时 `autoConnect=true` 自动连线) |
| 修改表达式编辑器 | `src/components/expression/` 目录: `ExpressionEditor.tsx`(主组件) + `highlight.ts`(高亮) + `autocomplete.ts`(补全) |
| 修改函数定义/补全列表 | `src/data/functions.ts`(200+函数定义) |
| 修改拖拽交互行为 | `src/modules/pipeline/FlowPanel.tsx`(管道节点拖拽) + `src/hooks/useDraggable.ts`(通用拖拽逻辑) |
| 修改右键菜单选项/行为 | `src/components/menu/ContextMenu.tsx` + `src/modules/dialogs/quick/QuickActionDialog.tsx` + `src/modules/dialogs/quick/QuickActionShell.tsx`(定位/拖动/关闭) |
| 修改动画/过渡效果 | `src/index.css`(关键帧定义) + 各组件内联动画逻辑 |
| 修改 Toast/通知样式 | `src/components/setting/Toast.tsx` |
| 修改 Tooltip 组件 | `src/components/ui/Tooltip.tsx` |
| 修改表格列交互(重命名/右键) | `src/modules/pipeline/nodes/TableNode.tsx`(右键上报)+ `src/modules/pipeline/FlowPanel.tsx`(`tableContextMenu`)+ `src/components/menu/ContextMenu.tsx` + `src/modules/dialogs/quick/`(设计 031) |
| 修改管道节点样式 | `src/modules/pipeline/nodes/PipelineStepNode.tsx` |
| 修改切割动画效果 | `src/modules/pipeline/lib/cutGeometry.ts` + `src/modules/pipeline/overlays/CutVisualization.tsx` |
| 修改 xan.exe 解压/查找 | `crates/core/src/xan.rs` |
| 新增/修改前端测试 | `src/__tests__/` 目录 + `vitest.config.ts` + `src/test/setup.ts` |
| 测试 xan 命令参数正确性 | `src/__tests__/commands.test.ts` |
| 测试 Tauri invoke 调用模式 | `src/__tests__/invoke.test.ts` |
| 测试 Batch Filter 逻辑 | `src/__tests__/BatchFilterHooks.test.ts` |
| 测试 Batch Convert 逻辑 | `src/__tests__/BatchConvertHooks.test.ts` |
| 测试命令面板 | `src/__tests__/CommandPalette.test.tsx`(组件)+ `src/__tests__/PaletteScore.test.ts`(排序纯函数) |
| 测试右键快速操作(参数/定位/浮窗) | `src/__tests__/quickCommandParams.test.ts` · `src/__tests__/quickPosition.test.ts` · `src/__tests__/QuickActionDialog.test.tsx` |
| 测试编码转换对话框 | `src/__tests__/CsvEncodingDialog.test.tsx` |
| 修改测试 mock/setup | `src/test/setup.ts` |
| 修改 vitest 配置 | `vitest.config.ts` |
| 新增/修改 CLI 插件 | `plugins/<name>/`(独立 crate)+ `src/data/commands/index.ts`(命令定义)+ `src/modules/dialogs/command/forms/pinyin.tsx`(表单)+ `crates/core/src/plugins.rs`(后端注册)+ `src/docs/cmd/<name>.md` 与 `docs/cmd_zh/<name>.md`(帮助文档,改后跑 `pnpm generate-help`)。若要让用户能**应用内下载**它,还要:插件仓库 `easy-csv-plugins` 的 `catalog.json` 加条目 + `plugin_catalog.rs`/`plugin_install.rs`(设计 `docs/design/023_plugin-repository-and-in-app-install.md`) |
| 修改插件仓库 / 应用内插件下载(**P0 + P1 已实现**;设计 `docs/design/023_plugin-repository-and-in-app-install.md`) | 后端:`crates/core/src/plugin_catalog.rs`(取清单 + 验签 + 12h 缓存 + 防回滚 + **逐源回退**)+ `src-tauri/src/plugin_install.rs`(下载 + 校验 + 原子落盘 + 进度事件 + **取消**)+ `crates/core/src/config.rs`(下载加速前缀的读写与校验)+ `crates/core/plugin-signing.pub`(验签公钥,**支持多把**)+ `crates/core/src/plugins.rs`(`plugins` 表新增四列)。前端:`src/services/plugins/index.ts` + `src/hooks/usePluginCatalog.ts` + `src/modules/plugins/`。**清单源有两条**:GitHub release(权威)+ jsDelivr `@main`(镜像,靠 CI 把 `catalog.json` 提交回 main 才成立) |
| 修改设置里的插件区(设计 030 §11.11 起是「一插件一行」) | `src/components/setting/PluginSection.tsx`(持有目录,渲染标题行摘要 + 每插件一行 + 下载前缀行 + 卸载确认;`catalogRevision` 变化时重读清单)+ `src/components/setting/PluginEntryRow.tsx`(一个条目 = 一行)+ `src/modules/plugins/DownloadPrefixSetting.tsx`(已改成一行的下载前缀)+ `src/components/setting/{settingsSections,SettingsTabContent}.tsx`(`summary: "plugins"`；插件源跟随「更新」组唯一的 `update-source` 行,无独立插件源行)+ `src/modules/plugins/`(前端)+ `src-tauri/src/{plugin_catalog,plugin_install,plugins,config}.rs`(后端)。已支持下载/更新/卸载/打开目录/**取消下载**/**下载加速前缀**/**GitHub / Gitee 插件源(跟随更新源)**;设计: `docs/design/023_plugin-repository-and-in-app-install.md`、`docs/design/090_gitee-update-source.md` |
; **§19 M4 第三刀已落地**: 工具运行计时（菜单标题后 `● x.xs`）、格式转换关闭不取消、模板对话框（core templates storage + graph 字段）、DuckDB 表浏览（列表+前 50 行预览，依赖 DuckDB 插件）、合并工作簿 XLSX/CSV 输出格式；app 36 测通过
; **§20 M5 第一刀已落地**: 右侧设置 Sheet（分组/搜索/300ms 防抖自动保存/关闭 flush/重试/恢复默认）+ core `update.rs`（GitHub/Gitee 最高 semver 与安装包资产选择）+ 启动每日一次静默检查/手动检查与打开下载页；core 228 测 / app 40 测通过
; **§21 M5 第二刀已落地**: 设置新增快捷键分组 + `shortcuts.rs` 13 动作注册表/键帽录制/裸键拒绝/冲突提示/Esc 取消/全部恢复默认 + JSON 持久化，app 全局分发打开文件/新建标签页/执行/模板/日志/结果 6 个动作；app 45 测通过
; **§22 M5 第三刀已落地**: 表达式编辑器 Sheet（`expression/{mod,editor,functions}.rs`：tokenizer 语法底色、214 个 xan 函数补全、列补全、Tab/↑↓/Esc/点击插入、函数签名/参数提示）+ filter 卡片/简易模式 `ƒx` 入口与应用回填；app 51 测通过
; **§23 M5 第四刀已落地**: DuckDB SQL 专用编辑器（`expression/duckdb{,_data}.rs`：101 关键字/54 函数/5 表函数/8 模板、SQL 语法底色、`input`/列/函数/关键字补全、Tab/↑↓/Esc/点击、模板替换 `table_name`）+ `duckdb` 命令节点参数面板入口 + 调色板放开 duckdb；app 57 测通过
; **§24 M5 第五刀已落地**: 参照 mysql2csv 新增 `expression/overlay.rs`，DuckDB SQL 与表达式编辑器改用无边框 textarea + `App::paint` 自绘前景着色（关键字橙红/函数青绿/字符串绿/数字棕橙/input与列蓝/注释灰，含选区与光标），移除背景底色高亮；app 57 测通过
; **§25 M6 第一刀已落地**: `main.rs` 无边框+居中+640×420；`app.rs` 36px 自绘 chrome 标题栏（`.drag_window()` 拖动/双击最大化、Tauri 式菜单 文件/编辑/查看/工具/帮助/运行、右侧搜索/日志/面板/设置图标、46×36 最小化/最大化(Snap)/关闭红 hover）、紧凑标签条、左右分栏空状态与示例表、满高画布；`theme.rs` 增 `chrome/chrome_border`；`FlowState::can_undo/can_redo/undo/redo` 公开
; **§26 Ctrl+F 面板已对齐 React**: `app.rs` 顶栏改真实搜索框 + 根 stack 620px 居中浮层（14 类目录、排序搜索、↑↓/Enter/Esc 键帽页脚、点外关闭），`FlowState` palette 状态公开并移除画布内旧卡片；57+228 测通过
; **§27 标题栏再收紧**: 搜索框三段等分布局严格居中（<960px/简易模式折叠为右侧图标，面板内置 44px 查询行），删除简易/高级分段开关，点击 Easy Csv 蓝字（accent）切换模式并带 tooltip
; **§28 节点/参数面板对齐 React**: 步骤卡 220×88、去编号/参数按钮、参数胶囊 2 行、选中 accent+ring、hover/选中参数图标条；参数浮层 480px + 40 标题/52 页脚、命令 token 盒、正在编辑单参数盒、还能加 38px 列表、必填进度；快照同步
; **§29 文件工具/简易导出（2026-12-28）**: 新增 `tools/modal.rs`（宽模态 720/896 + 20% 遮罩 + 编号分区卡片 + 每帧 dialog 保活）与 `tools/simple_ui.rs`（9 个文件工具宽表单、7 个工具结构化结果卡、CSV 对比 diff 表）；`SimpleToolOutcome` 结构化结果 + `export_simple_result` 后台导出；`SimpleExportDialog`（380px、CSV/Excel 分段、CSV 分隔符下拉、只读保存位置、运行并导出）与 `build_simple_export_path`；简易预览表账本化 + 列头右键快捷操作（筛选空/非空/填充/去重/复制/删列/选列）生成简易链命令步骤；`reserialize_csv_delimiter` 支持 `\t` 别名与 BOM；修复 `tool_modal` icon_only 缺 tooltip panic、Tab 分隔符 trim 失效、转换提示缺 key；app 83 测 / core 242 测通过，实机验证宽对话框、7 工具结果页、导出 XLSX 与分号 CSV、列右键步骤
; **§30 交互细节：输入节点列操作 + 表达式/SQL 编辑器（2026-12-28）**: 输入节点列头双击内联改名（自动聚焦全选、Enter/失焦提交、Esc 取消）、待保存列名页脚 warning（列名已修改 + 保存为 rename 步骤写 `columns=…` rename 命令）、重复列名警告条与预览行高自适应；表头/数据格右键 208px 列快捷菜单（筛选…/重命名列/仅保留空值/排除空值/向下填充空值/按此列去重/复制列名/复制该列数据/删除此列/仅保留此列），按画布交互区避让底部停靠栏；`add_quick_command` 不改写高级边，`copy_column_request` 由 app 复制完整列；新增 `expression/chrome.rs` 共享编辑器补全浮层（420/28/3–6/40、caret 锚定、前缀 accent、签名、键帽、active 2px 指示条），`expression/editor.rs`/`duckdb.rs` 逐像素对齐（圆角 focus 外壳、p12 mono13 行高 22/210–330 与 p8 mono14 行高 1.5/240–400 自动高、28px 签名条当前参数 accent 下划线 + `1/N`、`--syntax-*` 色 + operator、8 模板 chip 流式工具条、Enter/Tab/↑↓/Esc 行为）；app 85 测 / core 242 测通过，实机验收列菜单/改名/失焦提交/重复警告/rename 步骤/去重步骤/数据格右键/筛选打开编辑器/补全浮层/签名条/SQL 模板与补全
