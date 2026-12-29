# 092 · 自动更新检查改为每天一次

> **已实施 2026-12-20**

## 0. 现状

- `src/app/App.tsx` 里启动 5s 后的静默自动检查只判断 `get_auto_check_update` 开关 —— **每次启动应用都会检查一次**。
- 同一天内反复打开/重启应用会反复请求更新源。

## 1. 方案

- 新增 `src/utils/autoUpdateSchedule.ts`:
  - `localStorage` key `easy-csv-auto-update-last-check` 记录最近一次检查的**本地日历日** `YYYY-MM-DD`(用本地 `getFullYear/getMonth/getDate`,不是 UTC);
  - `localDateKey(now?)` / `hasCheckedUpdateToday(now?)` / `markUpdateChecked(now?)`;
  - 存储不可用时降级为每次启动检查(不抛错、不阻塞检查)。
- `App.tsx`:
  - `checkForUpdates` 入口调用 `markUpdateChecked()` —— 任何一次检查(启动静默或手动「检查更新」)都记为「今天已检查」;
  - 启动 effect: 读取开关后若 `hasCheckedUpdateToday()` 为真则**不挂** 5s 定时器;定时器回调里再查一次,覆盖「延迟 5s 内用户手动点了检查更新」的情况。
- 语义: 当天首次启动 → 5s 后静默检查一次并记录日期;当天再次启动 → 跳过;次日首次启动 → 再检查。
- 记录时机是**检查发起时**而不是成功后: 当天首次检查失败/离线不会导致同一天每次启动都重试;想立即重试可手动「检查更新」。
- 不变: 手动检查永不节流;5s 延迟;发现新版本仍发常驻 Toast + 「查看详情」。

## 2. 验证

- 新增 `src/__tests__/autoUpdateSchedule.test.ts`(7 例): 本地日期补零格式化、按本地而非 UTC 日历日、未记录时不检查、同一天命中/次日不命中、跨午夜、过期/脏记录、`localStorage` 抛错时安全降级。
- `pnpm typecheck` / `pnpm lint`(0 error) / `pnpm check:index` / `pnpm test` 全绿。