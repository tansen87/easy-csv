# 087 · 配色收尾：design 034 没做完的那几处

> 状态: **已实现 2026-11-29**；实施记录与五处偏差见 §7
> 日期: 2026-11-29
> 原型: `prototypes/087/01-palette-audit.html`（现状 / 建议、浅色 / 深色 双开关对照）
> 关联: `034`（主题系统：P3 图表 / P4 残余中性色）、`025`（Excel 合并：`--heat-*` 的由来）、`029`（图表可读性）、`084`（结果账页：22% / 8% 的线宽层级，本次不动）
> 范围: **色值与 token**。不动布局、不动交互、不动连线手势（027 红线）、不动 `--syntax-*`（代码语义不跟主题）。

---

## 0. 结论

不是重做配色。墨蓝 + 暖纸这套体系是成立的：语义色不跟 accent、阴影全中性、无彩色渐变、无 emoji 图标、全项目只有 1 处裸 Tailwind 调色板类。

问题集中在一件事上：**034 的 P3/P4 迁移没有收尾**，留下的是色值错误，不是品味问题。必修 6 条，全部可量化；待定 4 条，涉及设计决策。

---

## 1. 现状审计

对比度由 `src/index.css` 的 oklch 值算成 sRGB 后按 WCAG 2.1 求得（文字 4.5:1，图形 3:1）。

| # | 事实 | 位置 | 实测后果 |
|---|---|---|---|
| 1 | `DEFAULT_COLORS` 的 hex 在渲染前写进 series，渲染时读 `s.color \|\| CATEGORY_COLORS[i]` | `hooks/charts/processChartData.ts:37-46,86`、`ChartPanel.tsx:63-72,1354` | hex 永远赢；暗色 `#4f46e5` 对画布 **2.96:1**（低于图形底线）；`--chart-*` 的暗色档 7.2–8.9:1 一次没用上；换 accent 第一条系列不跟 |
| 2 | 默认色 `#8884d8`（recharts 出厂紫）出现在 4 处 | `explore.ts:728`、`executeBranch.ts:399`、`chart.tsx:189,202,211` | 用户什么都不设，第一张图就是紫色，且不受主题约束 |
| 3 | `--flow-line-color` 浅色 `oklch(76.049% 0.00454 16.209)` | `index.css:28` | 对画布 **1.94:1**，连线与箭头几乎不可见；暗色 6.66:1，明暗不对称 |
| 4 | `--muted-foreground: oklch(0.556)` 直接用在暖画布上 | `index.css:33`、`PipelineStepNode.tsx:240,250` | 白底 4.73:1 达标，画布 **4.28:1** 不达标；chip 再叠 `/70` + `9px`，实际约 **2.4:1** |
| 5 | 热力图按 `ratio > 0.55` 换白字，但 ratio 是「相对最大值」不是亮度 | `ChartPanel.tsx:217` | 白字在 heat-2/3/4 只有 2.84 / 3.79 / **2.34:1**；这些格子用墨字反而 3.87–7.96:1 全达标 |
| 6 | `.animate-pulse-once` 的 keyframes 写 `rgba(var(--primary), 0.4)`，而 `--primary` 是 oklch | `index.css:568-580` | 声明整条无效，高亮步骤的脉冲光圈**从未出现过**（死 CSS） |
| 7 | 一屏三套中性色：标题栏 brand 12%（冷）、面板 h=0、画布 h=85（暖） | `index.css:24,38,80` | 标题栏随 accent 变色（teal → 青、pink → 粉），与暖画布抢；`--border` 与 `--border-soft` / `--paper-rule` 两种温度的头发丝线 |
| 8 | 暗色 `--input: var(--color-neutral-500)`（L 55.6%） | `index.css:161` | 其余边线是 10% 白（≈L 30%），输入框描边重一档 |
| 9 | `--canvas-line` / `--canvas-line-strong` 定义了但 0 处引用 | `index.css:82-83` | 死 token |
| 10 | `pnpm check:theme-colors` 报红：`FlagSwitch.tsx:32` 的 `dark:bg-neutral-900`；两条 allowlist 已失效（对应行早已不存在） | `scripts/check-theme-colors.ts:24-35` | 检查脚本在漂；且它只查 Tailwind 类不查 hex，第 1、2 条它看不见 |

**已经对的，本次不动**：语义色不跟 accent（success / warning / danger 稳定）；brand 作正文 7.0–8.4:1（八个预设全部达标）；暗色 brand 档 8.9–9.8:1；阴影全中性无发光；`--syntax-*` 与主题解耦；结果账页 `22%` 表头 / `8%` 行线的层级（084）。

---

## 2. 方向（unslop 五条）

- **产品**：本地 CSV 处理工作台。把 xan 命令串成画布管道，单人长时间盯着看。
- **性格**：精确、安静、有工作台的手感——不是 chat，不是 dashboard。
- **世界**：制图员的桌面。描图纸的暖灰、铅笔的发丝线、墨蓝的标注。
- **时刻**：① 底部结果账页（表头一条实线、行间发丝线、数值右对齐等宽）；② 图表里一条强调色，其余全走中性档。
- **签名**：画布 100 单位刻度 + 1px 墨线连线。这条已经存在，本次是把它从「1.94:1 的幽灵」救回 3.29:1，而不是换掉它。

一句话：这套配色要更像图纸，而不是更像控制台。

---

## 3. 色值规范

### 3.1 必修（6 条）

| token / 位置 | 现值 | 建议值 | 依据 |
|---|---|---|---|
| `--flow-line-color`（亮） | `oklch(76.049% 0.00454 16.209)` | `oklch(0.62 0.006 85)` | 1.94 → **3.29:1**；色相并入画布的 h=85，不再是一条独立的 h=16 |
| `--flow-line-color`（暗） | `oklch(68.79% 0.00231 15.354)` | `oklch(0.66 0.006 85)` | 6.66 → 5.99:1（仍远高于底线），与浅色同源 |
| `--muted-foreground` | `oklch(0.556 0 0)` | `oklch(0.54 0 0)` | 画布 4.28 → **4.57:1**，白底 4.73 → 5.06:1；一个值同时照顾两种底 |
| 图表系列色 | `DEFAULT_COLORS` 八个 hex | `var(--chart-1..8)` | 见 §3.2 |
| 图表默认色 | `#8884d8` | 空（不写默认） | 空值时由色板按序号给色，`chart-1` 自动跟随 accent |
| 热力图字色 | `ratio > 0.55 ? "#fff" : "#1f2937"` | 按单元格亮度：只有最暗一档用白，其余用 `--heat-ink` | 白字最低 2.34 → 墨字最低 3.87:1 |
| `.animate-pulse-once` | `rgba(var(--primary), .4)` | 整块删除（保留 `ring-2 ring-primary`） | 无效声明；且脉冲光圈本身是该删的装饰 |

新增 token：`--heat-ink: oklch(0.28 0.012 250)`（亮暗同值，与 `--heat-*` 一样不跟主题）。现在用的裸 `#1f2937` 两主题共用同一个值，本就应该提到 token 层。

### 3.2 图表色板：一条硬约束

`--chart-*` 是 CSS 变量，而**导出 SVG 走的是 `XMLSerializer`**（`ChartPanel.tsx:511-532`），序列化不会解析 `var()`——导出的文件里会留下 `fill="var(--chart-1)"`，在浏览器之外、在 PPT 与 Word 里全是黑块。

所以改这一条必须同时做一件事：序列化前遍历克隆树，用 `getComputedStyle(node).fill / .stroke` 把计算值写回属性。这一段现在不存在，是第 1 条一直没改完的真实原因。

`--heat-*` 不受影响（它本来就是 `color-mix` 的结果字符串，但同样的坑存在——凡是要导出的图形都不能留 `var()`）。

### 3.3 待定（4 条，需要拍板）

| 项 | 现值 | 建议 | 代价 |
|---|---|---|---|
| `--chrome` | 亮 12% / 暗 16% | 亮 6% / 暗 9% | 标题栏变浅，需要真机看一眼；原型第 04 节可切 |
| `--input`（暗） | `neutral-500` | `oklch(1 0 0 / 18%)` | 极小，纯一致性问题 |
| `--canvas-line`、`--canvas-line-strong` | 有值、零引用 | 删除 | 零 |
| `check:theme-colors` | 只查 Tailwind 类 | 增加「禁止裸 hex」规则（豁免 `#fff` / `#000` 与导出用的固定文档色），并修失效 allowlist | 会立刻暴露 `#c42b1c`（Windows 关闭键，按平台约定保留）等既有值，需要逐个归类 |

「彻底暖」方案（把 `--border` / `--muted` / `--secondary` 一起挪到 h=85）**不在本次范围**：它能让一屏只剩一支灰，但暗色要整体重验，收益不抵风险。

---

## 4. 明确不做

- 不换字体、不改字号体系（`text-[9px]` 共 161 处是独立问题，本次只把画布步骤节点那一档抬到 11px，因为它是第 4 条的成因之一）。
- 不动 `--syntax-*`：代码语义不该随主题变（034 §3.4）。
- 不动 `#c42b1c` / `#b0261a`：Windows 11 关闭键的系统约定，不是「裸 hex 漂移」。
- 不动语义色的色相：`--success` 0.52/150 与 `--warning` 0.55/72 的对比度分别为 5.28 / 4.95，都在线上。
- 不动结果账页的线宽层级（084）：22% 表头 + 8% 行线是对的。

---

## 5. 实施顺序

1. token 层：第 3 条、第 4 条、`--heat-ink`、删 `--canvas-line*`、删 `animate-pulse-once`（一个文件 `src/index.css`，可先落地，零风险）。
2. 热力图：`ChartPanel.tsx:217` 换亮度判断 + `HEAT_RAMP` 不变的插值；`#1f2937` → `var(--heat-ink)`。
3. 图表色板：`processChartData.ts` 删 `DEFAULT_COLORS`，`colorForIndex` 返回 `var(--chart-N)`（`index 0` 走 `chart-2`，把 `chart-1` 留给「主序列」）；同时补导出解析（§3.2）。**这两步必须同一个提交**，否则导出会静默坏掉。
4. 默认色：`explore.ts` 去掉 `default`；`executeBranch.ts` 的 `|| "#8884d8"` 去掉；`chart.tsx` 的 `?? "#8884d8"` 改空 + placeholder 改「跟随主题」。
5. 待定项按拍板结果逐条。
6. 检查脚本：修 allowlist + 加 hex 规则。

## 6. 验证

- `npx tsc --noEmit` → `npx vitest run` → `npx eslint src --ext .ts,.tsx` → `pnpm check:index` → **`pnpm check:theme-colors`**（本次应当转绿）。
- 图表导出：改完后导一次 SVG，`grep 'var(--'` 必须为空。
- 视觉矩阵：`docs/img/` 那两张截图是旧界面（英文、无底部抽屉），**不能作为基线**；建议本次重拍 light / dark 各一张，或直接删除。

---

## 7. 实施记录（2026-11-29）

全量落地，五项检查全绿：`tsc --noEmit` / `vitest run`（81 文件 / **928 例**）/ `eslint`（0 error，82 个既有 warning）/ `check:index` / `check:theme-colors`（本次转绿，344 文件扫描）。

### 7.1 落地清单

| 位置 | 落地内容 |
|---|---|
| `src/index.css` | `--flow-line-color` 亮 `oklch(0.62 0.006 85)`、暗 `oklch(0.66 0.006 85)`；`--muted-foreground` 亮 `0.54`；`--chrome` 亮 12%→6%、暗 16%→9%；`--chrome-hover` 18%/24% → 10%/14%；`--chrome-border` 30%/34% → 22%/24%；暗色 `--input` → `oklch(1 0 0 / 18%)`；新增 `--heat-ink: oklch(0.22 0.012 250)`；删 `--canvas-line` / `--canvas-line-strong`（亮暗两处 + `@theme inline` 两条映射）；删 `.animate-pulse-once` 与其 keyframes |
| `src/hooks/charts/palette.ts` | **新增**。`CHART_COLORS` + `colorForSeries`，渲染层与数据层共用，删掉 `processChartData` 里那八行 hex |
| `src/utils/cssColor.ts` | **新增**。`resolveCssColor` / `resolveThemeColor`，canvas 2D 当转换器 |
| `ChartPanel.tsx` | `CATEGORY_COLORS` 改为引用共享色板；`heatLabelColor(ratio)` 取代 `ratio > 0.55`；`resolveThemeColors()` 在导出序列化前把 `var()` 回写成字面色 |
| `PipelineStepNode.tsx` | 参数 / flag / 别名 chip：`text-[9px]` → `text-[11px]`，去掉 `text-muted-foreground/70` 与 `/80`；高亮态的 `animate-pulse-once` 移除，只留 `ring-2` |
| `explore.ts` / `executeBranch.ts` / `chart.tsx` | 去掉 `#8884d8` 默认值；表单占位改「跟随主题配色」，颜色选择器在未设置时**预览当前 accent**（`resolveThemeColor("--brand")`） |
| `src/docs/cmd/chart.md`、`docs/cmd_zh/chart.md` + `src/generated/help-docs.ts` | `--color` 的默认值文案改「跟随主题配色」并重新生成 |
| `scripts/check-theme-colors.ts` | 删两条失效 allowlist（`DataProfilePanel` / `DataLineagePanel` 的类型色板早已迁走）；排除 `__tests__` 与 `*.test.*`；**新增裸 hex 检查**（豁免 `#fff`/`#000`，并为导出文档色留窄口子） |
| `FlagSwitch.tsx` | 滑块 `bg-white dark:bg-neutral-900` → `bg-card`（检查脚本报红的就是这一行） |

### 7.2 五处偏差（设计稿与实现不一致的地方，以本节为准）

1. **`--heat-ink` 用 0.22，不是 0.28。** 0.28 在 heat-3（紫，L 0.62）上只有 3.84:1；0.22 是 4.56:1，其余档 6.1–9.4:1。heat-5 用墨字只有 3.44，所以最暗一档仍给白字（5.04）。
2. **热力图字色的判据是「插值亮度 < 0.6」，不是「只有最后一档用白」。** 单元格颜色是 `color-mix` 连续插值，heat-4→heat-5 之间白字与墨字的对比度会在中途交叉（实测交点 L≈0.601）。所以 `HEAT_LIGHTNESS` 跟着 `HEAT_RAMP` 走、逐格插值后再判，而不是按档位硬切。
3. **`colorForIndex(0)` 返回 `chart-1`（= accent），没有「把 chart-1 留给主序列」。** §5 第 3 条写的「index 0 走 chart-2」是错的：`ChartPanel` 原本就把 `CATEGORY_COLORS[0]` 当兜底色，单系列图理应吃 accent。改回一致映射后，单系列 = 主题色，多系列 = 主题色 + 七个固定色。
4. **`--chrome-hover` / `--chrome-border` 同比下调。** 设计稿只列了 `--chrome`；只降底色会让悬停跳变显得突兀（12%→6% 的底配 18% 的悬停）。
5. **新增 `utils/cssColor.ts`。** 设计稿只提到「导出要解析」，但表单里的 `<input type="color">` 同样只吃 `#rrggbb`——留空时若仍写死一个 hex，等于把刚删掉的紫色换到另一个位置。

另外两处**未做**，与设计稿「明确不做」一致：暗色 `--muted-foreground` 保持 `0.708`（本来就 7.19:1，只有浅色那档不达标）；`#c42b1c` / `#b0261a`（Windows 关闭键）保留在 CSS 里，检查脚本只扫 `.ts/.tsx`，不涉及。

### 7.3 遗留

- `docs/img/light.jpg` / `dark.jpg` 仍是旧界面（英文、无底部抽屉），本次未重拍。
- `pnpm check:theme-colors` 现在是**真闸门**：以后任何 `#rrggbb` 都会失败，包括注释里写死的示例值。
