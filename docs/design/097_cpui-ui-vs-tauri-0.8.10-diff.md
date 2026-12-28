# 097 · CPUI 原生 UI 与 Tauri v0.8.10 UI 差异清单

> 后续二次核对与剩余项见 `098_cpui-ui-vs-main-alignment.md`（本文中部分 ◐/⏳ 标记已在 098 中更新）。

> 基线：**Tauri UI = tag `v0.8.10`**（commit `b3ed213`，前端 `src/**` 与 `src/index.css`）；
> **CPUI UI = `cpui` 分支**（起点 `2f65f9f`，含本次 UI 对齐改动）。
> 对比方式：逐屏对照 v0.8.10 的 React 组件 / Tailwind class / CSS token 与 `crates/app/src/**` 的 CPUI 绘制代码；
> 状态：✅ 本轮已改　◐ 部分完成　⏳ 待后续批次。
>
> 性质说明：CPUI 原生壳目前是「主工作台 + 文件工具 + 设置 + 编辑器」的子集（M0–M6），
> 因此部分差异属于**功能未迁移**而非单纯样式不一致；本文只记录 UI 可见差异，不把功能缺口混进样式项。

---

## 0. 总览

| 区域 | 差异数 | 本轮处理 | 剩余重点 |
|---|---|---|---|
| 主题与设计 token | 13 | ✅ 全部对齐（oklch → hex） | accent 8 套预设（设置内）⏳ |
| 标题栏 / 菜单栏 / CommandBar | 12 | ◐ 品牌色、菜单样式、查看菜单移除、图标按钮、搜索框 | 菜单项功能缺口、运行 per-tab 菜单、active 下划线/错误点 |
| 文件标签条 | 7 | ◐ 选中态/徽标吃药丸样式 | 悬浮在画布上、重命名、运行进度读数、去掉「+ 新建标签页」 |
| 空状态 | 9 | ◐ 双列尺寸/纸张表/管道页脚/快捷键提示/GitHub 链接 | 导入工作流链接、最近文件、分割线 |
| 工作区 / 画布 | 14 | ◐ 全出血暖底、22px 点阵、边线无箭头、左下状态纯文字 | 画布工具竖栏、画布菜单、多选条、手势图例、首步引导、输入表节点 |
| 底部停靠栏 | 11 | ◐ 底色/顶部 2px 强调线/标签药丸/关闭图标/260px | 视口级浮层、最大化、拖拽调高、结果 meta、分支时间线 |
| 右侧 ViewDock | 8 | ◐ 贴右无卡片 + 1px 左边线 + 40px 图标栏 + 顺序对齐前三项 | AI 面板、拖拽调宽、各面板内部重排 |
| 简易模式 | 8 | ✅ 整页重排、账本预览表、步骤卡/运行条、导出确认、列右键快捷操作 | 分页/横向列滚动等细节 |
| 设置对话框 | 11 | ◐ 新增「常规」组（语言/外观），查看菜单功能迁移至此 | 居中模态外壳、9 组目录、8 套主题色、分组卡片、底部浮条 |
| 工具 / 文件对话框 | 7 | ✅ 宽模态外壳、分区卡片、目标格式卡片、7 个工具结构化结果页、批量筛选/合并 CSV | 个别视觉细节微调 |
| 命令面板 / 编辑器 | 5 | ✅ 表达式/SQL 编辑器逐像素对齐（共享 chrome、签名条、模板 chip、补全浮层、`--syntax-*` 前景色） | — |

---

## 1. 主题与设计 token（`src/index.css` ↔ `crates/app/src/theme.rs`）

v0.8.10 的设计体系是**中性页面 + 暖纸画布**：页面/卡片是纯白（暗色为暖石墨），暖纸灰只用于画布、空状态表和窗口壳。
原 CPUI 主题把「暖色纸面」直接铺到了页面底色（`#F4F0E6` / `#191815`），整体偏黄、暗色层级也不对。

| 项 | Tauri v0.8.10（`src/index.css`） | CPUI 修改前 | 本轮处置 |
|---|---|---|---|
| `--background` 亮 | `oklch(1 0 0)` = `#FFFFFF` | `#F4F0E6` 暖米色 | ✅ `#FFFFFF` |
| `--card` / `--surface` 亮 | `oklch(1 0 0)` = `#FFFFFF` | `#FFFDF8` | ✅ `#FFFFFF` |
| `--foreground` 亮 | `oklch(0.145 0 0)` ≈ `#0A0A0A` | `#1F2937`（冷灰蓝） | ✅ `#0A0A0A` |
| `--muted` / `--muted-foreground` 亮 | `#F5F5F5` / `oklch(0.52 0 0)` ≈ `#696969` | `#EAE6DC` / `#6B7280` | ✅ `#F5F5F5` / `#696969` |
| `--border` 亮 | `oklch(0.922 0 0)` ≈ `#E5E5E5` | `#D3CCBE` | ✅ `#E5E5E5`（strong `#D4D4D4`） |
| `--brand` 亮 | `oklch(0.42 0.055 250)` ≈ `#354F6A`（墨蓝） | `#34567C` 偏蓝 | ✅ `#354F6A`（hover/active 派生） |
| `--destructive` 亮 | `oklch(0.577 0.245 27.325)` ≈ `#E7000B` | `#DC2626` | ✅ `#E7000B` |
| `--success` / `--warning` 亮 | `#3F774D` / `#956725` | CPUI 默认色 | ✅ 显式写入 |
| 暗色 `--background` / `--card` | `oklch(0.185 0.004 85)` ≈ `#131311` / `oklch(0.235 0.004 85)` ≈ `#1F1E1C` | `#191815` / `#23211D` | ✅ `#131311` / `#1F1E1C` |
| 暗色 `--muted` / `--muted-foreground` | `#2F2E2C` / `#AAA9A6` | `#2C2A25` / `#A8A296` | ✅ 对齐 |
| 暗色 `--brand` / `--destructive` | `#A0BBD3` / `#FF6467` | `#6D9EEB` / `#F87171` | ✅ 对齐 |
| `--popover` 暗色 | `oklch(0.27 0.004 85)` ≈ `#272624`（比 card 亮一档） | 浮动面沿用 surface | ✅ 新增 `theme::popover()`，参数浮层先用 |
| `--canvas-bg` / `--paper` | 亮 `#F5F3EF` / `#FFFDFA`；暗 `#181714` / `#201E1A` | 无独立 token，画布直接用 `background` | ✅ 新增 `theme::canvas()` / `theme::paper()` |
| `--canvas-dot` / `--flow-line-color` | 前景 16%（暗 12%）/ 亮 `#888682`、暗 `#94928E` | 点=`border` 55%，线=`muted_foreground` 72% | ✅ 新增 `theme::canvas_dot()` / `theme::flow_line()` |
| `--chrome` / `--chrome-border` | 画布底混前景 3.5% / 品牌 14%（暗：前景 12%） | `background` 混前景 / `border` 混 `background` | ✅ `theme::chrome()` 改用 `canvas()`；边框改品牌/前景混色 |
| `--radius` | 0.625rem = 10px；按钮/标签用 6px/5px | `radius=8, sm=5, lg=12` | ✅ 调整为 `6 / 4 / 10` |

派生差异：原生控件（按钮、输入框、下拉、复选框等）全部使用 `Theme` token，改 `theme.rs` 后自动跟随；
但 CPUI 的 `Theme` 没有 `popover` / `canvas` / `paper` 字段，所以这三类由 `theme::*` 辅助函数提供，新代码需显式调用。

---

## 2. 标题栏 / 菜单栏 / CommandBar

参考：`src/app/App.tsx:1931-2093`、`src/components/menu/MainMenu.tsx`、`src/components/menu/ViewModeSwitch.tsx`、`src/modules/logs/CommandBar.tsx`、`src/index.css:909-981`。

| # | 项 | Tauri v0.8.10 | CPUI 修改前 | 状态 / 本轮处置 |
|---|---|---|---|---|
| 2.1 | 品牌文字切换模式 | `Easy Csv` 12px semibold；**简易=amber(warning)，高级=ink(primary)**；hover 对应 /10；切换后发 Toast 公告模式名 | 固定 `accent` 13px medium，无 Toast | ✅ 按模式取 warning/accent + 对应 hover，切模式弹 2s Toast（`mode_simple`/`mode_advanced`） |
| 2.2 | 菜单触发按钮 | `px-3 py-1.5 text-xs font-medium`，**primary 墨蓝字**，hover `bg-primary/10`，展开 `bg-primary/12` | `ui.button(...).ghost().small()`（默认前景色，CPUI ghost 样式） | ◐ 新增 `menu_trigger()`：accent 12px medium、`px(12) h(26) rounded(6)`、hover accent/10；**展开态高亮未做**（拿不到菜单 open 状态） |
| 2.3 | 菜单结构 · 文件 | 打开 / 新建标签页打开 / 模板 ─ **保存管道(Ctrl S) / 导入工作流(Ctrl I) / 导出工作流(Ctrl E)** | 打开 / 新建标签页 / 模板 | ✅ 已加保存/导入/导出三项（`workflow.rs`，`.ps1/.sh` 与 `.easycsv-flow.json` 双格式导入；无步骤时置灰）；「新建标签页打开」改为选文件开新标签 |
| 2.4 | 菜单结构 · 编辑 | 撤销 / 重做 | 同 | ✅ 一致（仅快捷键展示样式随 CPUI 菜单） |
| 2.5 | 菜单结构 · 查看 | **不存在**（视图面板在右侧图标 + 竖栏；外观/语言在设置「常规」） | 多一个「查看」菜单（4 面板 / 日志 / 结果 / 外观 / 语言） | ✅ 移除菜单；外观/语言/主题色在 `设置 → 常规` 并持久化到 config.db，重启恢复 |
| 2.6 | 菜单结构 · 工具 | 对比 / 编码 / 分离 / 清洗 / 拆行 / **批量筛选** / 按组枚举 ─ 合并 CSV / 格式转换 / 转 Excel / 合并工作簿 | 对比 / 编码 / 分离 / 清洗 / 拆行 / 按组枚举 ─ 格式转换 / 转 Excel / 合并工作簿 ─ 模板 / DuckDB 数据表 | ✅ 已补「批量筛选」「合并 CSV」并调整顺序（对比/编码/分离/清洗/拆行/批量筛选/按组枚举 ─ 合并 CSV/格式转换/转 Excel/合并工作簿）；「模板」「DuckDB 数据表」为原生额外项（React 无） |
| 2.7 | 菜单结构 · 帮助 | 查看示例 / **帮助中心** / **报告问题** / 检查更新（带当前或新版本号 + 绿点）/ **关于** | 打开示例 / 检查更新 | ✅ 已加帮助中心（简洁原生对话框）、报告问题（GitHub issues）、关于（版本号/GitHub）；检查更新项带当前或新版本号（绿点仍 ⏳） |
| 2.8 | 运行入口 | 菜单栏「运行」为**按标签页菜单**：当前标签置顶 + 分隔线，分组 运行中/排队中/准备中/空闲，多分支打开 BranchPicker，底部并发提示 + Ctrl R 键帽；无文件步骤时置灰 | 直接运行的 ghost 按钮，无菜单 | ◐ accent 文字触发器点击仍直接运行（运行中灰字）；**右侧新增 ChevronDown 运行菜单**：运行当前标签页 / 运行并导出（运行结束后打开导出对话框）/ 运行所有空闲标签页（按并发上限排队）/ 分隔线 / 取消当前运行，按可用状态禁用；按标签页分组、BranchPicker、并发提示与 Ctrl R 键帽仍 ⏳ |
| 2.9 | 右侧图标组 | 搜索（窄屏折叠）、底部面板 `PanelBottom`（日志错误红点）、侧边栏 `PanelRight`（**直接打开版本面板**）、设置 `Settings`；均为 28px、**primary 色**、hover primary/10、激活 primary/12 + **底部 12×2 下划线** | 日志用 `FileText` 图标；右侧面板切「概览」；默认 ghost 灰；无激活态 | ◐ 换图标 + 改 `title_icon_button()`（accent 16px、hover/wash、激活 wash）、侧边栏改切版本面板；**已加激活态底部 12×2 下划线与底部面板日志错误红点**；结果未读点见 6.8 ✅ |
| 2.10 | CommandBar 位置与宽度 | 绝对居中；`width: clamp(180px, 100vw - 760px, 420px)`；top 5px，高 26px | 固定 320px | ✅ `(窗口宽度 - 760).clamp(180, 420)` |
| 2.11 | CommandBar 外观 | `rounded-[7px] pl-2.5 pr-1.5 gap-2`；打开 `border-primary/40 + 0 0 0 2px brand-soft`；空闲 `border-foreground/12 hover:foreground/20`；右侧 `Ctrl F` 键帽 | 320px 固定、无键帽、无 ring、打开边框 accent 45% | ◐ 圆角/内边距/边框/`Ctrl F` 键帽/宽度 clamp 已对齐；**命令面板打开时 CommandBar 增加 2px accent/12 外环**（打开 border accent/40）；CPUI `Style` 无 hover 级联（空闲 hover 边框提亮未做） |
| 2.12 | 窗口按钮 | 46×行高、10px 细线字形；默认 muted-foreground，hover 前景 7%、按下 13%；关闭 hover `#C42B1C` / 按下 `#B0261A` 白字；整条标题栏 hover 空白处 `--chrome-hover` | 自绘关闭按钮（已对齐红底）；最小化/最大化用 CPUI ghost 按钮；无空白 hover、无标题栏整体 hover | ◐ 关闭按钮与尺寸已对齐；其余为 CPUI 原生按钮样式，差异细微 ⏳ |

---

## 3. 文件标签条

参考：`src/modules/data-preview/HomeView.tsx:559-759`、`src/index.css:1009-1026`。

| # | 项 | Tauri v0.8.10 | CPUI 修改前 | 状态 / 本轮处置 |
|---|---|---|---|---|
| 3.1 | 位置 | **不使用独立行**：绝对定位在画布内 `left-2 right-2 top-9`，与画布重叠悬浮（高 36px 行） | 标题栏下方独立 32px 行，画布从行下开始 | ✅ 改为画布 stack 内绝对悬浮（left/right 8、top 0、h 36、pt 4、内边距 6，标签从窗口左 14px/top 4px 开始），空状态不显示；简易模式顶部预留 42px；底栏最大化上限同步为窗口高−37（标题栏 36+1px 分隔线） |
| 3.2 | 标签高度/宽度 | `h-6`（24px），`max-w-[220px]`，`pl-[9px] pr-1 gap-1.5`，圆角 `rounded`(4) | `h-6 px-9 gap-4 rounded-4` | ✅ 基本一致（padding 调整为 9/4、gap 6、radius 5） |
| 3.3 | 选中态 | `.tab-selected`：品牌 12% 混 card + 1px 阴影；暗色 14% + 内嵌品牌 30% 1px 环；文字品牌色 medium | surface 混 accent 10%、无阴影/环 | ✅ 12%/14% + 阴影/环 + medium |
| 3.4 | 未选中/hover | 透明底、muted-foreground；hover `bg-accent/50` + 前景色 | 透明底 muted；无 hover | ◐ 透明底 + muted-foreground；未选中 hover 使用 accent/10 底色近似 React `bg-accent/50`（CPUI 无 accent 语义色，hover 文字前景色未变） |
| 3.5 | 运行徽标 | 标签内**药丸**：运行中 `bg-primary/10 text-primary` + 旋转点；排队 `bg-muted`；完成 `success-soft`；失败 `destructive/10`；无运行时不显示 | 标签文字后拼 `" · 运行中"` / `" · 排队中"` | ◐ 改为独立药丸（运行中 accent 10% + accent + **9px 旋转 Spinner**；排队 muted + muted-foreground）；运行结束后在标签内显示成功/失败状态圆点（success/danger + tooltip）；完成/失败态未做成药丸底色 |
| 3.6 | 关闭按钮 | 14px X 图标，muted-foreground/50，hover 前景；单标签也在 | CPUI `ui.button("×").small().ghost()` 单独占位 | ◐ 移入标签容器内并改为 Close 图标 small ghost icon_only 按钮（带 tooltip）；仍仅多标签时显示，透明/尺寸细节未完全对齐 |
| 3.7 | 重命名 / 新建 / 右侧读数 | 右键（或双击）标签进入 120px 输入框重命名；**无「+ 新建标签页」按钮**（走文件菜单 / Ctrl N）；标签条右侧只有运行读数（`分支 x/y`、状态药丸、计时、取消、另有 N 个运行中） | 无重命名；有「+ 新建标签页」ghost 按钮；另有 4 个面板快捷按钮（版/概/量/缘）；无运行读数 | ◐ 已移除「+ 新建标签页」与 4 个面板快捷按钮；标签条右侧已有运行计时/排队 + 取消；**新增双击标签进入 120px 内联输入重命名（Enter 提交、Esc 取消）**；分支 x/y 读数 ✅（运行中标签药丸与右侧读数显示当前/总分支） |

---

## 4. 空状态

参考：`src/modules/data-preview/EmptyState.tsx`、`src/index.css`（`--paper` / `--paper-rule` / `--empty-warn` / `--empty-ink`）。

| # | 项 | Tauri v0.8.10 | CPUI 修改前 | 状态 / 本轮处置 |
|---|---|---|---|---|
| 4.1 | 整体栅格 | `max-w-[928px]`，两列 `412px / 452px`，`gap-16`（64px），整页垂直居中 | `w(860)`，`360 / 430`，gap 36 | ✅ `gap(64) 412 / 452` |
| 4.2 | 标题 | 28px medium，行高 1.25，字距 -0.015em，mt-3 | 25px medium | ✅ 28px / 行高 35 / 字距 -0.4 |
| 4.3 | 副标题 | 14px 行高 24，`max-w-[25rem]`，最多 2 行 | 13px，无宽度限制 | ✅ 14px 行高 24，宽 400，`line_clamp(2)` |
| 4.4 | 主次按钮 | `size="lg"` + `px-5 text-[13px]`（打开文件 primary / 看看示例 outline） | 默认尺寸 primary / outline | ✅ 改 `.large()`（CPUI 40px 高，与 lg 一致） |
| 4.5 | 快捷提示行 | `导入工作流` 文字链接 · 竖线 · `[Ctrl F] 添加操作 [Ctrl O] 打开 CSV` 键帽 | 一行纯文字 `Ctrl O 打开 CSV · Ctrl F 命令面板` | ✅ 已加「导入工作流」链接按钮 + 竖线 + Ctrl F/Ctrl O 键帽（点击直接弹工作流导入对话框） |
| 4.6 | 额外调试行 | 无 | 多一行 `配置已加载 \`,\` · config.db` | ✅ 删除 |
| 4.7 | 示例表容器 | `rounded-[14px] border bg-paper shadow-[0_1px_2px_rgba(0,0,0,.05)]`（暗色无阴影） | `surface` 底、固定 `430×268`（放不下页脚） | ✅ `paper` 底、不固定高、暗色无阴影 |
| 4.8 | 示例表内容 | 表头 32px（列 24/84/48/48/剩余，gap 10）；行高 28、13px；日期/地区/品类为 muted-foreground，序号/金额等宽右对齐；第 8 行空金额高亮 `empty-warn/10`，显示 `-`；**页脚 40px**：`search → dedup → groupby` 药丸 + 右侧 accent `地区 → 5 行`；表下 caption `示例销售数据 219 行 · 第 8 行金额为空, 会被 search 去掉` | 表头 `# 日期 地区 品类 金额`；日期等宽前景色；行高 29；固定 268 高**无页脚**；无 caption | ✅ 列宽/字号/颜色/高亮/`-`/页脚管道条/caption 全部补齐 |
| 4.9 | 最近文件 / GitHub | 有最近文件列表（最多 5 条，h-9 行，序号/文件名+路径/时间）；右下角 GitHub 图标 + 「在 GitHub 上给个星」 | 无最近文件；无 GitHub 链接 | ✅ 已接 `data/recent-files.json`（兼容 Tauri 的 `{path,name,openedAt}` 格式与 10 条上限）：左列「最近文件」显示最多 5 条、点击打开并刷新时间、缺失文件自动移除并 Toast；打开文件/新标签页打开/导入工作流输入文件都会写入最近列表；GitHub 链接保留文字形式 |

---

## 5. 工作区与画布

参考：`src/modules/data-preview/HomeView.tsx:441-783`、`src/modules/pipeline/FlowPanel.tsx:1259-1647`、`src/modules/pipeline/nodes/PipelineStepNode.tsx`、`TableNode.tsx`。

| # | 项 | Tauri v0.8.10 | CPUI 修改前 | 状态 / 本轮处置 |
|---|---|---|---|---|
| 5.1 | 工作区底色 | 左侧主区整块 `bg-canvas-bg`（暖纸灰），无卡片边框、无 12px 外边距 | 白色页面 + `p(12)` + 圆角 12 描边卡片 | ◐ 高级模式去掉外边距与圆角边框、工具栏行与画布统一 `theme::canvas()`；标签条已改为悬浮在暖色画布上，仅底部停靠栏保留自身表面 |
| 5.2 | 画布点阵 | React Flow `Background Dots`：gap 22、size 2（直径）、颜色 `--canvas-dot`（前景 16%/暗 12%） | gap 24、半径 0.8、`border` 55% | ✅ gap 22、半径 1.0、`canvas_dot` |
| 5.3 | 连线 | 三次贝塞尔，`--flow-line-color`，1.5px，**无箭头** | `muted_foreground` 72%、1.6px、终点三角箭头 | ✅ `flow_line`、1.5px、去掉箭头（并删除 `draw_arrow`） |
| 5.4 | 画布操作栏 | **无外部工具栏**。左侧垂直浮动工具条（select / pan 二选一、交换鼠标键、更多菜单：整理/适应/缩放% (读当前 zoom)/锁定/手势图例/画布点阵） | 画布上方固定 44px 横排：添加步骤 / 平移 / 框选 /（右）运行 / 取消+计时 / 导出 CSV / 查看结果或源 | ✅ 已移除顶部 44px 工具栏改为左侧 34px 浮动竖栏（框选/平移/锁定/分隔/More：整理画布/适应/重置缩放/交换鼠标键/点阵/手势提示）；运行计时与取消在标签右侧；导出在结果区 meta |
| 5.5 | 画布状态 | 左下 `N steps │ ● 未保存/已保存 │ 相对时间`（纯文字 11px，随停靠栏高度上移）；无缩放徽标 | 左下 `step · 手势提示` 圆角药丸；右下缩放 `100%` 圆角药丸 | ◐ 提示与缩放改为无底纯文字，左下显示「N 步 │ 手势提示」；未保存/已保存+相对时间、随停靠栏上移 ⏳ |
| 5.6 | 运行进度 | 画布顶 36px 处 2px 进度轨（完成 success / 进行 accent / 失败 danger，扫光动画），标签右侧读数；成功 2.5s 后淡出，失败保留 | 无画布进度轨 | ◐ 画布顶边 2px 状态轨按 `run_state` 着色：运行中 accent/75、成功 success、失败 danger（画布位于标签条下方，等效 React top-36）；扫光动画、成功 2.5s 后淡出（当前一直保留）仍 ⏳ |
| 5.7 | 首步引导 | `FirstStepGuide`：空画布文字卡（添加步骤/问 AI/看示例/不再提示），指向命令搜索 | 无 | ✅ 空画布显示居中引导卡：标题/说明 + 添加步骤（打开命令面板）、打开示例数据、不再提示（`hide_first_guide`）；无 AI 入口 |
| 5.8 | 手势图例 | 左下 / 右下键帽提示，随键盘/工具状态切换，可开关（默认开） | 无 | ◐ 左下已有纯文字手势提示；画布 More 菜单/右键菜单可切换「显示手势提示」（`show_legend`）；**提示文案随状态切换：锁定 → 解锁提示、交换鼠标键 → 左键连线右键平移、框选工具 → 左键框选提示、其余为默认提示**；键帽图形未做 |
| 5.9 | 多选浮条 | 底部居中：`N 项 │ 复制 Ctrl C │ 删除 Del` | 无 | ✅ 选中 ≥2 个步骤时画布底部居中浮条显示 `N 项 │ Ctrl C 复制 · Del 删除`（随停靠栏高度上移） |
| 5.10 | 画布/节点右键菜单 | 画布右键菜单（整理/适应等）；表格节点列头右键快捷操作（筛选空值/非空/补位/删列/仅保留等）；节点多选切刀 | 仅支持连线/切刀手势，无右键菜单 | ◐ 右键「无拖动点击」改为上下文菜单，右键拖动仍保留连线/切刀手势（`secondary_press_flow` 判断位移 > 4 flow 单位）：画布菜单 整理画布/适应画布/重置缩放/分隔/显示点阵/手势提示/锁定画布/交换鼠标键（带 ✓ 勾选），步骤节点菜单 重命名/创建副本/删除步骤；Esc/点击菜单外关闭；**输入节点列头/数据格右键打开 208px 列快捷菜单**（筛选…/重命名列 ─ 仅保留空值/排除空值/向下填充空值 ─ 按此列去重 ─ 复制列名/复制该列数据 ─ 删除此列/仅保留此列），菜单按画布交互区（避让底部停靠栏）钳制，点击外部/Esc 关闭；即时动作经 `FlowState::add_quick_command` 生成已填参命令节点且不改写高级边；复制整列数据经 `copy_column_request` 交 app 读取完整行数据写剪贴板 |
| 5.11 | 输入节点 | `TableNode` 500px 宽：文件名标题 + 行号列 + 真实前几行表格 + 页脚 `文件名 / N 行 × M 列`，列头可右键/改名 | 小卡片：文件名 + `CSV` 徽标 + `N 行 × M 列 · 分隔符 x` | ✅ 500×236 表格节点：文件名标题 + CSV 徽标、`#` 行号 + 表头 + 前 5 行真实数据（超过 5 列显示 `+N`）、页脚 `文件名 / N 行 × M 列 · 分隔符`；**列头双击进入内联改名**（自动聚焦全选，Enter/失焦提交、Esc 取消）；表头/数据格右键打开列快捷菜单；待保存改名时页脚切为警告色「列名已修改」+「保存为 rename 步骤」（写 `rename` 命令并清空待保存），重复显示列名时在页脚上方显示警告条 `重复列名：name(n)`（预览行高自适应压缩以保持 236px 卡片） |
| 5.12 | 步骤节点 | 220px 卡片、标题 + 参数胶囊、选中 accent 边框+ring、hover/选中上方图标条（**参数 / 重命名 / 更多**）；运行中/错误/成功边框状态 | 220px 卡片 + 胶囊 + 参数图标（已对齐 M6 第四刀）；动作条只有参数；无运行状态描边 | ✅ 主体已对齐：220px 卡片 + 参数胶囊 + 标题（优先 `FlowNode.label`，否则命令名）；动作条三键完整（参数 / 重命名（Edit，内联输入 Enter 提交 Esc 取消，随 graph_json 持久化/复制粘贴携带）/ 更多（…，创建副本/删除步骤））；**`RunVisualState` 执行状态描边：运行中 accent / 成功 success / 失败 danger，Idle 回落选中/hover 边框** |
| 5.13 | 参数浮层 | 480px、token 盒/正在编辑/还能加/必填页脚；暗色 `bg-popover`；可拖标题栏移动；帮助按钮 | 已对齐（M6 第四刀）；暗色仍用 `surface`；无拖动/帮助 | ✅ 暗色底改 `theme::popover()`（#272624）；**标题栏可拖动移动浮层**（`FlowState.panel_offset/panel_drag`，Grab/Grabbing 光标，偏移锚定默认锚点并限制在画布内，切换节点重置）；**标题栏新增 Help 图标按钮（`FlowState.help_request` → 应用打开帮助中心对话框）**；参数帮助为通用帮助内容，非逐命令文档锚点 |
| 5.14 | 命令面板 | 620px 居中 top 42；目录 14 类 + 末尾「当前管道/最近文件/标签页」分组；匹配字符高亮；鼠标悬停跟随 | 620px 居中、14 类目录 + 搜索 + 键帽页脚；无附加分组/高亮/hover | ◐ 主结构已对齐；**已加目录末尾「当前管道(15)/最近文件(16)/标签页(17)」分组**（空查询全量、搜索时也参与匹配；步骤选择会选中并居中节点、最近文件打开、标签页切换）；**鼠标悬停跟随选中**；匹配字符高亮 ⏳ |

---

## 6. 底部停靠栏（BottomDock，设计 084）

参考：`src/components/layout/BottomDock.tsx`、`src/modules/results/ResultsPanel.tsx`、`src/modules/logs/LogPanel.tsx`。

| # | 项 | Tauri v0.8.10 | CPUI 修改前 | 状态 / 本轮处置 |
|---|---|---|---|---|
| 6.1 | 外壳形态 | **fixed 视口级浮层**：`left:0; right: rightInset; bottom:0; height`，`bg-canvas-bg`，`border-x`，无圆角，`shadow-lg`；`rightInset` 避开右侧 ViewDock | 画布下方列内的一张圆角 10 描边卡片（`surface` 底，高 232，`p(10)` 内边距） | ◐ 改为贴底 `canvas-bg`、260px 高、无圆角描边；仍是**列内**而非视口浮层（位于右侧 ViewDock 左侧，视觉等价于 rightInset 内） |
| 6.2 | 顶部强调线 | 2px `bg-primary/40` 贯穿全宽 | 无 | ✅ 2px `accent.alpha(0.40)` |
| 6.3 | 头部 | 32px 行 `px-2 gap-2`；左侧 Tab 药丸（`h-24 rounded-5 px-2 text-11.5`，选中 `.tab-selected` + count 等宽 9.5px）：日志、运行中分支、结果各占 tab；右侧 meta 槽 + 最大化按钮 + 关闭 X（ghost 28px 图标） | 上方独立一行：大号 `small/primary`/`outline` 按钮「日志 N / 结果 N / 运行 N」+ 右侧「收起/展开」文字按钮；卡片内部无头部 | ✅ 头部移入外壳：药丸 tab + count、选中态 wash/环/阴影、hover、右侧运行中 spinner 提示 + 关闭图标 ⏳ 最大化按钮未做 |
| 6.4 | 高度与调高 | 默认 260，最小 160，顶部 5px 拖拽手柄（hover primary/15）；记住高度（`panelStates.logPanel`），可最大化到标题栏下 56px | 固定 232，不可拖拽/最大化/记忆 | ◐ 默认 260；顶部 5px 拖拽手柄（160..最大高度）、最大化/还原已实现；**高度/开关/最大化状态与 ViewDock 宽度由 `panel_state.rs` 持久化到 `data/panel-state.json`，启动恢复** |
| 6.5 | 日志标签页 | `LogPanel embedded`：过滤控件**portaled 进头部 meta 槽**；级别/范围/搜索/清空/导出/打开日志目录/历史；级别色与 tab 徽标；行内时间/标签页/复制 | 日志内容区自己的工具栏：范围切换按钮 + 级别下拉 + 搜索框 230px + 「日志已持久化」提示；表格 4 列（72/56/116/620） | ◐ **范围切换 / 级别下拉 / 搜索框（150px）/ 复制 / 清空 / 导出（写入 `data/logs/export-*.log` 并 Toast 路径）/ 历史（切换到「运行」tab）/ 打开日志目录（FolderOpen 图标）已托管到停靠栏头部 meta 槽**；正文保留日志表，**级别列按 INFO 灰 / WARN accent / ERROR danger 着色并加粗告警与错误**；**双击（或表格聚焦时 Enter）日志行可把整行按制表符分隔复制到剪贴板**；行内标签页徽标复制 ⏳ |
| 6.6 | 结果标签页 | 每个分支一个 tab（`result:i`），标签文字含分支与行数；头部 meta：分支序号徽标 + `01 › 02 › 03` 链 + `N 行 × M 列`（截断提示）+ **复制 CSV 按钮 + 格式下拉（CSV / Markdown）**；错误为 danger 描边卡片 | 单个「结果 N」tab；内容区顶部行数徽标 primary + 耗时 + 查看源/结果按钮；错误仅在正文显示 | ◐ 结果区新增 `01 step › 02 step` 步骤链、`N 行 × M 列 · 耗时` meta、截断提示、**复制按钮 + 下拉（CSV / Markdown，经 `ui.copy_text` 写入剪贴板，CSV 优先原始输出否则由表格序列化）**、**错误卡片（danger 7% 底 + 32% 描边 + 标题/错误正文/重跑提示；覆盖 run_error、执行失败、parse_error）**；**分支多 tab ✅**（每分支一个页签，带 ✓/✗/–/◌ 状态，切换保留各自结果；元信息链取活动分支步骤标签） |
| 6.7 | 运行标签页 | 头部 meta：分支数、未运行提示；`RunPanel` 分支时间线：每分支 状态/耗时/行数/打开结果/重跑/取消；底部可跑未选分支 | 只有一张执行历史表（时间/标签/状态/行数/耗时/摘要）+ 清空按钮 | ◐ 底层已有多分支运行记录（`BranchRun` 状态/耗时/行数/错误）可供时间线使用；分支时间线与独立执行历史对话框未做 |
| 6.8 | 未读点 | 结果到达而当前不在结果 tab 时，该 tab 显示 4px 主色圆点 | 无 | ✅ `TabState.result_unread`：非当前标签页运行完成/失败时置位，标签内显示 accent 圆点；切换到该标签且停靠栏展示结果、或在停靠栏选中「结果」时清除 |
| 6.9 | 内部线条 | 只有顶部主题线，头部/正文无额外分割线 | 卡片 border + header 行外露 | ◐ 卡片边框已去；正文元信息仍用 badge/按钮描边 ⏳ |
| 6.10 | 日志筛选默认 | 仅当前标签页 / 全部 + 级别 + 搜索 | 已有同三项（按钮切换 scope + select + 输入） | ◐ 功能一致，样式未重排 |
| 6.11 | 结果表格 | `ResultTable` 13px 固定字号、数字列右对齐、表头吸顶、ScrollArea 双向滚动条按需、行 hover 高亮、截断提示 | CPUI `ui.table` 28px 行高、18 0px 固定列宽可拖拽 | ◐ CPUI 原生 `ui.table` 28px 行高、180px 固定列宽可拖拽；**单元格字号 12.5px、数值列自动右对齐**（前 200 行全部为空或可解析为 f64 时 `Align::End`，表头/单元格一起对齐）；表头吸顶/ScrollArea 自定义滚动条等仍受 CPUI 表格能力限制 |

---

## 7. 右侧 ViewDock（设计 076 方案 A）

参考：`src/modules/pipeline/ViewDock.tsx`、`src/modules/pipeline/viewPanels.ts`。

| # | 项 | Tauri v0.8.10 | CPUI 修改前 | 状态 / 本轮处置 |
|---|---|---|---|---|
| 7.1 | 面板顺序 / 快捷键 | `版本控制(Alt1) / 数据概览(Alt2) / 管道变量(Alt3) / AI(Alt4)` | `概览 / 版本 / 血缘 / 变量` | ✅ 改为 `版本 / 概览 / 变量 / 血缘`（前三项与 React 一致；AI 未迁移，血缘为原生额外项排末位） |
| 7.2 | 外壳 | 贴右整列：`mt-9 h-[calc(100%-2.25rem)] border-l border-border-soft`，无圆角/无卡片描边；宽度默认 320（280–420 可拖） | 两张独立圆角 12 描边卡片：320 面板 + 40 竖栏，gap 6 | ◐ 去掉圆角描边、贴右无 gap、加 1px 柔边（前景 8%）；**左侧 4px 拖拽条可调宽 280–420（默认 320），宽度持久化到 `data/panel-state.json`**；面板内部头部对齐 ⏳ |
| 7.3 | 竖栏 | 40px 宽，`bg-muted/40 border-l border-border-soft py-1.5 gap-0.5`；每项 28×28 圆角 6 **图标**（History / Table2 / Braces / Bot），选中 `bg-primary/12 text-primary`，未选中 muted-foreground hover accent/foreground；左侧 Tooltip | 40px 圆角卡片，文字按钮（单字「概/版/缘/量」），选中 primary 实底 | ✅ 40px `bg-muted/40` 栏；28×28 图标按钮（History / Table / Braces / GitBranch），选中 accent 12% 洗涤 + accent 图标，hover muted，左侧 Tooltip |
| 7.4 | 面板头部 | 各面板自带标题栏（如版本控制有保存版本按钮 + 关闭、概览含刷新等），不是统一的 heading+× | 统一 `heading + × outline` 行 | ◐ 共用头部已改为 34px 标题 + Close 图标 ghost 按钮 + 下方分隔线；各面板专属动作（版本保存按钮、概览刷新/搜索/排序等）在正文内，未并入头部 |
| 7.5 | 版本控制面板 | 时间线（当前版本标记、保存版本主按钮、恢复/删除/标签/重命名/清空） | 版本列表卡片（恢复/删除等基础操作） | ◐ 版本列表新增时间线标记：每项左侧 8px 圆点（最新版 accent、旧版 border），卡片改为填充剩余宽度；当前版本标记/标签/重命名/清空与保存主按钮合一仍 ⏳ |
| 7.6 | 数据概览面板 | `DataProfilePanel`：字段统计卡（类型/非空/唯一/空值/最值/示例）+ 刷新/关闭，卡片化排版 | 类似信息但为自定义行（字段/数量/空值/类型/和/均值/极值/首末） | ◐ 字段卡片改为可折叠（`TabState.profile_expanded`，加载新文件清空）：默认仅显示 ▸ 字段名/类型徽标/非空与空值计数，点击整卡切换展开（▾）显示 sum/mean 或 min/max 或首末值详情；卡片 hover 边框加深；**新增字段搜索框（`TabState.profile_search`，大小写无关过滤字段名，无匹配时显示「没有匹配的字段」）**；排序/唯一值/示例统计仍未对齐 |
| 7.7 | 管道变量 / AI | 变量面板为 `{{name}}` 列表 + 添加/删除；AI 为完整对话面板（流式、历史、上下文） | 变量面板基础版；**无 AI 面板** | ◐ 变量面板为 `{{name}}` 列表 + 每项来源 `command · param` + 值输入框，变量名改用 muted/60 圆角 mono 胶囊样式；添加/删除变量操作与 AI 对话面板（流式、历史、上下文）仍未迁移 |
| 7.8 | 数据血缘 | React 无独立血缘面板（select/drop 信息不在 ViewDock） | 原生额外「血缘」面板 | ◐ 保留为原生额外项，排第 4；是否移除待定 |

---

## 8. 简易模式（SimpleWorkspace，设计 089）

参考：`src/modules/simple-mode/SimpleWorkspace.tsx`（499 行）、`SimpleAddStepMenu.tsx`、`SimpleTable.tsx`。

| # | 项 | Tauri v0.8.10 | CPUI 当前 | 状态 |
|---|---|---|---|---|
| 8.1 | 工作区 | 占满画布 `bg-canvas-bg`，`px-3 pt-[78px] pb-1`（给悬浮标签条留位） | 白色页面内 `p(12)` 的两张 `h(276)` 卡片，顶部留白大 | ✅ 简易模式已重排为占满画布的工作区（`render_simple`，canvas 底、文件头/预览卡/步骤卡/底部运行条） |
| 8.2 | 文件头 | 40px 卡片头：`rounded-t-xl border bg-card`，文件名 13px medium + 「更换文件」按钮 | 无（预览卡里标题「输入预览 + N × M」） | ✅ 简易模式新增 40px 文件头卡片（文件名 medium + 更换文件/打开文件按钮） |
| 8.3 | 左：数据预览卡 | `flex-1` 占满剩余高度，`rounded-b-xl`；`SimpleTable` 限列滚动；底部 36px footer：`数据预览 │ N 列 │ 前 M 行（共 K 行）` | 固定 500×276 卡片；`ui.table` 前 16 行；无 footer | ✅ 简易模式预览卡改为占满剩余高度并带页脚统计（列数/预览行数/总行数）；受 CPUI 表格限制未做横向列滚动 |
| 8.4 | 右：步骤卡 | `min-w-[420px] max-w-[600px] basis-[46%]`，底部 footer：左「按顺序执行」+ 右「+ 添加步骤」；空状态：标题 + 三条建议（搜索/排序/透视，含例子）+「其他操作…」；非空为竖向时间线（左侧竖线、序号、操作名 10.5px、描述 13px、编辑浮层、hover 删除） | 固定高度卡片，标题「步骤」+ 右上「添加步骤」outline 按钮；每行 `01` 徽标 + 过滤表达式输入框 + `ƒx` + 移除按钮；空状态一行文字；无时间线/建议/编辑浮层/描述 | ◐ 简易模式步骤卡已重排：空状态引导、步骤行卡片（序号/名称/参数胶囊/编辑/移除）、底部「按顺序执行」+「添加步骤」footer 已实现；React 的竖向时间线与描述细节仍简化 |
| 8.5 | 底部运行条 | 卡片外 52px 圆角条：左 运行/导出状态文案（运行中 amber 旋转点 + 计时 / 导出到路径），右 `运行并导出` 主按钮 32px 高（禁用时透明描边灰字） | 运行并导出按钮在右卡底部；状态文字在左 | ✅ 简易模式底部新增卡片外圆角运行条：左侧状态/运行计时/导出状态文案 + spinner，右侧主按钮「运行并导出」（运行中 loading/禁用） |
| 8.6 | 导出确认 | `SimpleExportDialog` 380px 卡片：格式分段 CSV / Excel (.xlsx)；仅 CSV 显示分隔符下拉（`,` `;` Tab `|` `^`）；保存位置只读显示文件名（源目录）并提示「保存到源文件所在目录」；取消 / 运行并导出 | 原 CPUI 运行成功后直接打开系统保存对话框（`auto_export_tab` → `export-csv`） | ✅ 新增 `SimpleExportDialogState` + `render_simple_export_dialog`：格式分段切换只替换 `.csv/.xlsx` 扩展名；`build_simple_export_path` 生成 `<源目录>/<base>_easycsv_<stamp>.<ext>`；提交后先运行管道，成功由后台 `export_simple_result` 写出（CSV `reserialize_csv_delimiter`、XLSX `csv_to_xlsx`），底部状态显示「已导出到 …」；实机验证 XLSX 与分号 CSV 文件落盘 |
| 8.7 | 列右键快捷操作 | 预览表列头右键，与高级画布共用快捷动作语义（空/非空筛选、填充、去重、选列、删列、复制） | 无 | ✅ `render_simple_preview_table` 列头右键自绘 208px 菜单：仅保留空值 / 排除空值 / 向下填充空值 / 按此列去重 / 复制列名 / 复制该列数据 / 删除此列 / 仅保留此列；动作生成 `search(empty/non-empty)`、`blank`、`dedup`、`drop`、`select` 命令步骤进入简易链（步骤卡显示「表格操作」与参数摘要），实机验证菜单、排除空值、仅保留此列与删除步骤 |
| 8.8 | 模式切换 | 点 `Easy Csv` 切换并 Toast；简易模式隐藏命令栏/底部面板/ViewDock，状态栏仍显示 xan | 已做模式切换与标题栏折叠（M6 第三刀）；Toast 本轮补上 | ◐ 8.8 已对齐 |

---

## 9. 设置对话框

参考：`src/components/setting/SettingsDialog.tsx`、`SettingsTabContent.tsx`、`settingsSections.ts`、`SettingsNav.tsx`。

| # | 项 | Tauri v0.8.10 | CPUI 当前（本轮后） | 状态 |
|---|---|---|---|---|
| 9.1 | 外壳 | **居中模态** `max-w-5xl`(1024) × `min(680px,86vh)`，`rounded-xl border bg-muted dark:bg-background shadow-xl`，遮罩 `bg-black/20 backdrop-blur-xs`；左侧目录 + 右侧内容 | CPUI `ui.sheet(Side::Right).size(760)` 右侧抽屉式 | ✅ 改为自定义居中模态浮层：960×620 圆角 12 带边框/阴影，遮罩前景 28%，标题栏含 × 关闭；Esc 或底部关闭退出（CPUI `dialog` 宽度上限约 480，故用绝对定位 overlay 实现宽模态） |
| 9.2 | 分组目录 | 9 组：常规 / 数据与画布 / 窗口与通知 / 并发与日志 / 快捷键 / 插件 / AI / 更新 / 维护与数据 | 6 组：**常规（本轮新增）** / 数据 / 快捷键 / 运行 / 日志 / 更新 | ✅ 现 9 组，名称与顺序对齐 React：常规 / 数据与画布（原数据组 + 双击适应画布）/ 窗口与通知 / 并发与日志（原运行组 + 日志保留天数 + 自动展开日志）/ 快捷键 / 插件 / AI / 更新 / 维护与数据；原独立「日志」组合并进「并发与日志」 |
| 9.3 | 常规组 | 语言（跟随系统/中文/English 三段） / 主题（浅色/深色/跟随系统） / **主题色 8 套色卡**（墨蓝/青碧/赭石/石墨/胭脂/青莲/橄榄/靛青） | 语言 3 按钮 + 外观 3 按钮（本轮从「查看」菜单迁入）；**无主题色**；且**不持久化**（只在进程内生效） | ✅ 语言/外观改为分段控件，主题色 8 套色卡齐全；language/appearance/accent 写入 config.db 持久化并在启动时恢复 |
| 9.4 | 分组卡片 | 每组一张 `rounded-xl border` 卡片，组名在卡外 12px 灰标；行布局：150px 标题 · 描述 · 右侧控件，行高 34–36 | CPUI `state_marker` 小标 + `setting_row`，无卡片分组 | ✅ 每组外层为一张圆角 10 + 1px 边框 + surface 底卡片，组名在卡外灰色小标；行布局改为单行 150px 标题列 · 弹性描述列 · 右侧控件，行间加 45% 分隔线；控件形态见 9.6 |
| 9.5 | 左侧栏 | 吸顶搜索 + 目录 + 当前项高亮 + 搜索时灰化不匹配分组；当前分组滚动联动 | 顶部全局搜索框 + 148px 目录按钮列表（primary 实底选中） | ◐ 左侧目录为 React 风格：176px 宽、30px 行高、当前项 surface 底 + 1px border + foreground medium，非当前项透明 + muted-foreground hover；**搜索框已移入右列顶部（目录在左、搜索 + 内容在右），打开设置时自动聚焦搜索框**；搜索有内容时第一次 Esc 先清空搜索，再按一次 Esc 关闭模态；搜索时无命中分组灰化（matched_groups 记录每组命中，前景 40% 仍可点击清搜索跳转）；分组滚动联动仍 ⏳ |
| 9.6 | 行控件 | 复选框 Switch、数字步进器、分段 Segmented、色卡、危险行（红字/确认） | CPUI checkbox / select / 小按钮组（本轮语言/外观用按钮组） | ◐ 布尔项已改为自定义 Switch（34×18 圆角轨道 + 13px 滑块，开 accent / 关 muted，hover accent 描边，点击切换并触发保存）；语言/外观已改为分段控件（浅前景 4% 轨道 + 激活 surface 药丸/轻阴影，hover muted 底）；并发数/日志保留天数已改为步进器（Minus/Plus 小图标按钮 + 72px 数字输入，边界自动禁用并钳制，修改触发保存）；**「恢复默认」改为二次确认：首次点击变为 danger「确认恢复默认」，再次点击才恢复，重新打开设置后复位；维护组「清空执行历史」「清除最近文件」同样首次点击变为 danger「再次点击确认」，第二次点击才执行** |
| 9.7 | 底部动作 | 浮在底部中间的恢复默认/清除数据按钮组；无「保存/关闭」按钮（自动保存） | 底部行：左自动保存提示 + 右「恢复默认」「关闭」两个 outline 按钮 | ◐ 底部动作行上方新增 1px 65% border 分隔线，左侧自动保存提示 + 右侧「恢复默认」「关闭」按钮；浮动居中按钮组与无关闭按钮的差异仍 ⏳ |
| 9.8 | 快捷键组 | `ShortcutsSection` 列表 + 录制 | 已对齐（M5 第二刀） | ✅ 基本一致 |
| 9.9 | 更新组 | 更新源 / 自动检查 / 手动检查 + 版本 | 已对齐（M5 第一刀） | ✅ |
| 9.10 | 窗口/通知/托盘 | 系统通知、最小化到托盘独立成组 | 通知在「运行」组，无托盘 | ⏳ |
| 9.11 | 插件 / AI / 维护 | 插件包管理（获取清单/安装/卸载）；AI 服务商/模型/API Key；清除执行历史/清空日志等维护项 | 均无 | ◐ 维护项已迁移：清空执行历史、打开日志目录、清除最近文件；AI 组支持服务商/默认模型/接口地址/显示名称（`ai_config`）；插件组支持插件下载前缀配置（`plugin_download_prefix`）与插件目录展示；插件包清单/安装/卸载界面、AI API Key 管理、AI 对话面板仍未迁移 |

---

## 10. 工具 / 文件对话框

参考：`src/modules/dialogs/file/*.tsx`（`ConvertFormatDialog` 等 12 个）。

| # | 项 | Tauri v0.8.10 | CPUI 当前 | 状态 |
|---|---|---|---|---|
| 10.1 | 对话框外壳 | 自绘居中面板：`bg-card border border-border/50 rounded-lg shadow-xl w-full max-w-3xl h-[85vh] max-h-[720px]`（格式转换）；其余工具 `max-w-4xl`(896) 或 `max-w-3xl`(720) × `85vh` | CPUI `ui.dialog(...).title(...)` 默认居中对话框，宽度由 CPUI 决定（约 480 上限） | ✅ 新增 `tools/modal.rs::tool_modal`：自绘绝对定位浮层 + 20% 前景遮罩 + 圆角 8 面板（46px muted 头部 + 关闭 X tooltip、滚动 body、footer）；每帧 `ui.open_dialog(key)` 保活，Esc/遮罩/关闭可退出（运行中不可关闭）；格式转换/CatCsv 720 宽，其余 7 工具 + 批量筛选 896 宽，统一 85vh / max 720 |
| 10.2 | 分区卡片 | 表单分段 `rounded-lg border border-border/50 p-3 space-y-2.5` | CPUI 顺序排列表单行，少见分区卡片 | ✅ 新增 `tool_section`（圆角 8 + `border/50` + 可选编号圆标）与 `stat_cells`；格式转换 3 个编号分区，其余 7 工具 + 批量筛选 + 合并 CSV 表单均按输入/规则/输出重排为编号分区卡片 |
| 10.3 | 目标格式列表 | 9 项目标格式主列表（图标 + 名称 + 描述 + 选中描边） | 已有 9 项目标格式（列表/下拉形态不同） | ◐ 改为 5 列 radio 卡片网格（2 行，名称 + 扩展名，选中 accent 描边/浅底）；未逐项加图标与描述 |
| 10.4 | 文件/文件夹选择 | 顶部源列表 + 添加文件/添加文件夹按钮 + 递归/排除选项 | 已对齐（M4 第一刀） | ✅ 源列表放入编号分区卡片（添加文件/添加文件夹、含子文件夹、清空、逐项 ×），与输出位置分区分离 |
| 10.5 | 进度/结果 | 逐文件状态列表 + 进度条 + 汇总 + 打开输出目录/清除记录 | 已对齐 | ✅ 结果卡改为 spinner/进度、汇总、逐文件状态符号、打开输出/清除记录；footer 状态提示 + 取消/关闭/开始 |
| 10.6 | 其余 7 个文件工具 | 各有独立表格化结果页（统计条/分栏/对比表等），统一 480px 宽 | 统一 480px 滚动对话框 + 通用结果区 | ✅ 新增 `tools/simple_ui.rs`：合并工作簿 4 统计格 + 表头/输出列表/警告；分离好/坏行 4 格 + good/bad 路径；按行拆分 4 格 + 输出目录/样例；编码徽章 + 读取写入/耗时/输出 3 格 + 路径；清洗 3 格 + 未闭合引号警告 + 路径；按组枚举 4 格 + 路径；CSV 对比结果整页（A↔B 徽章、图例统计、gutter 等宽 diff 表、相同行折叠、新增/缺失/修改行、changed 列高亮、编辑对比设置回表单）；各结果卡带打开位置/清除结果；均实机运行验证 |
| 10.7 | 缺失入口 | 批量筛选（BatchSearchDialog，701 行）、合并 CSV（CatCsvDialog，796 行） | 无 | ✅ 已迁移「批量筛选」「合并 CSV」（`tools/batch_cat.rs`，真实 xan 冒烟测试）；本轮接入宽模态分区表单，结果沿用多行文本结果卡（含清除结果），批量筛选 896 宽 / 合并 CSV 720 宽 |

---

## 11. 命令面板与表达式/SQL 编辑器

参考：`src/modules/logs/CommandPalette.tsx`、`src/components/expression/ExpressionEditor.tsx`、`DuckdbEditor.tsx`。

| # | 项 | Tauri v0.8.10 | CPUI 当前 | 状态 |
|---|---|---|---|---|
| 11.1 | 命令面板主结构 | 620px、top 42、目录 14 类 + 搜索、键帽页脚 | 已对齐（M6 第二刀） | ✅ |
| 11.2 | 目录末尾分组 | 追加「当前管道 / 最近文件 / 标签页」 | 只有 61 命令分类 | ✅ 已追加三组（编号 15/16/17），空查询展示全部、搜索时参与匹配；选择步骤 `focus_node` 选中并居中、最近文件打开、标签页切换 |
| 11.3 | 高亮/悬停 | 匹配字符加粗高亮；鼠标悬停跟随选中 | 无 | ✅ 悬停跟随选中已做；**查询命中标签以 accent + medium 高亮（`palette_label` 分段渲染）：先匹配完整查询子串，否则按空白拆分逐词高亮标签中出现的所有词（大小写无关、按字符处理中文）**；非连续子序列的模糊命中不高亮 |
| 11.4 | 表达式编辑器 | 右侧 Sheet，多行 textarea + token 语法前景色叠加、补全、函数签名、行号样式 | 已对齐（M5 第三/五刀） | ✅ 按 v0.8.10 `ExpressionEditor.tsx` 逐像素对齐：`expression/chrome.rs` 共享补全浮层（420px、行高 28、3–6 行、40 chrome、mono code / 已输入前缀 accent / 右侧签名 / footer kind·desc + ↑↓ Tab Esc 键帽、active 行 2px accent 指示条）；外层圆角 6 输入边框 + focus accent/ring；代码区 p12 mono13 行高 22 自动高 210–330；28px 签名条（函数调用如 `lower(s)` 当前参数 accent 下划线 + `1 / N`；不在函数内显示「输入列名、函数或运算符」）；Enter 换行并关补全、Esc 先关补全再关 Sheet、Tab 接受或缩进两格 |
| 11.5 | DuckDB SQL 编辑器 | 多行编辑 + 模板 + 补全 + 前景着色 | 已对齐（M5 第四/五刀） | ✅ 按 v0.8.10 `DuckdbEditor.tsx` 对齐：`--syntax-*` 前景色（keyword/function/string/number/operator/column/comment）；顶部「插入模板」+ 8 个 22px chip 流式换行工具条（追加到末尾并替换 `table_name`）；编辑区 p8 mono14 行高 1.5 自动高 240–400、外层圆角 6 输入边框 + focus ring，与表达式共用同一补全浮层（kw/fn/col/tbl + 签名 + 键帽）；Enter/Tab/↑↓/Esc 行为一致 |

---

## 12. 本轮实施记录（2026-12-27）

**改动文件**

| 文件 | 内容 |
|---|---|
| `crates/app/src/theme.rs` | 按 v0.8.10 `src/index.css` 重写亮/暗 token；新增 `is_dark` / `canvas` / `canvas_dot` / `paper` / `flow_line` / `popover`；`chrome` 改基于 canvas，`chrome_border` 改品牌 14%（暗 12%）；圆角 6/4/10 |
| `crates/app/src/app.rs` | 品牌色随模式（简易 amber / 高级 ink）+ 切换 Toast；新增 `menu_trigger` / `title_icon_button`；移除「查看」菜单；右侧图标换 `PanelBottom`/`PanelRight`/`Settings` 并加激活洗涤；侧边栏图标改开版本面板；CommandBar 宽度 clamp + `Ctrl F` 键帽；标签条选中态/阴影/环 + 运行药丸；空状态整页重写；高级画布全出血（去外边距/圆角边框，工具栏与画布统一 canvas 底）；主工作区 gap 随 ViewDock 开关；设置外观/语言状态接线 |
| `crates/app/src/flow/canvas.rs` | 背景 `theme::canvas`；点阵 22px / 半径 1.0 / `canvas_dot`；连线 `flow_line` 1.5px 且去掉箭头（删 `draw_arrow` 与无用导入）；左下状态改「N 步 │ 手势提示」纯文字 + 右下缩放纯文字；参数浮层暗色底用 `popover` |
| `crates/app/src/workbench/render.rs` | 底部停靠栏改贴底抽屉：`canvas` 底、2px accent/40 顶线、32px 头部 + 药丸标签（选中 12%/14% + 阴影/环 + count 等宽）+ 运行提示 + 关闭图标；正文无卡片描边；高度 232 → 260 |
| `crates/app/src/workbench/viewdock.rs` | 贴右 1px 柔边 + 320 面板（去圆角描边）+ 40px `muted/40` 图标栏（28px 图标按钮、选中 accent 12%、Tooltip） |
| `crates/app/src/workbench/mod.rs` | `ViewPanel::ALL` 顺序改为 版本 / 概览 / 变量 / 血缘；新增 `ViewPanel::icon()` |
| `crates/app/src/settings.rs` | 新增 `SettingsGroup::General`：语言（系统/中文/English）+ 外观（跟随系统/浅色/深色）；`render_settings_dialog` 接收 `&mut Language` / `&mut Appearance` |
| `crates/app/src/i18n.rs` | 新增 `header_bottom_dock` / `flow_step(s)` / `empty_add_step_short` / `empty_result_rows` / `empty_sample_caption` / `star_github` / `settings_group_general` / `settings_language_desc` / `settings_theme_desc`（中英）+ 键完整性测试清单 |

**验证**

- `cargo check --offline -p easycsv-app`：无错误、无本 crate 警告。
- `cargo test --offline -p easycsv-app`：57 passed。
- `cargo test --offline -p easycsv-core --lib`：228 passed。
- Windows 实机截图复核：空状态（示例表 + 管道页脚 + caption + 快捷键键帽 + GitHub 链接）、打开示例后的全出血暖底画布 / 状态文字 / 新底部停靠栏 / 标题栏菜单与图标（`target/debug/EasyCsvNative.exe`，2026-12-27）。修掉一处空状态示例表因 CPUI Box 容器不按子节点自适应高度而不可见的问题（显式 298px）。

**已知取舍 / 遗留（对应上表 ⏳ / ◐）**

1. 主题色 8 套预设、外观/语言持久化未做（CPUI 需在 config 或本地文件存偏好）。
2. 标题栏菜单功能缺口（保存/导入/导出工作流、批量筛选、合并 CSV、帮助中心/关于）与运行 per-tab 菜单未做。
3. 画布工具竖栏/画布菜单/多选条/手势图例/首步引导/输入表节点未复刻；高级画布上方仍保留原生 44px 工具栏行（已统一暖底）。
4. 底部停靠栏仍是画布列内元素（视觉上位于 ViewDock 左侧，不跨右侧栏）；无最大化/拖拽调高/结果分支多 tab/复制格式菜单。
5. 简易模式、设置居中模态与分组卡片、工具宽对话框、AI 面板、最近文件未迁移。

**第二轮（2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| P0 视口结构 | 底部停靠栏改为画布区绝对定位浮层，支持 5px 顶部拖拽调高（160..窗口高-106）、头部最大化/还原、关闭；画布状态/缩放随停靠栏高度避让；画布去掉外部 44px 工具栏，改左侧 34px 浮动竖栏（框选/平移/适应/重置缩放/点阵开关）；标签条右侧加运行读数 + 取消按钮；简易模式整页重排为 40px 文件头卡 + 左预览卡（含列/行 footer）+ 右 480px 步骤时间线卡 + 底部 52px 运行并导出条；简易模式也全出血画布 |
| P1 主题色与持久化 | `core::config::AppConfig` 新增 `appearance`/`language`/`accent`（config.db 同键读写，兼容旧键）；`theme.rs` 加入 8 套 accent 预设（ink/teal/clay/graphite/pink/purple/olive/indigo，亮暗品牌色取自 v0.8.10 oklch）+ `themes_for`/`accent_swatch`；`settings.rs` 常规组改为直接编辑持久化值（语言 3 项、外观 3 项、8 个 22px 圆形色块 + Tooltip），重置默认同步标记保存；`app.rs` 首帧按配置应用 accent 与外观，`SettingsLoaded`/`SettingsSaved` 经 `apply_settings_runtime` 实时切换主题；`main.rs` 启动即按已存 accent 建主题，避免闪屏 |
| P1 文件菜单工作流 | 新增 `crates/app/src/workflow.rs`（4 单测）：导出 `.easycsv-flow.json`（原生 `nativeGraph` + React 兼容 `pipeline`/`edges`/`inputFile`/`defaultDelimiter`/`created`）、导入同时接受原生包装/裸图/React `pipeline`（自动转原生链式图，有 `inputFile` 时自动打开）、保存管道为 `.ps1`/`.sh` 可执行脚本（`xan … | xan …`、`{{var}}` 参数、输出步骤 `--output`、PowerShell/POSIX 包装）；文件菜单新增三项并接 `Ctrl S/I/E` 键帽；`新建标签页打开` 改为选择文件后新建标签页加载 |
| P1 帮助菜单 | 新增帮助中心（原生简洁对话框：流程提示 + 快捷键 + 在线文档链接）、报告问题（GitHub issues）、检查更新显示当前/新版本号、关于（名称/版本/说明/GitHub 仓库）；新增操作结果 Toast 提示 |
| 验证 | `cargo check --offline -p easycsv-app` 无警告；`cargo test --offline -p easycsv-app` 61 passed（原 57 + workflow 4）；实机验证：文件菜单三项/禁用态与 `新建标签页打开`、外观深色选择落库并在重启后恢复（config.db `appearance=dark`）、常规组语言/外观/8 色块渲染正常 |

**第三轮（P1 剩余项，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 工具 · 批量筛选 | 新增 `crates/app/src/tools/batch_cat.rs` 与 `SimpleTool::BatchSearch` 对话框：输入文件/分隔符/筛选列/筛选类型（文本 11 种条件含为空/不为空、数值 6 种比较）/忽略大小写/值来源（手动多行或 `xan frequency --all --no-extra` 从列提取唯一值）/输出目录；按值逐个调用 `xan search`（equals/contains/starts/ends/regex/invert/exact/empty）或 `xan filter` 生成 `<原文件名>_<值>.csv`，汇总值数量、生成数、失败数与耗时 |
| 工具 · 合并 CSV | `SimpleTool::CatCsv` 对话框：多选 CSV/添加文件夹（递归）/可移除来源列表/输出路径（默认 `_cat.csv`）/「合并所有列（并集）」开关；`scan_cat_sources` 排序去重；按 React 流水线调用 `xan cat rows --paths` + `map basename(easycsv_source)`；并集模式下因 `--union` 会丢弃 `--source-column`，先逐文件 `xan map basename(<path>) as easycsv_source` 写入来源列再 union 合并，保证并集与来源列同时保留 |
| 最近文件 | 新增 `crates/app/src/recent.rs`（2 单测）：读写 `data/recent-files.json`（与 Tauri 同格式/同路径、上限 10 条）；NativeApp 启动加载；空状态左列显示最多 5 条（文件名/路径/MM-DD HH:MM）、按钮点击打开并置顶刷新、文件不存在自动移除并 Toast；打开/新标签页打开/导入工作流输入文件时记录；空状态补「导入工作流」链接按钮 |
| 验证 | `cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **69 passed**（新增 batch_cat 6 项，其中含真实 xan 冒烟：批量筛选输出两份 CSV、union 合并 + 来源列；recent 2 项）；实机验证：工具菜单顺序与「批量筛选」对话框、最近文件渲染与点击打开（写入 openedAt）、空状态居中布局 |

**已知取舍 / 遗留（第三轮后）**

1. P1 项已全部落地；批量筛选/合并 CSV 暂未接入任务取消与进度条（运行中禁用表单，完成后展示汇总）；最近文件列表采用原生按钮行（文件名为可点击按钮，路径在其下），不是整行 hover。
2. P2 待做项同 §13 第 3 条（设置居中模态与分组卡片、结果分支面板/日志 meta 托管、标签重命名、命令面板附加分组/高亮、输入表节点、画布手势图例/首步引导/多选浮条/右键菜单等）。

**第四轮（P2 细节首批，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 标签重命名 | 标签容器响应双击进入内联重命名：`text_input` 宽 120，Enter 提交写回 `TabState.title`，Esc 取消；重命名期间隐藏关闭按钮避免误触；`renaming_this` 提到闭包外以复用双击判定 |
| 命令面板附加分组 | 重构 `render_command_palette`：条目支持 `Command/Step/Recent/Tab` 四类；目录末尾追加 15 当前管道 / 16 最近文件 / 17 标签页；空查询全量展示、搜索时上下文条目也参与匹配（按组分区）；选择步骤调用新增 `FlowState::focus_node`（选中 + 平移居中）、最近文件走打开流程、标签页切换；行 hover 更新 `palette_selected` 跟随选中 |
| 输入表格节点 | `INPUT_NODE_W/H` 改 500×236，`FlowFileInfo` 增加 `headers/preview_rows`；输入节点按 React `TableNode` 渲染：38px 文件名标题 + CSV 徽标、`#` 行号 + 前 5 列表头/前 5 行真实数据（超出列显示 `+N`）、30px 页脚 `文件名 / N 行 × M 列 · 分隔符`，整卡圆角/边框/选中环/阴影 |
| 画布辅助 | 新增 `FlowState.show_legend`（More 菜单「显示手势提示」开关，关闭后左下仅显示步数）与 `hide_first_guide`；空画布（仅输入节点）显示首步引导卡（添加步骤 / 打开示例数据 / 不再提示）；新增 `selected_count()`，选中 ≥2 个步骤时画布底部居中显示多选浮条 `N 项 │ Ctrl C 复制 · Del 删除`（避让停靠栏高度） |
| 结果区 meta | `render_result` 顶部显示 `01 step › 02 step …` 步骤链；结果工具行改为 `总行数 行` 徽标 + `N × M · 耗时` meta + 截断提示 + **复制 ▾ 下拉（CSV / Markdown）** + 导出 CSV / 查看源；新增 `table_to_csv` / `table_to_markdown` 纯函数（CSV 优先使用原始输出） |
| 设置居中模态 | 设置从右侧 Sheet 改为自定义居中模态浮层（CPUI `dialog` 宽度上限约 480）：960×620 圆角 12 卡片 + 前景 28% 遮罩 + 单独标题行与 × 关闭；Esc/底部关闭经 `ui.input().keys` 处理；其余设置分组内容与自动保存逻辑不变 |
| 验证 | `cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **69 passed**；实机截图复核：示例画布（500px 输入表格节点 + 首步引导卡）、命令面板（Ctrl F 打开）、设置 960×620 居中模态（左目录 + 右数据分组完整显示） |

**第五轮（P2 状态反馈与日志 meta，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 日志头部 meta 槽 | 停靠栏头部在「日志」激活时内联显示：范围切换按钮、级别下拉、搜索框（150px）、复制、清空；日志正文移除原工具栏，只保留表格。复制把当前标签页全部日志（时间/级别/标签/消息）写入剪贴板；清空清除当前标签页日志。 |
| 标签状态反馈 | `TabState.result_unread`：后台标签运行结束（成功或失败）时置位，标签内显示 accent 未读圆点；切到该标签且停靠栏显示结果、或在停靠栏点选「结果」时清除。标签在无运行任务时显示成功（success）或失败（danger）小圆点 + tooltip。 |
| 标题栏图标状态 | `title_icon_button` 增加激活态底部 12×2 accent 下划线；日志面板任一标签页出现 Error 级别日志时，底部面板图标右上显示 danger 红点。 |
| 验证 | `cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **69 passed**；`cargo test --offline -p easycsv-core --lib` **228 passed**；实机截图确认日志过滤控件在停靠栏头部一行完整显示、正文仅日志表。 |

**第六轮（P2 节点菜单与设置分组，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 步骤节点更多菜单 | `flow/canvas.rs` 步骤节点上方动作条在参数按钮左侧新增 `…`（More）按钮，点击下拉：创建副本（`FlowState::duplicate_node`，基于剪贴板偏移复制并选中）/ 删除步骤（`FlowState::delete_node`，删除节点及其连线）；新增中英文 `node_duplicate` / `node_delete`。 |
| 设置新分组 | `SettingsGroup` 从 6 组扩为 7 组，新增「窗口与通知」：关闭时最小化到托盘（`SettingsValues.minimize_to_tray`，读写 `AppConfig.minimize_to_tray`）与执行完成通知（从「运行」组移入）；恢复默认同步包含该字段。 |
| 验证 | `cargo build --offline -p easycsv-app` 通过；`cargo test --offline -p easycsv-app` **69 passed**。 |

**第七轮（停靠状态持久化与 ViewDock 调宽，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 面板状态持久化 | 新增 `panel_state.rs`：读写 `data/panel-state.json`（`bottomDock.open/height/maximized`、`viewDock.panel/width`）；`NativeApp::new` 启动恢复，`NativeApp::ui` 结束时检测变化（拖拽中不写盘）并自动保存；2 个单测（往返解析 + 非法 JSON 回退默认）。 |
| ViewDock 拖拽调宽 | `Workbench` 新增 `view_width`（默认 320）与 `view_drag_start`；`render_view_dock` 左侧新增 4px 拖拽条（hover accent/22，水平缩放光标），拖动调整宽度 280..420 并实时重排右侧面板。 |
| 验证 | `cargo build --offline -p easycsv-app` 通过；`cargo test --offline -p easycsv-app` **71 passed**；`pnpm check:index` 通过。 |

**第八轮（日志导出/打开目录，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 日志导出 | 日志头部新增「导出」按钮：`DockActions.export_logs` 带回当前标签页日志文本，写入 `data/logs/export-YYYY-MM-DD-HH-MM-SS.log`，通过全局 Toast 显示导出路径或失败提示。 |
| 打开日志目录 | 新增 FolderOpen 图标按钮：确保 `data/logs` 存在后按平台打开（Windows `explorer` / macOS `open` / Linux `xdg-open`）。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第九轮（结果错误卡片与命令面板高亮，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 结果错误卡片 | `render.rs` 新增 `result_error_card`：danger 7% 背景 + 32% 描边圆角卡片，含 danger 标题、错误正文、重跑提示；用于 `tab.run_error`、执行 `!success` 与 `parse_error` 三类错误；新增中英文 `result_error_hint`。 |
| 命令面板匹配高亮 | 新增 `palette_label`：把查询（大小写无关，按字符安全处理中文）在标签中的命中子串以 accent + medium 渲染，未命中部分保持原色；标签容器保持 148px 宽。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十轮（日志级别着色与历史入口，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 日志级别着色 | 日志表按单元格给「级别」列上色：INFO 用 muted-foreground，WARN 用 accent + medium，ERROR 用 danger + medium。 |
| 历史入口 | 日志头部新增「历史」按钮，点击切换到底部停靠栏的「运行」标签页查看执行历史；新增中英文 `log_history` / `log_history_tip`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十一轮（参数浮层拖动，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 参数浮层拖动 | `FlowState` 新增 `panel_offset` 与 `panel_drag`；参数浮层标题栏改为可响应容器（hover 轻微前景底色、Grab/Grabbing 光标），按住拖动实时更新偏移，顶/左位置按画布尺寸 clamp；`open_panel` 切换到不同节点时重置偏移；标题栏区域加入 `control_rects` 防止误触发画布手势。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十二轮（步骤重命名与画布锁定，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 步骤节点重命名 | `FlowNode` 新增 `label` 字段（`display_title()` 优先返回 label，否则命令名）；`graph_json`/`load_graph_json` 读写 `label`；步骤动作条新增 Edit 按钮（右侧 68px），点击后标题变为内联 `text_input`（autofocus），Enter 提交、Esc 取消；空字符串清空别名回退命令名；重命名期间禁用画布快捷键与删除键；新增中英文 `node_rename`。 |
| 画布锁定 | `FlowState.canvas_locked` 布尔状态；左侧浮动竖栏在框选/平移后新增锁按钮（Lock/Unlock 图标，激活 accent 高亮，tooltip 锁定/解锁画布）；`flow.ui` 的 `locked` 参数改为 `active_running || canvas_locked`，锁定后禁用编辑手势、删除、Ctrl+F 等（锁定按钮本身在竖栏仍可点解锁）；新增中英文 `canvas_lock` / `canvas_unlock`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十三轮（ViewDock 面板头部，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| ViewDock 面板头部 | 版本/概览/血缘/变量四个面板共用头部改为 34px 固定行：12.5px medium 标题 + 右侧 Close 图标 ghost 按钮（带 tooltip 关闭），下方增加 1px 分隔线（border 65%），替代原 heading + 文本「×」按钮。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十四轮（交换鼠标键，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 交换鼠标键 | `FlowState.swap_mouse_buttons` 布尔状态；画布 More 菜单新增带勾选的「交换鼠标键」项；`flow.ui` 起始处按交换状态重排主/副键的 pressed/down/released 输入（默认左键选择平移、右键连线切刀；交换后左键连线切刀、右键选择平移）；新增中英文 `canvas_swap_buttons`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十五轮（步骤节点执行状态描边，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 执行状态描边 | `flow::RunVisualState` 枚举（Idle / Running / Success / Error）与 `FlowState.run_state`；`app.rs` 每帧按当前标签页状态赋值（运行中/排队 → Running，`run_error` 或执行失败 → Error，有成功结果 → Success）；步骤节点卡片边框按状态着色：Running accent、Success success、Error danger，Idle 沿用选中/hover 边框；操作条（重命名/更多/参数）保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十六轮（设置分组外层卡片，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置分组卡片 | `render_groups` 每个分组的内容包进外层卡片（column、p8、gap4、rounded10、surface 底、1px border），组名仍在卡外；`setting_row` 从独立圆角描边卡片改为卡内平铺行（px8 py8，无边框圆角）。实机截图确认「数据」组外框与三行内容显示正常、7 组左栏完整。 |
| 验证 | `cargo build --offline -p easycsv-app` 通过；`cargo test --offline -p easycsv-app` **71 passed**。 |

**第十七轮（参数浮层帮助按钮，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 参数浮层帮助 | `FlowState.help_request: Option<String>`；参数浮层标题栏在关闭按钮左侧新增 Help 图标 ghost 按钮（带「命令帮助」tooltip，锁定时禁用），点击后由 `app.rs` 取出请求并打开帮助中心对话框；新增中英文 `command_help`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十八轮（命令面板多词高亮，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 多词高亮 | `palette_label` 改为按字符命中表构建连续段：优先整段查询子串匹配；无整段匹配时按空白拆分查询，逐个 token 高亮标签中出现的所有位置（大小写无关、中文安全）；命中段统一 accent + medium。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第十九轮（设置左侧目录样式，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置左侧目录 | 左栏宽度 148→176px、项间距 2px；目录项从 CPUI 按钮（选中为 primary 实底）改为自定义容器：高 30px、rounded8、当前项 surface 底 + border + foreground medium，非当前项透明 + muted-foreground、hover muted/45；点击仍切换分组并清空搜索。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十轮（设置行布局对齐，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置行布局 | `setting_row` 改为单行横向布局：左侧 150px 固定标题列（medium foreground），中间描述文字弹性填充（text_sm muted-foreground），右侧控件；行下方增加 1px 45% border 分隔线，回归 9.4 的「150px 标题 · 描述 · 右侧控件」结构。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十一轮（设置 Switch 开关，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置 Switch 控件 | 新增 `setting_switch(ui, &mut bool) -> bool`：34×18 rounded9 轨道，开 accent / 关 muted，13px 背景色滑块绝对定位（开左 17 / 关左 1.5）+ 轻阴影，hover accent/45 描边；点击切换并返回 changed。7 个布尔设置项（无表头、自动识别分隔符、双击适应、最小化到托盘、执行完成通知、自动展开日志、自动检查更新）全部从 `ui.checkbox` 替换为 Switch，保存与 mark 字段逻辑不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十二轮（设置分段控件，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置分段控件 | 新增 `setting_segmented(ui, options, &mut String) -> bool`：前景 4% 底圆角 8 轨道（p2 gap2），段项高 28 rounded6 px10，激活段 surface 底 + 轻阴影 + foreground medium，非激活段透明 + muted-foreground、hover muted/45；语言（跟随系统/中文/English）与外观（跟随系统/浅色/深色）由 primary/outline 按钮组替换为分段控件，仍调用 state.mark 保存。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十三轮（设置数字步进器，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置数字步进器 | 新增 `setting_stepper(ui, &mut u32, min, max) -> bool`：Minus 图标按钮 + 72px `number_input` + Plus 图标按钮（small outline icon_only），到达上下限自动禁用对应按钮并钳制，任一改变即返回 changed；「最大并发运行数」(1..=16) 与「日志保留天数」(0..=365) 两行替换为步进器，仍调用 state.mark 保存。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十四轮（设置「维护与数据」分组，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 维护与数据分组 | `SettingsGroup` 增至 8 组，新增「维护与数据」：清空执行历史（danger 按钮 → `SettingsAction::ClearHistory`：清空历史文件并清空内存 history + Toast）、打开日志目录（outline 按钮 → `OpenLogsDir`：创建并打开 `data/logs`）、清除最近文件（danger 按钮 → `ClearRecentFiles`：清空列表并写回 `data/recent-files.json` + Toast）；新增对应中英文 keys。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十五轮（整理画布，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 整理画布 | 新增 `FlowState::tidy() -> bool`：按 `step_order` 管道顺序把输入节点放到 (60,120)，步骤节点依次排在右侧同一行（起点 60+输入宽+80，间距 70），节点位置有变化时记录 undo 并标记 graph_changed；画布 More 菜单在「重置缩放」后新增「整理画布」项；新增中英文 `canvas_tidy`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十六轮（结果表数值列右对齐，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 结果表数值列对齐 | `render_table` 在构建列前检测每列前 200 行：跳过空单元格后只要有一个非数值即视为文本列；整列全部可解析为 f64 时该列 `TableColumn::align(Align::End)`，否则保持默认左对齐；该逻辑同时作用于结果表、源文件预览、日志/历史之外的所有 `render_table` 调用。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十七轮（设置 Esc 分层与标签关闭图标，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置 Esc 行为 | 设置模态中搜索框非空时按 Esc 仅清空搜索，第二次 Esc 才关闭模态（与 React SettingsDialog 一致）；录制快捷键取消录制时仍不触发清空/关闭。 |
| 标签关闭按钮 | 标签内关闭按钮由文本「×」按钮改为 `IconName::Close` 的 small ghost icon_only 图标按钮，保留 tooltip；仍仅在多标签时显示。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十八轮（设置搜索灰化分组，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 搜索灰化分组 | `SettingsState.matches` 改为 `&mut self`，命中时把分组记入 `matched_groups: BTreeSet<SettingsGroup>`；`render_groups` 每帧先清空再收集；左侧目录在搜索状态下对不在集合中的分组使用 muted-foreground 40% 灰化（保留可点击，点击仍清空搜索跳到该组）；`SettingsGroup` 增加 `PartialOrd/Ord` 派生。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第二十九轮（设置底部动作栏分隔，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置底部动作栏 | 设置模态底部「自动保存提示 / 恢复默认 / 关闭」动作行上方增加 1px 65% border 分隔线，与搜索区/内容区分层；动作项保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十轮（画布/节点右键菜单，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 右键上下文菜单 | `FlowState` 新增 `context_menu: Option<ContextMenu>`（画布局部坐标 + 目标节点）与 `secondary_press_flow`；右键按下后若释放位移 ≤4 flow 单位则取消连线/切刀并打开菜单，位移较大则保持原手势；画布菜单：整理画布、适应画布、重置缩放、分隔线、显示点阵/手势提示/锁定画布/交换鼠标键（带 ✓）；节点菜单：重命名、创建副本、删除步骤；菜单渲染在主栈最上层（190px，圆角 8、surface、阴影、27px 行 hover accent/10），矩形登记到 `control_rects` 避免点击穿透；左键点击菜单外或 Esc 关闭。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十一轮（版本控制面板时间线标记，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 版本时间线标记 | `viewdock.rs` 版本列表每项改为 row：左侧 10px 轨道内 8px 圆点（最新保存版本 accent，其余 border），右侧版本卡片 `fill()` 撑满剩余宽度，原有恢复/删除操作保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十二轮（数据概览折叠卡片，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 数据概览折叠卡片 | `TabState` 新增 `profile_expanded: BTreeSet<String>`（加载文件时清空）；概览字段行改为可点击响应卡片（hover 边框加深），标题前显示 ▸/▾ 指示；默认只显示字段名、类型徽标、非空/空值计数；点击展开后追加 sum/mean / min·max / 首末值详情。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十三轮（标签运行药丸旋转指示，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 标签运行药丸 | 运行中药丸在文字左侧新增 9px CPUI Spinner（持续重绘旋转），与 accent 文字/10% accent 底一起表达运行状态；排队药丸保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十四轮（数据概览字段搜索，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 数据概览字段搜索 | `TabState` 新增 `profile_search`（加载文件清空）；概览列表顶部新增搜索框（placeholder `profile_search_placeholder`，聚焦时标记 `actions.text_focused`），按字段名大小写无关过滤显示行；新增中英文 `profile_search_placeholder`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十五轮（概览搜索无匹配提示，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 概览搜索无匹配提示 | 概览字段循环统计 `shown_fields`，搜索词非空且没有任何字段匹配时显示「没有匹配的字段 / No matching columns」（新增 `profile_no_match` 中英文 key）。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十六轮（设置 AI 分组，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置 AI 分组 | `SettingsGroup` 增至 9 组，在快捷键与运行之间新增「AI」；`SettingsState` 增加 `ai_provider/ai_model/ai_base_url/ai_name/ai_models/ai_error`，`apply_loaded` 从 `easycsv_core::config::load_ai_config()` 读取；四行文本输入（服务商、默认模型、接口地址、显示名称）修改后立即调用 `save_ai_config` 写回 `ai_config` 表，失败在组内显示 danger 错误；底部提示原生 AI 面板与 API Key 管理尚未迁移；新增对应中英文 keys。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十七轮（手势提示随状态切换，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 手势提示动态文案 | 画布左下状态栏手势提示按当前状态切换：`canvas_locked` → 「画布已锁定」、`swap_mouse_buttons` → 左键连线/右键平移提示、框选工具 → 左键框选提示、其余保持默认完整提示；新增中英文 `flow_hint_locked` / `flow_hint_swapped` / `flow_hint_marquee`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十八轮（设置插件分组，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置插件分组 | `SettingsGroup` 增至 10 组，在快捷键与 AI 之间新增「插件」；`SettingsValues` 增加 `plugin_download_prefix`（读写 `AppConfig.plugin_download_prefix`，空值写 None，恢复默认同步）；组内两行：插件下载前缀输入（改后自动保存）+ 插件目录路径只读 mono 展示（`easycsv_core::plugins::get_plugin_dir()`），底部提示插件包清单/安装/卸载界面尚未迁移；新增对应中英文 keys。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第三十九轮（设置分组命名与拆分对齐，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置分组拆分/命名 | `SettingsGroup` 移除独立 `Logs` 变体（共 9 组），ALL 顺序改为 常规 / 数据与画布 / 窗口与通知 / 并发与日志 / 快捷键 / 插件 / AI / 更新 / 维护与数据，与 React 9 组一致；原「数据」改名为「数据与画布」并把「双击适应画布」从原运行组移入；原「运行」改名为「并发与日志」并合并日志组三项（最大并发、日志保留天数、自动展开日志）；更新中英文分组标题。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十轮（设置搜索框位置对齐，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置搜索框位置 | 搜索输入框从模态顶部全宽移至右列（目录右侧）顶部、滚动内容之上，与 React「目录在左 / 搜索 + 内容在右」布局一致；左侧目录因此贯穿整个模态高度；Esc 分层清空/关闭与灰化逻辑保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十一轮（运行入口下拉菜单，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 运行入口菜单 | 标题栏「运行」触发器右侧新增 ChevronDown ghost 小按钮（无文件禁用，tooltip「运行选项」），`ui.dropdown_menu` 提供：运行当前标签页、运行并导出（置 `auto_export_tab`，成功后打开导出对话框）、分隔线、取消当前运行；各项按 `has_file/active_running` 禁用；新增中英文 `run_menu_tooltip` / `run_current` / `run_and_export` / `run_cancel`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十二轮（日志行双击复制，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 日志行复制 | `render_logs` 接收 `TableResponse`，通过 `activated()` 捕获双击或聚焦 Enter 激活的行，把该行 `[时间, 级别, 标签页, 消息]` 以制表符拼接后 `ui.copy_text` 到剪贴板（对应 React LogPanel 行复制）。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十三轮（恢复默认二次确认，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 恢复默认二次确认 | `SettingsState.confirm_reset`：底部「恢复默认」首次点击只进入确认态，按钮变为 danger「确认恢复默认 / Confirm restore defaults」，第二次点击才真正执行恢复；执行后或设置重新加载时复位；新增中英文 `settings_reset_confirm`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十四轮（运行所有空闲标签页，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 运行菜单：全部空闲标签页 | 运行下拉菜单新增「运行所有空闲标签页 / Run all idle tabs」，遍历所有已有文件、未在运行且无错误的标签页依次调用 `Workbench::start_run`（超过并发上限的任务进入现有 FIFO 队列）；新增中英文 `run_all_idle`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十五轮（维护操作二次确认，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 维护操作二次确认 | `SettingsState.confirm_maintenance: Option<&'static str>`（重新加载设置时清空）；「清空执行历史」与「清除最近文件」首次点击仅置为确认态（按钮文案变 danger「再次点击确认 / Click again to confirm」），第二次点击才发出 ClearHistory / ClearRecentFiles 动作；「打开」日志目录保持单击。新增中英文 `maintenance_confirm`。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十六轮（文档状态回写，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 状态回写 | 修正文档中滞后标记：8.1–8.5 简易模式重排（8.4 标 ◐ 说明时间线细节简化、8.3 说明受 CPUI 表格限制）、9.3 语言/外观分段 + 8 套主题色持久化标 ✅、10.7 批量筛选/合并 CSV 已迁移标 ✅ 并说明简化点。仅文档更新，无代码变更。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**（代码未改）；`pnpm check:index` 通过。 |

**第四十七轮（CommandBar 打开态外环，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| CommandBar 外环 | `palette_open_now` 时给 CommandBar 容器追加 `ring(2.0, accent/12)` 外环并配合 accent/40 边框，对应 React 打开态 `border-primary/40 + 2px brand-soft`；空闲 hover 级联仍受 CPUI Style 限制。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十八轮（标签未选中 hover 底色，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 标签 hover | 未选中标签 hover 底色由 muted/60 改为 accent/10，更接近 React `bg-accent/50` 的淡品牌色悬停反馈；活性/点击/双击重命名保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第四十九轮（画布顶部运行进度轨，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 画布运行进度轨 | `FlowState.run_state == Running` 时在画布主栈顶部绘制全宽 2px accent/75 进度条（absolute left0 right0 top0 h2），随运行结束自动消失；对应 React 画布顶部 2px 进度轨。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第五十轮（管道变量名胶囊样式，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 管道变量面板 | 变量行中的 `{{name}}` 改为 muted/60 底、圆角 4、高 20、左右内边距 5 的 mono medium 胶囊，右侧仍显示 `command · param` 来源，下方保留值输入框。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第五十一轮（设置搜索框自动聚焦，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 设置搜索框自动聚焦 | 设置模态打开时搜索输入框使用 CPUI `autofocus()`（仅首次出现且未在录制快捷键时生效），与 React SettingsDialog 打开即聚焦搜索框一致；后续点击其他输入框不会被抢占。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第五十二轮（运行进度轨状态颜色，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 进度轨状态色 | 画布顶部 2px 进度轨按 `RunVisualState` 着色：Running accent/75、Success success、Error danger、Idle 不绘制；成功/失败结果存在时持续显示（未做 2.5s 淡出）。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第五十三轮（结果表单元格字号，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 结果表字号 | `render_table` 数据单元格文本统一设为 12.5px（贴近 React ResultTable 的 13px 固定字号）；表头/数值列右对齐/行高 28px 保持不变。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**。 |

**第五十四轮（日志空状态按钮禁用，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 日志头部按钮 | 当前标签页日志为空时，头部「复制 / 清空 / 导出」按钮禁用（`disabled(!has_logs)`）；「历史」与打开日志目录保持可用。全量校验：app 71 tests、core 228 tests、`pnpm check:index` 248 paths 均通过。 |
| 验证 | `cargo test --offline -p easycsv-app` **71 passed**；`cargo test --offline -p easycsv-core --lib` **228 passed**；`pnpm check:index` 通过。 |

**第五十五轮（多分支数据结构、顺序执行与分支结果页签，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 分支规划 | FlowState::branches() 对齐 React uildExecutionBranches：无步骤间边时每个步骤独立分支；否则从无入边步骤 DFS 拆分；input 边忽略；环路/无根回退整条 step_order。新增 ranch_commands_with_vars() 抽出 step_command_for() 复用步骤序列化。 |
| 运行数据模型 | 新增 BranchStatus { Queued, Running, Done, Failed, Cancelled } 与 BranchRun { index, run_id, status, labels, commands, input_path, delimiter, no_headers, result, error, elapsed_ms, started_wall }；TabState 新增 ranches / active_branch / selected_branches 及 ranch_progress() / current_branch() / select_branch() / clear_run_result()。非活动分支结果保存在 BranchRun.result，活动分支结果移入 TabState.result，切换分支时 move-swap 不克隆大表。 |
| 执行与收尾 | start_run 按分支创建 BranchRun（支持 selected_branches 过滤/排序），先启动第 1 条；launch_job 同步首分支状态；handle_pipeline_finished 按分支 un_id 定位、保存分支结果/错误/取消并顺序启动下一条 Queued 分支；全部结束后选择活动分支（保留已有结果分支）镜像到 esult/run_error、写入一次汇总历史与日志、更新状态栏 分支 done/total；取消当前分支会将其余分支标 Cancelled 并收尾；打开新文件/恢复版本/应用模板/编辑管道等清理路径统一清空分支记录。 |
| UI | 结果区多分支时显示分支页签（✓/✗/–/◌ 状态、运行中 loading、活动 primary），点击 select_branch 切换且保留各自结果；步骤链改用活动分支标签。运行「▾」菜单新增分支勾选列表（全部/单选切换，运行中禁用）；标签运行药丸与右侧运行读数显示 当前/总数；新增中英文 i18n key（ranch_progress/branch_tab/branch_steps/branch_all/branch_select）。 |
| 验证 | cargo test --offline -p easycsv-app **75 passed**（新增分支拆分/分叉/环路回退、分支切换 move 保留、末分支收尾写历史 4 项单测）；实机两独立 filter 分支运行：底栏出现「✓ 分支 1 / ✓ 分支 2」，状态栏「运行完成 · 分支 2/2 · 219 结果行数」，点击「分支 2」切换为活动页签并显示其各自耗时与结果。 |

**第五十六轮（移除原生底部状态栏，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 底部状态栏 | Tauri v0.8.10 前端没有底部状态栏（无文件路径/行数/xan 可用文本行）；原生 pp.rs 原先在窗口底部额外绘制一行 ctive_status + xan 可用，与 Tauri 不一致。移除整块状态栏渲染及 ctive_status 局部变量，主工作区/底部停靠栏直接延伸至窗口底边。xan_ready/xan_missing/xan_checking 文案 key 保留（运行校验仍在用 xan_needed 等提示）。 |
| 验证 | cargo test --offline -p easycsv-app **75 passed**。 |

**第五十七轮（标签条改为画布顶部悬浮，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 悬浮标签条 | 将文件标签条从标题栏下方的独立 32px 布局行提取为 ender_tab_strip()，改为画布 stack 内绝对定位浮层：left/right 8、top 0、h 36、pl/pr 6、pt 4，标签 h 24、max-w 220、rounded 4、gap 4，与 React HomeView bsolute left-2 right-2 top-9 h-9 px-1.5 pt-1 对齐；空状态（无文件）不渲染标签条。 |
| 标签样式/行为 | 选中态保持 accent 12%（暗色 14%）+ 阴影/环，运行徽标在选中标签内改用页面底色（React .tab-selected .tab-badge）；标签文本截断；标签关闭 X 全部显示（单标签也显示，关闭最后一页回到空状态）；简易模式内容顶部预留 42px（对应 React pt-[78px] 扣除原生标题栏 36px）；画布顶栏最大化高度改为窗口高−37；标签操作改由 TabStripActions 回传 switch/close/cancel。 |
| 验证 | cargo test --offline -p easycsv-app **75 passed**；实机打开示例：标签悬浮在暖色画布左上，显示 accent 浅底 + 关闭 X，画布/节点自窗口顶部展开。 |

**第五十八轮（滚轮区域隔离：日志区滚动不再缩放画布，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 滚轮穿透修复 | 画布 stack 下方的 low/canvas.rs 原先以整个 canvas rect 判断 inside_canvas，而底部停靠栏（日志/结果/运行）是覆盖在画布上的浮层，导致在日志列表滚动滚轮时全局 ui.input().scroll 仍触发画布缩放。现将画布可交互区域限制为 y ∈ [36, canvas_h - bottom_inset]：顶部排除 36px 悬浮标签条，底部排除当前停靠栏高度（含拖高/最大化后的高度），与 Tauri DOM 浮层拦截指针/滚轮事件一致；画布本身滚轮缩放、节点拖拽与手势不受影响。 |
| 验证 | cargo test --offline -p easycsv-app **75 passed**；实机在日志区滚动滚轮后画布缩放保持 100%，在画布空白处滚轮缩放正常变化到 67%。 |

**第五十九轮（命令面板鼠标悬停高亮，2026-12-27 续）**

| 范围 | 落地内容 |
|---|---|
| 悬停命中 | 修复两个问题：① CPUI 滚动区域会捕获 hit-test 热区，列表行 ow_resp.hovered() 在 ui.scroll() 内恒为 false，改为用上一帧行矩形 + 面板列表视口矩形（扣除标题/输入头部 35/79px）手动做指针命中；② 原先悬停写入 palette_selected 后又被键盘计算的局部 selected 覆盖，改为先合并悬停结果再统一写回。 |
| 交互语义 | 对齐 React CommandPalette：只有指针真实移动时才跟随悬停切换高亮行；FlowState.palette_pointer 记录上次有效指针（键盘帧 CPUI 可能不回报指针，保持旧值不视为移动），方向键导航后静止光标不会抢回选中；打开/关闭/清空查询时重置指针；悬停切换后 equest_repaint() 刷新 accent 浅底 + 左侧 2px 指示条。 |
| 验证 | cargo test --offline -p easycsv-app **75 passed**；实机打开命令面板将鼠标移到 hist 行，高亮与左侧指示条跟随到 hist；保持光标不动按 ↓，高亮移动到 plot 且不被静止光标抢回。 |

**第六十轮（完整功能迁移：AI 面板 + API Key、插件清单/安装/卸载、执行历史，2026-12-28）**

| 范围 | 落地内容 |
|---|---|
| AI 对话面板 | 新增 `crates/app/src/ai_parse.rs`（```json 对象/数组、编号多对象、带 `suggestion`/`commands`/`clarification` 响应解析，5 个单测）；`AiPanelState` 扩展会话标题、时间线、反馈/纠正、澄清、滚动标记、输入聚焦等状态；`Workbench` 增加 `sync_ai_config`/`start_ai_send`/`apply_ai_delta`/`apply_ai_finished`/`apply_ai_commands`/`apply_ai_sessions`/`apply_ai_session_loaded`/`new_ai_session` 等；`viewdock.rs` AI 分支全量重写：40px 头部（Cpu 图标、标题/已用 tokens、会话列表、清空、关闭）、欢迎态、用户右/助手左气泡与头像、时间线、复制/赞/踩、负反馈纠正模态、澄清选项、无 Key 提示+打开设置、有 Key 时 72px textarea + Send 按钮；左侧 160px 会话覆盖层（今天/昨天/更早分组、新建、重命名、删除确认、加载历史）；响应命令可写入画布节点并填参；i18n 按 v0.8.10 补齐。实机验证无 Key 态、会话列表、配置 Key 后发送（错误气泡正常显示）、自动生成标题「删除重复行」、会话列表出现「今天 · 删除重复行 · 14:02 · 2」。 |
| 设置 · AI 与 API Key | `settings.rs` AI 分组按 v0.8.10 重写：服务提供商/模型 select（200px，内置 DeepSeek/Qwen/GLM 模型表），切换服务商重置模型/接口并异步加载对应 Key；自定义提供商折叠面板（名称/Base URL/模型列表增删，写回 `ai_models`）；API Key 密码输入（可显隐）+ 保存/清除显式按钮 + 状态行（加载/有未保存更改/API Key 已保存/尚未配置）+ 内置服务商「获取API令牌」「查询余额」外链；保存/清除/配置变更后刷新 Workbench AI 缓存。 |
| 设置 · 插件清单 / 安装 / 卸载 | 插件分组重写：标题行显示 installed/total、打开插件目录、刷新；首次进入自动加载清单；错误横幅（重试/取消）、stale 提示、加载/空态；动态插件行（已安装/未安装、版本、大小、下载/取消/更新/打开主页/打开目录/卸载按钮，下载进度与取消状态）；下载加速前缀 200px 输入 + 保存 + 清除；卸载确认改为外层 absolute overlay 模态（380/400 宽、取消/ danger 确认）。实机验证插件清单加载为 1/3（xan 已安装 · 17.6 MB；DuckDB 未安装 · v1.5.6 · 35.3 MB；pinyin 未安装 · v0.1.0 · 1.2 MB），下载按钮与前缀输入/还原正常。 |
| 执行历史对话框 | `crates/app/src/history_dialog.rs` 重写：可拖动头部（搜索框与右侧按钮区排除，窗口内保留 80px 可见）、672×80vh 面板、搜索过滤（tabName/tabId/versionId/statusLabel/startedAt）、56px 行、选中展开（accent 左边条 + 耗时/版本/列数/行数/大小五列 + 输出预览）；`HistoryRecord` 新增 `pipeline_snapshot_hash`/`version_id`，`OutputSummary` 记录 columns/rows/bytes/preview，运行结束时从分支结果汇总并写入历史；`TabState.current_version_id` 随保存/恢复/删除版本维护；旧版纯文本记录回退显示。实机运行 dedup 生成第 3 条记录：摘要 217 行，展开显示 162 ms / 列 5 / 行 217 / 7.6 KB / 输出预览前 3 行；旧记录仍回退显示。 |
| 修复 | ① 设置对话框为 drawn-out absolute overlay，CPUI 会按帧清理 dialog key 导致打开约 2 帧后消失（表现为 AI 面板「打开设置」按钮无响应）；改为每帧刷新 `ui.open_dialog(SETTINGS_DIALOG_KEY)`，并把 AI 面板的打开设置延迟到下一帧设置渲染前执行。② `settings.rs` 左侧目录误用 `.fill()` 横向拉伸到 345px 挤压右列（API Key 说明竖排换行）；改为固定 176px + `h_fill()`。③ AI 会话覆盖层 `muted/30` 半透明透出底部标题，改为不透明 `muted`。 |
| 验证 | `cargo test --offline -p easycsv-app` **82 passed**；实机全流程验收：AI 面板无 Key/有 Key 发送与会话列表、设置 AI 布局与 API Key 未保存/保存状态、插件清单与下载前缀、执行历史搜索外展开/新记录预览/旧记录回退、关闭设置再打开正常。测试结束后已恢复 `target/debug/data/config.db` 备份并确认 `ai_api_keys` 为空。 |

**第六十一轮（文件工具 / 简易导出：宽对话框、分区卡片、结构化结果页、导出确认与列右键，2026-12-28）**

| 范围 | 落地内容 |
|---|---|
| 共享宽模态 | 新增 `crates/app/src/tools/modal.rs`：`tool_modal`（`ui.stack().absolute().inset(0)` + 20% 遮罩 + 居中圆角 8 面板、46px muted 头部 + 关闭 X、滚动 body、footer、每帧 `ui.open_dialog(key)` 保活、Esc/遮罩/关闭且可关闭时退出）、`tool_section`（圆角 8 + `border/50` + 编号圆标）、`stat_cells`（四列 muted 统计格）与数量/字节/耗时格式化辅助；格式转换 720px，其余工具 896px，CatCsv 720px，统一 85vh / max 720。 |
| 格式转换对话框 | `tools/convert.rs::render_convert_dialog` 全量换装：3 个编号分区卡片（源文件列表高 132 / 5 列目标格式 radio 卡片 / 输出位置 radio + 自定义目录输入）、进度/结果卡（spinner 进度、汇总、逐文件状态符号、打开输出/清除记录）与 footer 取消/关闭/开始；保留原扫描、文件/文件夹选择、目标切换、取消、打开位置、历史记录逻辑。 |
| 7 个工具结构化结果页 | 新增 `tools/simple_ui.rs`（约 1900 行），`tools/simple.rs` 引入 `SimpleToolOutcome` 结构化枚举并把旧 480px renderer 委托给新 sheet；`tools/simple_ui.rs` 重排 MergeExcel（工作簿/工作表与对齐/输出）、Separate（输入/分列规则/输出位置）、SplitLines（输入/拆分规则/输出位置）、Encoding（输入/编码/输出文件）、CsvDiff（选择文件/对比规则）、Clean（输入输出/清洗规则两列复选）、GroupEnum（输入/分组与序号/输出位置）、BatchSearch（输入/筛选条件/输出目录）、CatCsv（来源/输出）表单；结果卡按类型呈现：Merge 4 格+表头列+多输出/警告；Separate 4 格+good/bad 路径；SplitLines 4 格+输出目录与样例列表；Encoding 编码徽章+读取写入/耗时/输出 3 格+路径；Clean 3 格+未闭合引号警告+路径；GroupEnum 4 格+路径；CsvDiff 完成后整页切为 A↔B 徽章、图例统计、gutter 等宽 diff 表（equal 折叠行、added/removed/modified 行、changed 列高亮）、编辑对比设置回表单；结果卡带打开位置/清除结果。 |
| `SimpleExportDialog` | `workbench/render.rs::render_simple_export_dialog`：380px 卡片 + 20% 遮罩，CSV/Excel (.xlsx) 分段（切换替换 `.csv/.xlsx` 扩展名），CSV 分隔符下拉（`,` `;` Tab `|` `^`），只读文件名 + 保存到源文件所在目录提示，取消/运行并导出；`build_simple_export_path` = `<源目录>/<base>_easycsv_<stamp>.<ext>`；`app.rs` 新增 `simple_export` / `pending_simple_export`，提交后先 `start_run`，成功后调用 `TaskEngine::export_simple_result`：CSV 经 `reserialize_csv_delimiter` 按目标分隔符重写，XLSX 在系统临时目录写 CSV 后调用 `csv_to_xlsx` 再把结果移动到目标；`SimpleExportFinished` 更新 tab 导出状态为「已导出到 …」或 `run_error`。 |
| 简易预览表与列右键 | `render_simple_preview_table` 账本式预览（`#` gutter 38px、32px 表头/34px 行、数值右对齐、空值 12×1 短横线、行分隔线、最多 16 行）；列头右键打开 208px 快捷菜单：仅保留空值 / 排除空值 / 向下填充空值 / 按此列去重 / 复制列名 / 复制该列数据 / 删除此列 / 仅保留此列；动作分别生成 `search(select, empty)`、`search(select, non-empty)`、`blank(select)`、`dedup(select)`、`drop(selection)`、`select(selection)` 命令步骤并插入简易线性链（`FlowState::simple_steps/add_simple_command/remove_simple_step`，`ensure_simple_chain` 覆盖 Filter + Command），步骤卡显示「表格操作」、节点标题与参数摘要（`--flag` / `name=value`）；复制动作用 `ui.copy_text`。 |
| 修复 | ① `tool_modal` 关闭按钮 `.icon_only()` 缺 `.tooltip` 触发 CPUI `icon-only button needs a tooltip` panic（点击格式转换首帧退出）→ `tool_modal` 增加 `locale`，使用 `t(locale, "header_close")`。② `reserialize_csv_delimiter` 原先先 `trim()` 导致实际 Tab 字符被清空后回落逗号 → 按 `\t`/`\\t`/Tab 先判定、再单字节判断，并补 2 个单测。③ 格式转换首个 sheet 提示缺 i18n key 显示「?」→ 使用内联 `tr` 文案。④ 分离结果第 4 格分隔符原固定「—」→ 读取当前输入分隔符（Tab 显示 Tab）；CSV 对比结果态隐藏 footer「运行」按钮。 |
| 验证 | `cargo test --offline -p easycsv-app` **83 passed**；`cargo test --offline -p easycsv-core` **242 passed**（含 `reserialize_csv_delimiter` 新增 2 测）。实机验收：简易预览表列头右键、排除空值 / 仅保留此列生成命令步骤、删除步骤；`SimpleExportDialog` Excel 导出文件落盘（11446 字节）与 CSV 分号导出（排除空值后内容 `日期;地区;品类;金额;数量`）；格式转换及 9 个文件工具宽对话框逐个打开；MergeExcel（2 工作簿→430 行 XLSX）、Separate（219 好行输出）、SplitLines（11 文件 219 行）、Encoding（utf-8→gbk 7.7KB→6.9KB）、CsvDiff（diff 表+图例）、CleanChars（3 格统计）、GroupEnum（219 行/6 组）结果页实机检查。 |

**第六十二轮（较重的交互细节：输入节点列改名/筛选/快捷操作，表达式与 SQL 编辑器逐像素对齐，2026-12-28）**

| 范围 | 落地内容 |
|---|---|
| 输入节点列头改名 | `flow/canvas.rs`：`FlowState` 新增 `input_renames` 待保存列名映射、`input_rename_edit` / `input_rename_focus` 内联编辑状态；表头单元格改用带响应的容器（28px 行高 + hover accent/8），双击进入 `text_input` 自动聚焦全选，Enter/失焦提交、Esc 取消；提交时与原始表头比较，转回原名会自动移除待保存项；显示表头按待保存映射替换；页脚在有待保存改名时切换为 warning 软底「列名已修改」+「保存为 rename 步骤」按钮，点击经 `add_quick_command` 写入 `rename` 命令（`columns=col1,col2,…`）并清空待保存；重复列名时在页脚上方显示 24px warning 警告条 `重复列名：地区(2)`，并自适应压缩预览行高以保持 500×236 卡片。 |
| 列头/数据格快捷操作 | 输入节点表头与数据格都挂右键响应并登记 `control_rects`（阻断画布连线/拖动）；右键打开 208px 列菜单（`ColumnMenu`：快捷操作标题 24px、10 项 26px、5 条分隔线，按 `canvas_rect.h - bottom_inset` 钳制避让底部停靠栏）：筛选…（新增 Filter 节点并打开表达式编辑器）、重命名列、仅保留空值、排除空值、向下填充空值、按此列去重、复制列名、复制该列数据、删除此列、仅保留此列；即时动作走 `FlowState::add_quick_command`（预填 `search/blank/dedup/drop/select` 参数、步骤标签如「按此列去重 · 地区」、不破坏高级边），复制列数据通过 `copy_column_request` 由 `app.rs` 读当前 tab 全部行 `\n` 拼接后 `ui.copy_text`。 |
| 表达式编辑器逐像素对齐 | 新增 `expression/chrome.rs`：`POPOVER_WIDTH=420`/`ROW_HEIGHT=28`/`MIN_ROWS=3`/`MAX_ROWS=6`/`CHROME=40`、文本宽度估算、自动高度（210–330）、`measure_popover` 锚定 caret 行并在下方不足时上翻、`PopupRow`/`PopupFooter`/`render_popup`（popover 底、圆角 8、阴影；行 px8 gap10，code 24 mono10、label mono13 medium 已输入前缀 accent、签名 mono11 右对齐、active 行 bg accent/10 + 左侧 2px accent 指示条；footer 32px kind·description + KBD 芯片或「无匹配」+Esc）；`overlay.rs` 换 v0.8.10 `--syntax-*` 亮/暗色并新增 operator 色、paint 背景改 `theme.background`；`editor.rs` 重写为圆角 6 边框 + focus accent/ring 容器、代码区 p12 mono13 行高 22 自动高、28px 签名条（当前函数 `lower(s)` 用 `rich_text` 画当前参数 accent 下划线 + `1 / N`，无函数显示「输入列名、函数或运算符」/英文）、补全锚定 caret、Enter 换行关补全、Tab 接受或插两空格、Esc 先关补全再关 Sheet。 |
| DuckDB SQL 编辑器逐像素对齐 | `expression/duckdb.rs::render_duckdb_sql_dialog` 重写：顶部「插入模板」+ 8 个 22px 圆角 chip（显式宽度 `len*6.6+20` 保证 CPUI 首项样式一致且单行不换行，flex-wrap 窄窗口自动换行），点击追加模板、去尾换行并替换 `table_name`，refocus + caret 置尾；编辑区圆角 6 边框 + focus accent/ring、p8 mono14 行高 1.5、自动高 240–400、`--syntax-*` 前景色（keyword/function/string/number/operator/column/comment）；与表达式共用 `chrome` 补全浮层（kw/fn/col/tbl code、label 前缀 accent、SQL 签名、footer 键帽），Enter/Tab/↑↓/Esc 行为与表达式一致；移除旧全宽建议按钮列表与语法图例。 |
| 验证 | `cargo test --offline -p easycsv-app` **85 passed**（新增 `quick_column_command_keeps_advanced_edges_untouched`、`column_menu_geometry_clamps_inside_the_canvas`）；`cargo test --offline -p easycsv-core` **242 passed**。实机验收：输入节点列头右键菜单 10 项（避让底部停靠栏）、重命名列与双击改名（自动全选、Enter 提交、Esc 取消、失焦提交、重复列名警告条、保存为 rename 步骤生成 `columns=日期,区域,品类,…`）；右键「按此列去重」生成带「按此列去重 · 地区」标签与 `select=地区` 参数的步骤；数据格右键同样弹出列菜单；右键「筛选…」打开表达式 Sheet；输入 `co` 展示 4 行函数补全浮层（fn 前缀、签名、footer 键帽 + active 指示条）、输入 `lower(` 展示签名条 `lower(s)`（s 带 accent 下划线）与 `1 / 1`；DuckDB SQL 编辑器模板 chip 单行一致、SQL `sel` 补全与模板追加正常。 |

**已知取舍 / 遗留（第五轮后，P2 剩余）**

1. 多分支细节收尾：按标签页分组的运行菜单与并发提示、运行面板分支时间线与每分支重跑/取消、分支页签显示分支行数与小步骤链；
2. 设置分组滚动联动等细节；
3. 命令面板非连续子序列模糊命中高亮；手势提示键帽绘制；输入节点列快捷菜单的 React guided 子菜单（Text/Number/Replace/Date/Analyze）尚未接入 QuickActionDialog；
4. 视图面板内部（版本控制当前版本标记/标签/重命名/清空、数据概览排序/唯一值/示例统计）、管道变量添加/删除；AI 面板已在第六十轮完成，但真实联网对话/命令执行与插件实际安装下载仍待有网环境实机复验。

---

## 13. 后续批次建议顺序

1. **P0 视口级结构**：底部停靠栏改为 fixed 浮层 + 最大/调高；简易模式按 `SimpleWorkspace` 重排；画布工具竖栏替换顶部工具栏。
2. **P1 功能缺口补齐**：文件菜单保存/导入/导出工作流、帮助中心/关于、批量筛选/合并 CSV、主题色与外观持久化、最近文件。
3. **P2 细节打磨**：设置模态与分组卡片、结果分支面板/日志 meta 托管、标签重命名与运行读数、命令面板附加分组/高亮、输入表节点。