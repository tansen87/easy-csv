# 091 · 设置自动保存

> **已实施 2026-12-20**

## 0. 现状

- `useAppSettings` 只持有 React state: 控件改动调用 setter 后**不会落库**,只有点设置弹窗底部的「保存设置」,才由 `App.tsx` 的 `handleSaveSettings` 把 11 项逐一 `invoke` 到后端。
- 分隔符(`onDelimiterModeChange`)、语言、主题、主题色、快捷键、AI 配置早已按下即写 —— 同一屏里两套语义,正是 030 开放问题里记下的「「恢复默认」与「保存设置」的语义不一致」。

## 1. 方案

把「写」下沉到 `useAppSettings`,设置对话框不再有手动保存这一步:

- **每个 setter 立即落库**: 先 `setState`(界面即时反馈,不等后端),再按 `SETTINGS_WRITE_DEBOUNCE_MS = 300` 做**按设置项的防抖**后 `invoke` 对应 `set_*` 命令;失败时 toast(`Failed to save …`)并保留界面上的新值,不回滚。
- **防抖合并**: 同一设置在 300ms 内的连续改动(点步进器、连点开关、输入数字)只重置计时器,窗口结束时只发一次写入、携带最后一次的值;不同设置项各有独立计时器。每次调用的 promise 在该次写入完成后 resolve,所以更新源 / 日志保留天数的后续动作仍能等写入落地。
- **Flush(不丢最后一次改动)**: `flushPending()` 立即写出全部待写设置 —— 设置对话框关闭(`onClose`)时调用;`useAppSettings` 在 `beforeunload` / `pagehide` 与卸载时也会 flush。
- **同一命令串行写**: 用 `writeQueues: Map<command, Promise>` 把同一设置的写入按 Promise 链排队,已发出的前一次写未完成时后一次写入等待,不会后发先至,最终落库的一定是最后一次显示的值。
- **加载不触发写**: `loadAll` / `loadXxx` 走内部的 `setXxxState`,不经过会落库的 setter。
- **`SettingsDialog`**: 删除「保存设置」按钮、`onSave` prop 与保存态计时器;底栏左侧说明改为「改动即时生效并自动保存」,右侧只留「恢复默认」(reset 调用的同一些 setter 会立即落库)。
- `App.tsx`: 删除 `handleSaveSettings`;`onDelimiterModeChange` 不再手动 `invoke`(setter 已负责);两项有后续动作的设置改为 await setter 后再做 —— 更新源递增 `pluginCatalogRevision` 让插件列表按新源重读,日志保留天数调 `refreshRetention()`;设置对话框 `onClose` 先 `flushPending()` 再关闭。
- **i18n**: 删除 `saveSettings`,更新 `settingsLiveNote` 中英文案。

## 2. 不在本次范围

- 插件组「下载加速前缀」仍保留行内保存按钮: 输入需要后端校验(非 https 前缀会被拒),错误要就地反馈,与主设置表单语义不同。
- 「恢复默认」仍只重置原有六项(另加主题与主题色),未改任何取值域 / 默认值。
- 不做 dirty 态 / 保存中状态指示;写失败由 toast 提示。

## 3. 验证

- 新增 `src/__tests__/useAppSettings.test.ts`: 11 个 setter 各自在防抖到期后调用正确的后端命令与参数;同一设置快速连改合并为一次写入且取最后值、不同设置各自计时;`flushPending` 立即写入并取消计时器;后端失败时保留新值并 toast;同一命令排队串行;`loadAll` 只读不写。
- `SettingsDialog.test.tsx`: 原「通过底栏保存」用例改为「无手动保存按钮 + 自动保存说明 + 开关立即回调」。
- `pnpm typecheck` 通过、`pnpm lint` 0 error、`pnpm test` 91 文件 / 1020 例全绿。