# 简易模式

> 状态: **已实现** (2026-12-09)。原型: `docs/design/prototypes/089/01-simple-mode.html` 与同目录 PNG。

## 1. 目标

给不熟悉 xan 与节点画布的用户一条直线式工作流。画布保留为「高级模式」，两者渲染**同一条** `PipelineTab.pipeline`，切换模式不复制、不丢失步骤。

## 2. 形态

- 标题栏最左侧是 `简易 / 高级` 分段切换，占据原「Easy Csv」文字的位置（文字已移除）；滑块使用与设置里语言切换相同的 200ms `translateX` 动画。不再有「模式」二字。
- 简易模式精简标题栏：保留 文件 / 编辑 / 工具 / 帮助、设置与窗口按钮；隐藏命令输入框、日志、AI、停靠面板开关、查看菜单与「运行」按钮。
- 工作区为上下两层：顶部一条**跨两栏的文件条**（文件名 + 更换文件，更换文件在最右），它是整张纸的表头；左右两栏直接接在文件条下面，从同一条水平线开始，中间保留 8px 的竖直缝隙。
  - 左：打开文件的输入预览无独立表头，表格直接铺满面板（表头 + 前 16 行）；「数据预览 · 列数 · 预览行数」合并成一条元信息，落在面板页脚左下角。运行并导出不再把结果回填到此面板。
  - 右：工作单。卡片内只有步骤行与页脚添加步骤；文件名在文件条，列数与预览行数只在左侧页脚出现一次。空状态另有「添加其他操作」入口。
- 「更换文件」「添加步骤」「运行并导出」三个动作因此都靠窗口右侧对齐。
- 底部 52px 操作条：空闲时不显示状态（原来「已读取 · N 列」已删除）；运行中显示「运行中 · N 步 · 计时」（计时每 500ms 刷新，超过 1 分钟显示 `m:ss`）；失败时显示「01 · 错误信息」（步骤序号 + 归一化报错）；成功后显示「导出到 文件路径」。左侧文本超长省略，按钮始终固定在右侧不被挤压。右侧是运行并导出（CSV/Excel，导出前可选分隔符与文件类型）。

## 3. 步骤与操作

步骤行 = 序号轨道 + 短动词 + 参数摘要，例如：

```
01  筛选      金额 > 1000
02  分组汇总  城市 · 订单数
03  排序      金额合计 · 降序
```

点击整行打开参数编辑；行尾垃圾桶删除（可撤销）。排序行用「列名 · 升序/降序」；启用数值比较时再追加「数字」，例如 `金额 · 降序 · 数字`。

新增/删除步骤会自动维护这条单链：首步接输入表，后续步骤接上一步；删除中间步骤会跨过它重连。进入简易模式时，旧的未连线或只连了一半的简易管道会自动补齐；高级画布上本来就有分支的图不会被改写。运行因此只有一条分支。

「添加步骤」固定在右栏页脚右侧；空间不足时下拉框向上展开，靠近底部也不会被裁掉。它是 460px 宽、最高 364px 的**可滚动下拉框**，16 个操作分五组：

| 组 | 操作 |
|---|---|
| 挑选行 | 搜索行、删除重复行 |
| 排列与汇总 | 按列排序、分组汇总、透视、窗口计算 |
| 整理列 | 选择列、删除列、重命名列 |
| 修改内容 | 替换文字、整理文字、处理日期、调整数值、补齐位数、填充空值 |
| 查询 | DuckDB |

除 DuckDB 外，所有操作都复用设计 031 的引导式快速浮窗（`QuickActionDialog`）。DuckDB 直接打开完整参数表单（SQL 编辑器），因为它没有可引导的固定参数。点击步骤行时，带引导草稿的步骤重新打开**同一个快速浮窗**并回填原值；编辑结束写回步骤。DuckDB 步骤点击时回到完整参数表单。「高级参数」按钮仍可进入完整参数表单。

## 4. 实现位置

| 文件 | 职责 |
|---|---|
| `src/hooks/useViewMode.ts` | `simple`/`advanced` 偏好，localStorage `easy-csv-view-mode`；默认 `advanced` |
| `src/components/menu/ViewModeSwitch.tsx` | 标题栏最左侧的简易/高级切换；滑动滑块，动画同设置里的语言切换 |
| `src/modules/simple-mode/SimpleWorkspace.tsx` | 文件条 + 两栏布局、空状态、步骤行、输入预览、操作栏 |
| `src/modules/simple-mode/SimpleAddStepMenu.tsx` | 带滚动条的 16 操作下拉框（portal 定位） |
| `src/modules/simple-mode/SimpleExportDialog.tsx` | 运行并导出：CSV/Excel、仅 CSV 显示分隔符、自动保存位置只读展示 |
| `src/modules/simple-mode/lib/simpleExport.ts` | 导出请求类型（步骤、格式、分隔符、自动路径）与 `buildExportPath`（源目录 + 源文件名 + `_easycsv_` + 时间戳） |
| `src/hooks/execution/useSaveIntermediate.ts` | 运行前缀并写出 CSV/XLSX；同次运行刷新预览 |
| `src/modules/simple-mode/SimpleTable.tsx` | 输入预览的账页表（数字右对齐、空值短线） |
| `src/modules/simple-mode/lib/describeStep.ts` | 命令 + 参数 → 短动词与参数摘要（纯函数） |
| `src/modules/simple-mode/lib/draftFromStep.ts` | 旧步骤 → 引导式草稿（search/filter/sort/groupby/dedup/select/drop），用于行点击回填 |
| `src/modules/dialogs/quick/lib/initialDraft.ts` | 从 `QuickActionRequest.initialDraft` 取对应表单的初始值 |
| `src/modules/simple-mode/lib/simpleOperations.ts` | 16 个操作 → quick kind / command |
| `src/modules/simple-mode/lib/simpleEdges.ts` | 简易单链的连边、完整性/前缀判定（纯函数） |
| `src/components/menu/MainMenu.tsx` | 标题栏切换；简易模式隐藏高级入口 |
| `src/app/App.tsx` | 简易模式隐藏 CommandBar / 底部停靠 / 右侧停靠 / AI / 图表 |
| `src/modules/data-preview/HomeView.tsx` | `viewMode` 分支、传入输入数据与运行并导出回调 |
| `src/i18n/translations/{zh,en}/pipeline.ts` + `types.ts` | 简易模式文案 |

## 5. 复用与边界

- 运行：运行并导出复用 `handleSaveIntermediateAsInput` 的前缀/变量逻辑；高级模式的运行仍走 `useExecution.handleExecute`（变量补值、覆盖确认、并发上限、日志原路径）。
- 结果：不再回填简易模式。运行并导出的输出直接写文件；左侧始终显示打开文件的输入预览（表头 + 前 16 行）。
- 导出：新增「运行并导出」对话框。文件类型可选 CSV/Excel，**分隔符只在 CSV 时显示**；保存位置不再手动填写，自动取**源文件所在目录 + 源文件名 + `_easycsv_` + 导出时间戳**（如 `test_easycsv_20261209093123.csv`），**不弹 Tauri 系统保存框**。同一个动作运行最后一步的可执行前缀，**不截断**写出完整结果；CSV 直接写所选分隔符，Excel 先写临时 CSV 再经 `csv_to_xlsx` 转换。左侧始终是输入预览，不再用运行结果覆盖。
- 编辑：点击步骤时，若步骤带有引导草稿（`simpleDraft`），打开同一个 `QuickActionDialog` 并回填原值；旧 search/filter/sort/groupby/dedup/select/drop 步骤也能反推草稿。快速浮窗的「高级参数」仍可进入完整表单。
- 步骤顺序：按 `pipeline` 数组顺序展示；不提供拖拽排序，排序在高级画布做。

## 6. 已知差距（后续）

1. **每步行数差未做**。原型 `12,408 → 3,412` 需要后端在步骤之间计数；当前后端把整条分支作为一条进程链执行，只返回最终结果。要做需在 `pipeline_seq` / 管道 tee 上增加可选计数，属于独立改动。
2. **行内编辑仍不是内联控件**。原型 04 的「只看 [金额] [大于] [1000] 的行」是内联控件；现在引导式操作复用快速浮窗（行点击回填），
3. **分组汇总一次一个聚合**。引导式 `GroupAggregateQuickForm` 只有一组 aggregate/target；原型的一步多聚合需要在简易模式内新做编辑器，或扩展该表单。
4. 标题栏切换默认 **高级**，避免升级后现有用户失去画布；如需默认简易，只改 `useViewMode` 的默认值。

## 7. 验证

- `tsc --noEmit` 通过。
- `vitest run` 87 文件 / 967 例全绿，新增：
  - `simpleStepDescription.test.ts`（步骤摘要纯函数）
  - `SimpleWorkspace.test.tsx`（文件头、步骤、操作菜单、导出对话框格式/分隔符/路径、编辑/删除、空状态、输入预览）
  - `viewMode.test.ts`（默认值、持久化、读取）
  - `simpleEdges.test.ts`（单链、单分支、完整链/前缀判定）
  - `simpleDraft.test.ts`（search/filter/sort/groupby/dedup/select/drop 反推 + 回填草稿）
  - `saveIntermediateExport.test.ts`（CSV 分隔符/路径、XLSX 临时转换，均不调用系统保存框）
  - `ExecuteMenu.test.tsx` 增加标题栏切换用例
- 真实组件在 1440×900 的 Vite harness 中用应用 CSS 渲染核对（临时文件已清理）。