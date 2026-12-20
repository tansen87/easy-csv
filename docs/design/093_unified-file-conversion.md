# 093 · 统一文件格式转换工具（工具菜单 · 批量 · xan from/to）

> **P0 已实施 2026-12-20**
> 拍板结论：工具名「格式转换」；保留「转为 Excel」；默认输出源文件同目录；磁盘同名覆盖；取消 P0 就有；目标格式主列表包含 LaTeX / NumPy / 纯文本；Excel 只转第一个 sheet。

---

## 0. 背景

之前做文件格式转换有三条路，没有一条是「点两下」：

| 入口 | 位置 | 能力 | 问题 |
|------|------|------|------|
| 画布步骤 `from` / `to` | `src/data/commands/format.ts` | 单文件；`from` 读 xlsx/json/… → CSV，`to` 把 CSV → xlsx/json/md/html/… | 要先打开文件、再加步骤、拉线、配参数、执行 |
| 画布步骤 `batch-from` + `batch-to` | `src/data/commands/custom.ts`、`src/hooks/useBatchConvert.ts` | 批量转换 | 必须拖两个步骤并配对，参数是命令 token 形态 |
| 工具菜单专用入口 | `src/components/menu/MainMenu.tsx` | 「转为 Excel」`CsvToExcelDialog`、「合并工作簿」`MergeExcelDialog` | 只覆盖 CSV→XLSX 一个方向，且不能批量 |

## 1. 目标与拍板

- 工具菜单第二组（「转为 Excel」上方）新增「**格式转换**」（`ConvertFormatDialog`），三步完成：选文件/文件夹 → 选目标格式（源格式按扩展名自动识别）→ 点「开始转换」。
- 批量：多选文件、添加文件夹（可选「包含子文件夹」）；逐文件转换，单个失败不中断整批，结果逐条可见。
- 底层只用内嵌 `xan 0.60.0` 的 `from` / `to`：CSV→其它走 `to`；其它→CSV 走 `from`；其它→其它走 `from` → 临时 CSV → `to`；同格式跳过。
- **目标格式主列表**（9 项，全部直接点选）：Excel `.xlsx`、CSV `.csv`、JSON `.json`、JSON Lines `.jsonl`、Markdown `.md`、HTML `.html`、纯文本 `.txt`、LaTeX `.tex`、NumPy `.npy`。
- **输出**：默认写在各源文件同目录；可选「指定目录」。
- **磁盘同名文件**：直接覆盖（UI 明示「同名文件将被覆盖」；输出先写 `.part` 临时文件再 `rename`，失败不留半个文件）。
- **取消**：P0 就有（对话框运行中显示「取消」，调用 `cancel_convert(run_id)`，在当前文件完成后停下，未处理的文件标为已取消）。
- **Excel**：只转换第一个工作表（`xan from` 默认行为），界面直接注明。
- 保留既有入口：画布 `from`/`to`/`batch-from`/`batch-to`、「转为 Excel」（按行分表是 `xan to xlsx` 做不到的）、「合并工作簿」。
- 非目标：不做多文件合并；不支持 Parquet（内嵌 xan 未编译 `parquet` feature，实测报错 `not compiled with the parquet feature!`）；不做拖放（P2，窗口级拖放已用于打开标签，避免冲突）。

---

## 2. 能力矩阵（内嵌 xan 0.60.0 实测）

| 角色 | 支持的格式 |
|------|------------|
| 源（`from`） | `csv`（直通）、`xlsx`、`xls`、`xlsb`、`ods`、`json`、`jsonl` / `ndjson`、`toml`、`txt`、`npy`、`tar`、`md` / `markdown`、`raw` |
| 目标（`to`） | `csv`（经 `from` 输出）、`xlsx`、`json`、`jsonl` / `ndjson`、`md`、`html`、`latex`、`txt`、`npy` |

- 实测：`xan to xlsx/json/latex` 与 `xan from xlsx` 均可用；`to json` 会把数字列推断为 number；`from` 没有 `csv` 格式、`to` 没有 `csv` 格式，所以 CSV 方向分别走单步。
- 扩展名识别：`.csv→csv`、`.xlsx/.xls/.xlsb/.ods`、`.json`、`.jsonl/.ndjson`、`.toml`、`.txt`、`.npy`、`.tar`、`.md/.markdown`；无法识别的文件在列表里标「不支持」，不进入任务。
- 非流式格式（`to xlsx/json/md/latex` 等）需要整文件进内存（`to --help` 注明只有 `html/jsonl/ndjson/npy/txt` 可流式）；大文件执行时会占用相应内存。
- `from` 输出固定逗号 CSV；`to` 读 CSV 时需要 `-d`，后端对每个 CSV 源默认用 `csv::resolve_read_delimiter` 自动检测分隔符（兜底取应用默认分隔符）。

---

## 3. 交互（已实现）

```
┌ 格式转换 ─────────────────────────────────────────── ✕ ┐
│ ① 选择文件   [添加文件] [添加文件夹]   ☐ 包含子文件夹     │
│   ┌ 文件列表 ───────────────────────────────────────┐  │
│   │ data.xlsx   Excel            [移除]              │  │
│   │ pic.png     不支持            [移除]              │  │
│   └─────────────────────────────────────────────────┘  │
│   已选 1 个可转换文件 · Excel × 1 · 1 个不支持            │
│                                                          │
│ ② 转换到     [Excel][CSV][JSON][JSON Lines][Markdown]    │
│              [HTML][纯文本][LaTeX][NumPy]                 │
│   Excel 文件只转换第一个工作表                            │
│                                                          │
│ ③ 输出       ● 源文件同目录    ○ 指定目录 [输入框][Open]   │
│   同名文件将被覆盖                                        │
│                                                          │
│ 结果卡：进度 / 成功·失败·跳过 / 逐文件状态 / [打开输出目录][清空记录] │
│ ───────────────────────────────────────────────────────  │
│ 将转换 1 个文件 → Excel          [开始转换] / [取消]       │
└──────────────────────────────────────────────────────────┘
```

- 打开对话框时若当前标签页有输入文件，自动加入来源列表并扫描。
- 目标格式智能默认：全部是 CSV 源 → Excel；否则 → CSV；用户点过任一格式后不再自动改。
- 列表每行显示文件名、识别出的源格式（或红字「不支持」）、移除按钮；`移除` 只从本次任务排除。
- 运行中：底部显示 `当前 / 总数 · 正在转换 xxx` + 计时（`RunTimer`），按钮变为「取消」；列表逐行显示 等待 / 转换中 / 成功（`→ 输出文件名`）/ 失败（错误原因）/ 跳过 / 已取消。
- 关闭对话框：后台继续（与设计 077 一致），工具菜单该行显示 `● 计时`，完成后若对话框已关则发 toast；重开可看到正在运行的状态。
- 完成：结果卡显示 `转换完成 · 成功 N · 失败 N · 跳过 N · 耗时`，按钮「打开输出目录」（`reveal_paths`）、「清空记录」；上次结果存 `localStorage: easy-csv-convert-last`（`src/utils/convertHistory.ts`），重开时回填目标格式与输出目录并显示上次摘要。

---

## 4. 命令构造（`src-tauri/src/convert.rs`）

| 源 | 目标 | 实际调用（每文件） |
|----|------|--------------------|
| `csv` | 其它 | `xan to <fmt> <input> -o <temp> -d <分隔符> [to 选项]` |
| 其它 | `csv` | `xan from --format <src> <input> -o <temp>` |
| 其它 | 其它 | `xan from --format <src> <input> -o <tmp.csv>` → `xan to <fmt> <tmp.csv> -o <temp> -d ,` |
| 同格式 | 同格式 | 跳过（`skipped`） |

- 输出路径：`{stem}.{ext}`（`latex→.tex`、`md→.md`）；默认源文件同目录，`out_dir` 给定则写到该目录；不存在则创建。
- 原子落盘：先写同目录 `.easycsv-convert-out-<pid>-<n>.part`，成功后删除已存在的同名目标再 `rename`；失败/取消时 RAII guard 删除临时文件（中转 CSV 在系统临时目录，同样清理）。
- 源/目标同路径保护：拒绝覆盖源文件。
- 参数为数组传参，不经 shell，中文/空格路径安全。

后端命令（`src-tauri/src/lib.rs` 已注册）：

| 命令 | 作用 |
|------|------|
| `scan_convert_sources(roots, recursive)` | 扫描文件/文件夹（去重、排序、跳过符号链接目录），返回 `{ files: [{ path, name, format, supported }], warnings }`，不转换 |
| `convert_files(request, run_id)` | 批量转换。`request = { files, sourceFormat?, targetFormat, outDir?, delimiter?, toOptions }`；返回 `{ results, success, failed, skipped, cancelled, total, elapsed_ms }`；每个文件前后发 `convert-progress` 事件；单个失败只记失败继续后面的 |
| `cancel_convert(run_id)` | 置该 run 的取消标志；`convert_files` 在两个文件之间检查，停下后 `cancelled: true`，未处理文件不在 results 中（前端标「已取消」） |

取消注册表与 `pipeline.rs` 同构：`OnceLock<Mutex<HashMap<run_id, Arc<AtomicBool>>>>` + RAII guard 在函数退出时注销。

---

## 5. 改动文件

| 文件 | 改动 |
|------|------|
| `src-tauri/src/convert.rs` | 新增：扫描 / 批量转换 / 取消 / `.part` 原子写入 / 事件 / 单测（含真实 xan 集成测试，xan 缺失时跳过） |
| `src-tauri/src/lib.rs` | 注册 `convert` 模块与 3 个命令 |
| `src/modules/dialogs/file/ConvertFormatDialog.tsx` | 新增：三步对话框、文件列表、格式卡片、输出目录、进度/结果、取消、上次记录 |
| `src/utils/convertFormats.ts` | 新增：目标格式表（含 LaTeX/NumPy/纯文本）、格式显示名、扩展名映射 |
| `src/utils/convertHistory.ts` | 新增：`easy-csv-convert-last` 读写/清除（输出路径上限 100 条） |
| `src/components/menu/MainMenu.tsx` | 工具菜单第二组新增「格式转换」行 + 运行计时 |
| `src/hooks/useToolRuns.tsx` | `ToolId` 增加 `"convertFormat"` |
| `src/hooks/useUIState.ts` | `showConvertFormat` / `convertFormatInitialInput` |
| `src/app/App.tsx` | 工具菜单回调（当前标签输入文件为初始来源）+ 渲染对话框 |
| `src/i18n/translations/{types.ts,zh/dialog.ts,en/dialog.ts}` | 新增格式转换文案键 |
| `src/__tests__/ConvertFormatDialog.test.tsx` | 新增：10 例（默认目标/切换目标、不支持项与移除、拒绝启动、添加文件与递归重扫、指定目录、取消、错误映射、上次记录与清除、进度事件订阅） |
| `src/__tests__/convertFormat.test.ts` | 新增：7 例（目标格式表、扩展名、历史记录往返/脏数据/上限/清除） |
| `src/__tests__/ExecuteMenu.test.tsx` | Mock 的 MainMenu props 补 `onOpenConvertFormat` |

---

## 6. 与现有入口的关系

- **「转为 Excel」保留**：CSV→XLSX 的按行分表（多 sheet、重复表头、忽略引号、flexible、skiprows）是 `xan to xlsx` 做不到的（固定单 sheet `Sheet1`）；「格式转换」做常规单 sheet 转换，超过 Excel 行上限时按失败返回 xan 错误。
- **「合并工作簿」保留**原位（多簿合并 ≠ 格式转换）。
- **画布 `from`/`to`/`batch-from`/`batch-to` 保留**，未改动。

---

## 7. 验证

- 后端：`cargo test convert:: --lib` —— 11 例通过（格式识别/别名、目标扩展名与输出路径、`from`/`to` 参数拼装、递归扫描与不支持标记、同格式跳过与未知格式失败、取消短路、guard 注销；以及 xan-gated 集成用例：CSV→JSON、CSV→XLSX→CSV、JSON→XLSX 批内失败隔离）。
- 前端：新增 17 例通过；`pnpm typecheck`、`pnpm lint`（0 error）、`pnpm check:index`、全量 `pnpm test` 通过。

## 8. 后续（P1 / P2）

- P1：高级选项（CSV 分隔符强制、JSON 输出 `--nulls/--omit/--strings/--sample-size`、Markdown `--limit`、纯文本 `--select`）、失败项复制、多文件拖拽到对话框。
- P2：拖放文件到工具菜单直接打开、`.gz` 源、与「转为 Excel」入口收敛（需拍板）、多次转换历史、所有 sheet 展开（当前已拍板只转第一个 sheet）。