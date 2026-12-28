# 098 · CPUI 原生 UI 与 main（v0.8.10）UI 对齐清单

> 基线：**main = `b3ed213`（tag `v0.8.10`，Tauri + React 前端 `src/**`）**；
> **cpui = `d0fcc63`（CPUI 原生壳 `crates/app/src/**`）**。
> 对比方式：逐屏对照 main 的 React 组件 / Tailwind class / CSS token 与 `crates/app/src/**` 的 CPUI 绘制代码；
> 状态：✅ 本轮已改　◐ 部分对齐　⏳ 待后续批次。
>
> 说明：097 已记录 CPUI 与 v0.8.10 的首轮对齐；本文是**在 097 之后的二次核对**，只列当前仍不一致的 UI 项，
> 以及 097 中已过期、需要更正的标记。React 旧前端（`src/**`）在迁移期保持双轨（见 096），
> 本文的「CPUI」均指原生壳 `crates/app`。

---

## 0. 总览

| 区域 | 仍存在的差异 | 本轮处理 | 后续 |
|---|---|---|---|
| 右侧 ViewDock | 4 | 批次 1：✅ 删除「血缘」面板；拖拽条双击恢复 320 宽。批次 2：✅ DockHeader 统一头部；✅ 数据概览行样式/标尺/排序/详情；◐ 版本控制保存 composer/搜索/空态/当前标记。批次 3：✅ 变量面板添加/删除/分组/引用展开/行菜单/清空确认；◐ 版本面板补标签与清空全部。批次 4：✅ 版本行（时间线圆点 + 元信息 + 标签 + 差异汇总 + `…` 行菜单）、行展开 diff（对比基准 + `+ − ~` 步骤/连线）、列表/时间线切换与嵌套缩进、内联重命名/打标签、底部清除全部；✅ AI 图标改为 `Sparkle`。批次 5：✅ 恢复/删除改用 `alert_dialog` 二次确认；✅ 标签胶囊带 `×` 移除；✅ 对比基准改用可搜索 `combobox` | — |
| 画布状态与图例 | 4 | 批次 1：✅ 左下「步数 │ 已保存/未保存 │ 相对时间」；右下键帽手势图例；移除右下缩放读数。批次 2：✅ 进度轨扫光与 2.5s 淡出。批次 3：✅ 命令面板非连续子序列模糊高亮 | — |
| 底部停靠栏 | 5 | 批次 1：✅ 运行页签改为分支时间线（RunPanel）+ 头部状态计数 + 重跑/运行剩余/取消。批次 2：✅ 结果 meta 移入停靠栏头部并去描边、移除多余导出/查看源按钮。批次 3：✅ 结果页签按分支生成（移除正文分支子页签）。批次 6：✅ 日志行内标签页徽标点击复制标签页名（toast 反馈）；✅ 结果表 13px 字号 + 确认 CPUI 表头固定/双向按需滚动 | — |
| 设置对话框 | 3 | 批次 1：✅ 底部动作栏对齐（无关闭按钮、恢复默认即时生效 + 3s 反馈）。批次 3：D2 更正为无需改动（main 单分组页面无滚动联动） | — |
| 标题栏 / 菜单 / 标签条 | 5 | 批次 3：✅ 标签完成/失败药丸底色。批次 4：✅ 运行菜单改为 popover 按标签页分组（当前标签置顶、运行中/排队中/空闲、每行状态点/进度/停止·分支·执行、分支选择子视图、底部并发提示 + `Ctrl R` 键帽；保留「运行并导出当前标签页」入口）。批次 5：✅ 菜单触发按钮展开态高亮（`bg-primary/12` + accent 文字）；✅ 更新菜单项绿点 + 版本号；✅ 最小化/最大化改为 46px 全高 hover 自定义按钮 | — |
| 工具 / 命令面板 | 2 | 批次 3：✅ 目标格式卡片确认已对齐（main 亦仅名称+扩展名）；✅ 命令面板模糊高亮 | — |

---

## 1. 右侧 ViewDock（设计 076）

参考：main `src/modules/pipeline/ViewDock.tsx`、`viewPanels.ts`、`panels/VersionControlPanel.tsx`、`src/modules/data-preview/DataProfilePanel.tsx`、`DataProfileRow.tsx`、`src/modules/variables/VariablePanel.tsx`、`src/components/ui/DockHeader.tsx`。

| # | 项 | main（v0.8.10） | CPUI 当前 | 状态 / 处置 |
|---|---|---|---|---|
| A1 | 面板集合 | 4 个：版本控制 / 数据概览 / 管道变量 / AI；**数据血缘面板已删除**（commit `5682ffc`，含导出与存储） | 5 个：版本 / 概览 / 变量 / AI / **血缘** | ✅ 本轮从 `ViewPanel::ALL`、`render_view_dock` 与 `viewdock.rs` 删除 `Lineage` 面板、`compute_column_lineage` 及相关单测/i18n key |
| A2 | 拖拽条 | 左侧 6px 拖拽条，拖动 280–420；**双击恢复默认 320** | 4px 拖拽条，拖动 280–420，无双击恢复 | ✅ 本轮拖拽条支持双击恢复 `view_width = 320` |
| A3 | 面板头部 | 统一 `DockHeader`：36px 行（13px medium 标题）+ 可选 24px meta 行（10.5px 数字）+ 专属 actions（版本保存、概览刷新）+ 26px 关闭按钮；底部 `border-border-soft` | 34px 行（12.5px medium 标题）+ 仅关闭按钮；65% 分隔线；无 meta / 专属 actions | ✅ 批次 2：`dock_header` 统一 36px + 13px medium 标题 + meta 行 + actions 槽（版本「保存版本」soft 按钮、概览刷新图标）+ 26px 关闭；分隔线 60%（受面板 12px 内边距限制，横线内缩 12px） |
| A4 | 版本控制面板 | 保存版本 composer（消息 + 标签 + 主按钮）、搜索、列表/时间线切换、当前版本标记、行展开 diff、行菜单（恢复/对比/打标签/重命名/删除）、清空全部 | `id` 行 + 名称输入 + 保存主按钮 + 简单列表（恢复/删除） | ◐ 批次 2：头部「保存版本」打开 composer（描述输入 + 步骤/连接 facts + 保存/取消）；meta 行显示版本数 + 工作区未保存提示；搜索框；空态标题/描述/「保存当前管道」；无匹配态 + 清除搜索；当前版本徽标 + accent 描边。批次 3：composer 新增标签输入（逗号分隔、存 `VersionEntry.tags`、兼容 React JSON）；搜索匹配标签；行显示 `#标签` 胶囊；底部「清除所有版本」+ 二次确认。批次 4：行改为 React 日志行样式（时间线圆点 + 名称 + `时间 · N 步 · N 连接` + 前 2 个标签 + 与父版本差异 `+n −n ~n` + 当前标记 + `…` 行菜单：编辑描述/编辑标签/恢复/删除）；点击行展开 diff（对比基准下拉：当前工作区或任一版本，`+`/`−`/`~` 步骤与连线增删、无变化提示、恢复/删除）；行内编辑器（Enter/保存提交、Esc/取消，重命名与追加标签写回 `versions` 并持久化）；`VersionEntry` 新增 `parentId`（保存时继承 `current_version_id`）；底部栏「列表 / 时间线」切换 + 「清除所有版本」，时间线按 `parentId` 嵌套缩进（深度上限 2 级缩进）；行时间标签按今天/昨天/月日/完整日期本地化。批次 5：恢复/删除改为 CPUI `alert_dialog` 二次确认（删除带版本名 + danger）；行内标签胶囊带 `×` 点击移除并持久化；对比基准改用 `ui.combobox`（可输入过滤）。**微差**：标签移除常显 `×`（main hover 才显）；确认弹窗为 CPUI 原生 AlertDialog 样式 |
| A5 | 数据概览面板 | 行：chevron + 字段名 + 缺失计数（warning）+ 类型 + 完整度标尺；展开：min/mean/max 三列 + sum/非空，或文本长度标尺 + min/max；头部刷新按钮与 meta；排序（默认 / 缺失最多） | 卡片式折叠行 + 搜索框 + 简易统计文字（sum/mean 或 min/max） | ✅ 批次 2：头部刷新图标 + meta 行（总行数 · 列数 · 有空值列数）；行改为 chevron + 字段名 + 缺失计数（warning）+ 类型 + 完整度标尺（实心非空 + warning 缺失尾段）；展开为 min/mean/max 三列 + 求和/非空，文本为长度条 + 最小/最大长度 + 非空/缺失或字典序 min/max；计数 + 列序/缺失排序切换；无匹配标题/提示/清除搜索（长度标尺简化为 2px 线，未画刻度） |
| A6 | 管道变量面板 | 空态说明 + 添加按钮；按「待填写 / 已就绪 / 仅管道引用」分组；行展开引用、就地改默认值、类型下拉、行菜单（声明/删除）、面板菜单清空 | 引用列表 + `{{name}}` 胶囊 + 值输入框 | ✅ 批次 3：空态（标题/两行说明/添加按钮）；添加表单（名称校验 + 类型下拉 string/number/path + 添加/取消 + 规则提示）；三组（待填写 warning / 已就绪 / 仅管道引用）与组计数；行内 `{{name}}`、引用计数展开引用列表、默认值点击就地编辑（Enter/失焦提交、Esc 取消）、`…` 行菜单（类型切换/复制 `{{name}}`/删除）、仅引用行「声明」；面板头部 `…` 菜单「清除全部变量」+ 确认；底部汇总（变量数 · 待填写数 · 仅引用数）。**说明**：声明列表为会话内状态（与 CPUI 原 `tab.variables` 一致，未持久化到 session） |
| A7 | AI 面板图标 | 竖栏 Bot 图标 | CPUI 无 Bot 图标，使用 `MessageSquare` | ✅ 批次 4：改用 CPUI `IconName::Sparkle`（关键词含 ai/generate，语义接近 Bot） |

---

## 2. 画布状态与手势图例（设计 082 / 033）

参考：main `src/modules/pipeline/FlowPanel.tsx`（状态行 1610–1645）、`overlays/GestureLegend.tsx`。

| # | 项 | main（v0.8.10） | CPUI 当前 | 状态 / 处置 |
|---|---|---|---|---|
| B1 | 左下状态 | `N steps │ ● 未保存/已保存 │ 相对时间`（11px muted；未保存 warning 点、已保存 success 点；`刚刚 / Ns / N 分钟前 / N 小时前 / N 天前`） | `N 步 │ 手势提示` | ✅ 本轮改为步数 + 保存状态点/文字 + 相对时间；`FlowState` 新增 `dirty` 与 `last_saved_unix`，运行 / 保存脚本 / 导出工作流 / 保存版本时 `mark_saved()` |
| B2 | 手势图例 | 右下角键帽：`[左键] 框选 · [右键] 划线 · [Space]+[左键] 平移 · [滚轮] 缩放`；平移工具时换成 `[左键] 平移 · [Shift]+[左键] 框选`；交换鼠标键/锁定后文案跟随；锁定追加「只读」；多选浮条出现时隐藏 | 左下纯文字提示，随锁定/交换/框选切换 | ✅ 本轮改为右下键帽图例（`<kbd>` 样式 18px 高、圆角 3、1px 边框、mono 9.5px），多选 ≥2 时隐藏 |
| B3 | 缩放读数 | 画布右下无缩放徽标（缩放在画布菜单内显示） | 右下 `100%` 纯文字 | ✅ 本轮移除（画布 More 菜单已有 `重置缩放 100%`） |
| B4 | 运行进度轨 | 2px 轨道 + 扫光动画；成功 2.5s 后淡出，失败保留 | 静态 2px 色条（运行中 accent / 成功 success / 失败 danger），一直保留 | ✅ 批次 2：运行中 96px 扫光段循环移动；成功 2.5s 线性淡出（期间请求重绘）；失败保持 danger |
| B5 | 命令面板高亮 | 非连续子序列模糊命中也会高亮 | 仅整段子串或按空白分词高亮 | ✅ 批次 3：子串/分词均未命中时回退为按顺序的子序列扫描并高亮命中字符 |

---

## 3. 底部停靠栏（设计 084 / 086）

参考：main `src/components/layout/BottomDock.tsx`、`src/modules/runs/RunPanel.tsx`、`RunRow.tsx`、`src/modules/results/ResultsPanel.tsx`、`src/modules/logs/LogPanel.tsx`。

| # | 项 | main（v0.8.10） | CPUI 当前 | 状态 / 处置 |
|---|---|---|---|---|
| C1 | 运行页签 | 仅当前标签页存在运行分支时出现；内容为 `RunPanel` 分支时间线：序号 / 步骤链 / 状态灯+文字 / 当前步或错误 / 耗时 / 「结果」「重跑」；底部：`{n} 条分支未运行` + 「运行剩余」，或运行中「取消执行」；头部 meta 显示运行中/完成/失败计数 | 页签常驻，计数为历史条数；内容为执行历史表（时间/标签/状态/行数/耗时/摘要 + 清空） | ✅ 本轮改为分支时间线（`render_run_panel`）；`DockActions` 新增 `open_branch_result / rerun_branch / run_remaining / cancel_run`；`Workbench::start_run_with_selection` 支持单次运行选择；执行历史仍由日志头部「历史」按钮打开对话框 |
| C2 | 结果页签 meta | 无内部分割线，元信息直接排在标签行（分支徽标 + 步骤链 + rows × cols + 复制格式菜单） | 结果区顶部有 badge/按钮描边行 + 导出 CSV / 查看源 | ✅ 批次 2：元信息移入停靠栏头部 meta 槽（分支徽标、编号步骤链、`{rows} 行 x {cols} 列`（截断为「前 N 行」）、复制 CSV/Markdown 下拉）；正文只剩表格或错误卡；移除导出 CSV / 查看源按钮（导出仍由运行菜单「运行并导出」提供）。CPUI 在 meta 后保留 `· 耗时` 后缀（main 不显示耗时）；分支子页签待 C5 迁移 |
| C3 | 日志行内标签页复制 | 行内标签页徽标可点击复制标签页名 | 整行双击/Enter 复制整行（制表符分隔） | ✅ 批次 6：标签页列改用 `TableRow::cell` 自绘胶囊徽标（hover 高亮 + tooltip），单击 `ui.copy_text(tab_name)` 并 toast「已复制标签页名: {tab}」；保留整行双击/Enter 复制整行 |
| C4 | 结果表 | 13px 字号、表头吸顶、按需双向滚动条 | 12.5px、数值列右对齐、CPUI 原生表格（表头不吸顶） | ✅ 批次 6：正文单元格改为 13.0px；复核 CPUI `ui.table` 表头本就在虚拟滚动体之外（垂直吸顶，水平随列滚动），默认 `Scrollbar::Hover` 按需显示横/竖滚动条。**说明**：表头字号由 CPUI 主题固定（未单独改 11px）；未实现 main 的吸顶行号列 |
| C5 | 结果页签 | 每个结果分支一个页签（`result:i`），无结果时不出现结果页签 | 单个常驻「结果」页签，内部再用分支子页签切换 | ✅ 批次 3：停靠栏按分支生成结果页签（`分支 01` 等，计数为行数 / 「前 N 行」/「失败」，首个页签带未读点）；点击切换 `select_branch` 并打开结果；无结果时回退日志页签；移除正文内的分支子页签 |

---

## 4. 设置对话框（设计 091 / 030）

参考：main `src/components/setting/SettingsDialog.tsx`（底部 330–345 行）。

| # | 项 | main（v0.8.10） | CPUI 当前 | 状态 / 处置 |
|---|---|---|---|---|
| D1 | 底部动作栏 | 56px 高、顶部 1px `border-border`；左「改动即时生效并自动保存」；右**仅**「恢复默认」按钮（点击立即恢复，按钮显示对勾 3s）；**无关闭按钮** | 左自动保存提示（带时间）+ 右「恢复默认」（二次确认）+「关闭」 | ✅ 本轮：删除「关闭」按钮；文案改为 `settings_live_note`；恢复默认改为即时生效并在 3s 内显示「已恢复默认」（CPUI 无独立 Check 图标，以文案反馈） |
| D2 | 分组滚动联动 | v0.8.10 设置改为单分组页面（普通态只显示当前组），不存在跨组滚动联动 | 单分组页面 | ✅ 更正：无需改动（098 初版按旧版多组滚动误记） |
| D3 | 分组结构 | 9 组：常规 / 数据与画布 / 窗口与通知 / 并发与日志 / 快捷键 / 插件 / AI / 更新 / 维护与数据；单分组页面，搜索时展示全部命中组 | 同为 9 组、单分组、搜索灰化 + 命中组展示 | ✅ 已对齐（更正 097 §9.10 的滞后标记：窗口/通知/托盘项已在「窗口与通知」组） |

---

## 5. 标题栏 / 菜单 / 标签条

参考：main `src/app/App.tsx`、`src/components/menu/MainMenu.tsx`、`src/modules/data-preview/HomeView.tsx`。

| # | 项 | main（v0.8.10） | CPUI 当前 | 状态 / 处置 |
|---|---|---|---|---|
| E1 | 菜单触发按钮展开态 | 展开时 `bg-primary/12` | 仅 hover `accent/10` | ✅ 批次 5：`NativeApp.open_menu` 跟踪当前展开菜单（点击触发按钮切换、`dropdown_menu`/运行 popover 返回 `None` 时清除），`menu_trigger` 展开时 `accent/12` 底 + accent 文字；运行按钮随 popover 展开态高亮 |
| E2 | 更新菜单绿点 | 有新版本时菜单项显示绿点 | 显示版本号，无绿点 | ✅ 批次 5：Help 菜单「检查更新」改为自绘行（hover `muted`、检查中灰化），有新版本时显示 6px success 绿点 + 版本号；说明：自绘行不触发 `menu_item` 自动关闭，点击后菜单需 Esc/点击外部关闭 |
| E3 | 运行菜单 | 按标签页分组（当前标签置顶 + 分隔线），分组 运行中/排队中/准备中/空闲；多分支打开 BranchPicker；底部并发提示 + `Ctrl R` 键帽；运行按钮本身打开菜单（非立即运行），流水线为空禁用，运行中 muted + 底部忙碌线，其他标签运行中显示圆点 | 4 项当前标签菜单（运行当前 / 运行并导出 / 运行所有空闲 / 取消）+ 分支勾选列表 | ✅ 批次 4：下拉改为 320px popover；按运行中/排队中/空闲分组（CPUI 无 preparing 状态），组内当前标签置顶；行 = 状态点 + 标签名 + 只读进度/失败/分支数 + 尾部动作（停止 / 分支 › / 执行）；多分支行进入分支选择子视图（勾选/全选/返回/运行，写回 `selected_branches`）；底部并发提示 `最多同时 N 个` + `Ctrl R` 键帽；保留「运行并导出当前标签页」入口。后续对齐 Tauri：删除独立下拉箭头，运行按钮本身作为菜单触发（点击只开/关菜单，不再立即运行）；当前流水线无步骤时禁用；当前标签运行中按钮变 muted + 底部 2px 呼吸忙碌线；其他标签运行/排队时标签后显示 6px accent 圆点；行点击按状态切换标签 / 打开分支选择 / 直接运行；`Ctrl R` 仅在当前流水线非空且未运行时触发 |
| E4 | 标签完成/失败徽标 | 药丸底色（完成 success-soft / 失败 destructive/10） | 仅 6px 状态圆点 | ✅ 批次 3：完成/失败改为 16px 药丸（success/10、danger/10 + 文字 + tooltip） |
| E5 | 窗口按钮 hover | 46px 宽、标题栏空白 hover、关闭按钮红底 | 关闭按钮红底已对齐，其余为 CPUI 原生按钮 | ✅ 批次 5：最小化/最大化改为 46×36 自定义按钮（整块 hover `foreground/8` + 14px 图标 + tooltip）；关闭仍用 CPUI `TitleCloseButton`（红底 hover）。说明：不再使用 CPUI `.maximize_button()` 的原生贴靠提示 |

---

## 6. 工具 / 命令面板

| # | 项 | main（v0.8.10） | CPUI 当前 | 状态 / 处置 |
|---|---|---|---|---|
| F1 | 格式转换目标格式卡片 | 9 项目标格式卡片：名称 + 扩展名 + 选中描边（main 亦无图标/描述） | 5 列卡片（名称 + 扩展名 + 选中描边） | ✅ 批次 3 复核：已对齐，无需改动 |
| F2 | 命令面板 | 620px 浮层；空查询按 14 类命令目录（仅命令类带 `01`–`14` 编号，当前管道/最近文件/标签页无编号）；输入后合并为单列扁平排序结果（分数：精确 100 / 前缀 80 / 包含 60 / 拼音首字母 55 / 元信息 30；同分按 命令→步骤→标签页→文件 排序）；搜索行右侧显示来源；行 34px、名称自适应、描述最多 220px、命令/步骤等宽字体；`⇧↵ 文档` 打开命令文档；空态标题「没有匹配「{query}」的入口」+ 拼音提示；面板底色 `--popover` | 分组搜索结果、固定 148px 名称列、无来源列、无拼音首字母、无文档快捷键、带原生/插件标签 | ✅ 后续对齐：空查询目录与编号、搜索扁平排序（含拼音首字母与元信息匹配）、行布局/字体/来源列、`⇧↵ 文档`（命令文档对话框：描述 + 参数列表，参数浮层帮助按钮共用）、空态与页脚文案/键帽、面板 `popover` 底色与响应式宽度/高度 |

---

## 7. 本轮实施记录（批次 1）

| 文件 | 内容 |
|---|---|
| `crates/app/src/workbench/mod.rs` | `ViewPanel` 移除 `Lineage`；`start_run` 拆出 `start_run_with_selection`（单次选择，不改写 `selected_branches`） |
| `crates/app/src/workbench/viewdock.rs` | 删除血缘面板渲染、`ColumnLineage` / `compute_column_lineage` 与相关单测；拖拽条双击恢复 320 宽 |
| `crates/app/src/workbench/render.rs` | 运行页签改为分支时间线（`render_run_panel`）+ 头部运行状态计数；页签仅在存在分支时显示；`DockActions` 新增运行相关动作；移除历史表渲染 |
| `crates/app/src/flow/canvas.rs` | `FlowState` 新增 `dirty` / `last_saved_unix` / `mark_saved()`；左下状态改为「步数 │ 已保存/未保存 │ 相对时间」；右下键帽手势图例；移除右下缩放读数 |
| `crates/app/src/settings.rs` | 底部动作栏：删除「关闭」按钮，恢复默认即时生效 + 3s「已恢复默认」反馈，文案改 `settings_live_note` |
| `crates/app/src/i18n.rs` | 新增保存状态/相对时间/手势图例/运行面板文案（中英）并加入完整性测试清单；移除血缘 key |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**（原 85，删除 2 条血缘单测）；`pnpm check:index` 通过（182 paths）。

---

## 7.1 批次 2 实施记录

| 文件 | 内容 |
|---|---|
| `crates/app/src/workbench/viewdock.rs` | 新增 `dock_header`（36px 标题行 + 13px medium + meta 行 + actions 槽 + 26px 关闭 + 60% 分隔线）与 `soft_primary_button`；概览面板重写为行样式/完整度标尺/缺失计数/排序切换/展开详情/无匹配态 + 头部刷新动作与 meta；版本面板改为头部「保存版本」打开 composer（描述 + facts + 保存/取消）、meta（版本数 + 未保存提示）、搜索、空态/无匹配态、当前版本徽标 |
| `crates/app/src/workbench/mod.rs` | `TabState` 新增 `profile_sort_missing` / `versions_search` / `version_composer_open` |
| `crates/app/src/workbench/render.rs` | 新增 `render_result_meta` 渲染到停靠栏头部；`render_result` 只保留分支子页签、错误卡与结果表，移除结果区顶部 meta 行与导出 CSV / 查看源；移除 `DockActions.export_request` |
| `crates/app/src/flow/canvas.rs` | `FlowState` 新增 `rail_seen` / `rail_since`；顶部 2px 进度轨运行中扫光、成功 2.5s 淡出、失败保持 |
| `crates/app/src/app.rs` | 移除结果导出请求接线（`export_clicked_tab`）；导出仍由运行菜单「运行并导出」触发 |
| `crates/app/src/i18n.rs` | 新增概览/版本/结果 meta 文案（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**。

---

## 7.2 批次 3 实施记录

| 文件 | 内容 |
|---|---|
| `crates/app/src/workbench/viewdock.rs` | 变量面板重写：`variable_row` / `render_declared_variable_rows` / `variable_group_header` / `valid_variable_name`；空态、添加表单（名称校验 + 类型下拉 + 规则提示）、待填写/已就绪/仅引用三组、引用展开、默认值就地编辑、行菜单（类型/复制/删除）、声明、面板 `…` 菜单「清除全部变量」+ 确认、底部汇总；版本面板：composer 标签输入、行 `#标签` 胶囊、搜索匹配标签、底部「清除所有版本」+ 确认 |
| `crates/app/src/workbench/mod.rs` | `VersionEntry` 新增 `tags`（JSON 读写兼容）；新增 `VariableDecl`；`TabState` 新增变量声明/编辑/菜单/确认字段与版本标签/清空确认字段；打开新文件重置变量状态 |
| `crates/app/src/workbench/render.rs` | 停靠栏页签改为动态列表：日志 / 运行（有分支时）/ 每个有结果或错误的分支一个结果页签（`分支 01`，计数为行数/「前 N 行」/「失败」，首结果页签带未读点）；点击结果页签 `select_branch`；移除结果正文内的分支子页签 |
| `crates/app/src/app.rs` | 标签完成/失败由圆点改为 16px 药丸（success/10、danger/10 + 文字 + tooltip）；命令面板高亮增加非连续子序列回退 |
| `crates/app/src/i18n.rs` | 新增变量面板/版本标签/清空/结果截断文案（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**。

---

## 7.3 批次 4 实施记录

| 文件 | 内容 |
|---|---|
| `crates/app/src/workbench/viewdock.rs` | 版本面板重写为日志行：`version_rows`（列表/时间线按 `parentId` 嵌套）、`graph_snapshot` / `diff_snapshots` / `version_summary` / `version_diff_against`、`version_time_label`（今天/昨天/月日/完整日期）、`VersionRowView`；行内圆点 + 名称 + 元信息（时间·步数·连接·标签·差异汇总·当前）+ `…` 行菜单（编辑描述/编辑标签/恢复/删除）；展开 diff（对比基准 `ui.select`、`+ − ~` 步骤与连线、无变化提示、恢复/删除）；行内编辑器；底部栏列表/时间线切换 + 清除全部 |
| `crates/app/src/workbench/mod.rs` | `VersionEntry` 新增 `parent_id`（JSON `parentId` 读写）；新增 `VersionEditor` / `VersionEditorKind`；`TabState` 新增 `versions_timeline` / `version_expanded` / `version_compare_target` / `version_editor`；打开新文件重置版本面板瞬时状态；AI 竖栏图标改为 `IconName::Sparkle` |
| `crates/app/src/app.rs` | 运行菜单改为 `ui.popover`（320px）：运行中/排队中/空闲分组 + 当前标签置顶；行状态点/进度/失败/分支数 + 停止/分支/执行按钮；分支选择子视图；底部并发提示 + `Ctrl R` 键帽；保留「运行并导出当前标签页」；新增 `NativeApp.run_picker_tab`、`run_tab` / `cancel_tab` 动作与 `run_action_button` / `tab_run_state` / `tab_branch_names` 辅助 |
| `crates/app/src/i18n.rs` | 新增版本行/diff/时间/编辑器与运行菜单分组/停止/分支/并发提示文案（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**；`pnpm check:index` 通过（182 paths）。

---

## 7.4 批次 5 实施记录

| 文件 | 内容 |
|---|---|
| `crates/app/src/workbench/mod.rs` | 新增 `VersionPendingAction { Restore { id } / Delete { id, name } }`；`TabState` 新增 `version_pending`（打开新文件重置） |
| `crates/app/src/workbench/viewdock.rs` | 恢复/删除（展开区按钮与行菜单）改为设置 `version_pending` + `ui.open_dialog`，渲染 `ui.alert_dialog`（恢复：确认/取消；删除：danger + 版本名），确认后执行、取消/Esc 清除；行标签胶囊改为可点击（`#tag ×` + tooltip）移除标签并持久化；对比基准 `ui.select` 改 `ui.combobox`（可输入过滤） |
| `crates/app/src/app.rs` | 新增 `TitleMenu` 与 `NativeApp.open_menu`；`menu_trigger` 增加 `open` 参数（展开 `accent/12` 底 + accent 文字）；File/Edit/Tools/Help 与运行 popover 跟踪展开/关闭并清除；Help 菜单「检查更新」自绘行（hover、检查中灰化、有新版本 success 绿点 + 版本号）；最小化/最大化改为 46×36 自定义 hover 按钮 |
| `crates/app/src/i18n.rs` | 新增恢复确认标题/描述、删除确认、移除标签文案（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**；`pnpm check:index` 通过（182 paths）。

---

## 7.5 批次 6 实施记录（C3 / C4 收尾）

| 文件 | 内容 |
|---|---|
| `crates/app/src/workbench/render.rs` | 日志表标签页列改用 `TableRow::cell`：自绘 `tab_name` 胶囊徽标（hover + tooltip），单击 `ui.copy_text(tab_name)` 并弹 toast「已复制标签页名: {tab}」；结果表 `render_table` 单元格字号 12.5 → 13.0（CPUI `ui.table` 表头固定 + 双向按需滚动条复核确认） |
| `crates/app/src/i18n.rs` | 新增日志标签页复制 tooltip 与 toast 文案（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**；`pnpm check:index` 通过（182 paths）。

---

## 7.6 命令面板对齐（Ctrl F）

| 文件 | 内容 |
|---|---|
| `crates/app/src/app.rs` | `PaletteEntry` 新增 `PaletteSource` 排序、`description_display` / `keywords` / `match_score`（精确/前缀/包含/拼音首字母/元信息）；移植 `pinyinInitials` 字符表；空查询目录仅命令分类带 `01`–`14` 编号，步骤/文件/标签页组无编号；搜索模式合并为单列扁平排序结果并显示来源列；行布局改为自适应名称 + 最多 220px 描述 + 来源列 + 34px 高/10px 内边距；去掉原生/插件后缀标签；空态改用 `palette_empty_title` + 新提示；页脚新增 `⇧↵ 文档` 与 `Shift+Enter` 命令文档（`PaletteResult::ShowCommandHelp`）；参数浮层帮助按钮复用命令文档；面板宽度/高度响应窗口 |
| `crates/app/src/theme.rs` | 复用 `theme::popover` 作为命令面板底色 |
| `crates/app/src/i18n.rs` | 新增 `palette_empty_title`、`command_docs`、`param_required`，更新 `palette_empty_hint`（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**。

---

## 7.7 参数浮层对齐（ParamSheet）

| 文件 | 内容 |
|---|---|
| `crates/app/src/flow/canvas.rs` | 命令 token 改为 `--flag value` 分段显示 + 每个 token 带 `×` 移除；`+ 参数` 改为虚线边框、无更多参数时禁用、点击按 必填→常用→高级 顺序激活首个参数（flag 置 true、带默认值写入默认）；编辑卡标题加 `移除` 与 flag 开关（30×17 滑块，替代原复选框），去掉标题必填徽标；「还能加」列表始终显示标题，空时显示「这个命令的参数都已在命令行上」，缺失项中文用「、」分隔，行改为 Plus 图标 + 自适应描述 + 默认值；页脚新增「复制命令」按钮（必填未补齐禁用并 tooltip，复制 `xan …` 命令行，1.5s「已复制」反馈）；参数编辑改为草稿 `FlowState.panel_draft`，页脚新增「取消 / 更新」，更新时一次提交到节点并关闭，取消/关闭/Esc 丢弃草稿 |
| `crates/app/src/i18n.rs` | 新增 `param_copy` / `param_copied` / `param_copy_disabled` / `param_update`（中英）并加入完整性测试清单 |

**验证**：`cargo check --offline -p easycsv-app` 无错误无警告；`cargo test --offline -p easycsv-app` **83 passed**。

---

## 8. 后续批次顺序

1. ~~**批次 2（结构细节）**~~ 已完成（A4 版本面板为 ◐）。
2. ~~**批次 3（交互补齐）**~~ 已完成：A6 变量面板、A4 标签+清空、C5 结果页签、E4 标签药丸、B5/F2 模糊高亮；D2/F1 复核为无需改动。
3. ~~**批次 4（版本日志与运行菜单）**~~ 已完成：A4 版本行/行菜单/展开 diff/时间线嵌套/内联编辑/底部栏；A7 AI 图标；E3 运行菜单按标签页分组 + 分支选择 + 并发提示 + `Ctrl R`。
4. ~~**批次 5（微差收口）**~~ 已完成：A4 恢复/删除二次确认 + 标签移除 + 对比 combobox；E1 菜单展开态高亮；E2 更新菜单绿点；E5 窗口按钮 hover。
5. ~~**批次 6（C3 / C4 收尾）**~~ 已完成：C3 日志标签页徽标点击复制 + toast；C4 结果表 13px + 表头吸顶/双向按需滚动条复核。
6. **剩余微差（不阻断对齐）**：
   - C4：CPUI 表头字号由主题固定；无 main 的吸顶行号列。
   - E2 自绘更新行点击后菜单不自动关闭（CPUI `menu_item` 私有 `chosen` 状态）；A4 标签 `×` 常显（无 hover 显隐）、确认弹窗为 CPUI AlertDialog 样式。
