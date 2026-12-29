# 090 - 更新源(Gitee): 应用更新与插件共用一个源

> 状态: **已实现(2026-12-17)**
> 关联: `docs/design/022_github-auto-update-and-admin-free-install.md`、`docs/design/023_plugin-repository-and-in-app-install.md`、`src-tauri/src/update.rs`、`src-tauri/src/plugin_catalog.rs`、`src-tauri/src/plugin_install.rs`、`src-tauri/src/config.rs`、`src/services/update/index.ts`、`src/modules/dialogs/app/UpdateDialog.tsx`、`src/components/setting/{settingsSections,SettingsTabContent,SettingsDialog}.tsx`

## 背景

022 把自动更新固定为 GitHub Releases 单渠道,并记下一条结论:`plugins.updater.endpoints` 只在非 2XX 时回退,大陆网络访问 GitHub 的典型失败是超时/TLS 重置,所以往数组里塞 Gitee 地址做兜底无效。Gitee 渠道因此要作为**显式可选源**实现,而不是 GitHub 的兜底。

Gitee 镜像仓库:`https://gitee.com/tansen87/easy-csv`。Gitee 的发行版附件是裸安装包(如 `EasyCsv_0.7.0_x64-setup.exe`),没有 Tauri 更新器要求的 `latest.json` + `.sig`,所以不能直接复用 `tauri-plugin-updater` 的 endpoint 覆写;检查与安装走后端命令。

## 方案

### 存储

| 设置 | 位置 | 默认 |
|------|------|------|
| 更新源 `update_source`(同时决定应用更新、插件清单与插件下载) | `app_config` 表,`"github"` / `"gitee"` | `"github"` |

- 命令:`get_update_source` / `set_update_source`(只接受两个已知值);`config::update_source()` 供非命令上下文(清单拉取、插件下载)读取,未知值回落 `"github"`。
- 设置页「更新」组只有**一个**「更新源」分段器(GitHub / Gitee,沿用 `SegmentChoice`,200 宽、8px 圆角、滑块只动 `transform`),与自动检查更新一起按「保存设置」写入。**不设第二个 switch**:切换这一个开关,应用更新与插件下载源一起变(2026-12-17 按反馈合并;此前短暂拆过独立的「插件源」行,已删除)。
- Gitee 全部走公开 API / 公开仓库,不保存任何令牌(曾短暂加过「Gitee 令牌」设置行,已按反馈整体删除,不在源码/配置里留凭证)。

### 检查(`check_gitee_update`)

1. `GET https://gitee.com/api/v5/repos/tansen87/easy-csv/releases?per_page=20&page=1`(公开接口,匿名访问),连接超时 10s、总超时 25s。
2. 把每个 `tag_name` 去掉前导 `v` 后按 semver 解析,取**最高版本**(不取数组第一个:Gitee 按创建时间排序;解析失败的标签直接忽略)。
3. 不高于当前版本 → `available: false`。
4. 平台资产选择 `pick_installer_asset`:Windows 优先 `-setup.exe` → `.msi` → `.exe`;macOS 优先 `.dmg` → `.app.tar.gz`;Linux 优先 `.AppImage` → `.deb`;自动生成的源码包 `v<tag>.tar.gz` 不算安装包;要求 `https://gitee.com/...`。
5. 返回 `{ available, version, currentVersion, notes, date, downloadUrl, assetName, pageUrl, canSelfUpdate }`。

错误映射:403 → 拒绝/限流;429 → 配额;其他 → HTTP 状态码。

### 安装(`install_gitee_update`)

仅 Windows 实现一键安装(对话框对非 Windows 关闭按钮并提示手动下载):

1. 校验 URL 为 `https://gitee.com` 或 `*.gitee.com`(含重定向后的最终 URL),文件名必须是无路径分隔符的 `.exe` / `.msi`。
2. 流式下载到 `<temp>/EasyCsv/updates/<fileName>`,每 150ms 发 `gitee-update-progress` 事件 `{ phase: "started" | "downloading" | "installing", downloaded, total }`;`total` 已知时校验字节数。
3. 以 `/P /UPDATE`(passive + 更新模式,与 `tauri-plugin-updater` 传参同形)启动 NSIS 安装器,然后 `std::process::exit(0)` 让出占用中的 exe。前端在安装前已 `session.flushSession()`。

### 前端

- `UpdateSession` 增加 `source` / `releasePageUrl` / `giteeDownload?`。`checkForUpdate()` 先读 `get_update_source`:Gitee 调 `check_gitee_update`,GitHub 走原插件 `check({ timeout: 30_000 })`。
- `installUpdate()`:Gitee 先 `listen("gitee-update-progress")` 再 `invoke("install_gitee_update", { url, fileName })`;GitHub 保持原 `downloadAndInstall`。
- 判断「有新版本」改用 `result.available`(Gitee 会话没有插件 `update` 句柄,原 `result.update` 会把 Gitee 更新误报成「已是最新」)。对话框更新源链接按 `source` 显示 `GitHub Releases` / `Gitee Releases`。
- 对话框一键更新按钮:`canSelfUpdate = installForm.canSelfUpdate && gitee.canSelfUpdate`;有安装目标才可用。

## 插件跟随同一个源(2026-12-17 追加)

插件仓库镜像:`https://gitee.com/tansen87/easy-csv-plugins`(`main` 分支已有与 GitHub 同一把密钥签名的 `catalog.json` / `catalog.json.sig`,raw 入口会重定向到 `raw.giteeusercontent.com`)。

- **配置**:不单独存插件源,统一读 `AppConfig.update_source`(`config::update_source()`),应用更新、插件清单、插件下载三处永远一致。
- **清单来源**(`plugin_catalog.rs`):`catalog_urls_for("gitee")` = Gitee raw `catalog.json` 优先,GitHub / jsDelivr 同一份签名清单兜底;`"github"` 不变。签名校验与资产 sha256 固定不变,换源不影响完整性。`ALLOWED_HOSTS` 增加 `gitee.com`、`raw.giteeusercontent.com`、`foruda.gitee.com`(raw 与发行版附件的重定向目标);错误文案按源标 `Gitee` / `GitHub` / `the mirror`。缓存 `plugin-catalog.json` 记录 `source`,缓存只在**当前源**且 12h 内才复用,换源会触发重新拉取。
- **下载来源**(`plugin_install.rs`):Gitee 源下,对目录里以 `https://github.com/tansen87/easy-csv-plugins/releases/download/...` 开头的资产 URL,先试同路径的 `https://gitee.com/tansen87/easy-csv-plugins/releases/download/...`,再试原 URL(逐 URL 回退不变,下载仍校验签名清单固定的 size + sha256,所以两种候选都安全);非 release URL 原样保留。
- **保存后刷新**:保存设置递增 `pluginCatalogRevision` —— 已挂载的 `PluginSection` 收到 `reloadKey` 变化后重新读取清单(新源缓存不匹配 → 走网络),不用关掉重开设置。
- **注意**:Gitee 插件仓库目前没有发行版附件,资产候选会先命中 Gitee 404 再回退到原 GitHub URL;签名清单仍从 Gitee 读取。

## 测试

- Rust:`update::tests` 10 例;`plugin_catalog` 新增 Gitee 源首选/域名白名单/缓存源字段/标签测试;`plugin_install` 新增 Gitee URL 映射与候选顺序测试。
- 前端:`updateSource.test.ts`(默认 GitHub、Gitee 分支不走插件、安装调用后端并清理监听、错误透传);`SettingsUpdateSourceControl.test.tsx`(更新源选中态、切换到 Gitee/GitHub 上报、全页只有一个源 switch/无插件源行、无令牌行、搜索「gitee / 插件源 / 插件」都命中该行);`SettingsDialog` / `SettingsConcurrencyControl` / `SettingsDelimiterControl` / `UpdateDialog` 测试补齐新 props 与会话字段。

## 未做 / 说明

- 非 Windows 平台(及 Linux deb)Gitee 源只提供手动下载页,不做 AppImage/dmg 自动替换。
- Gitee 发行版附件没有签名,一键安装了安装包且只依赖 HTTPS 传输(GitHub 渠道仍有 minisign 验签)。
- Gitee 发行版需要由发版流程或人工上传对应平台的安装包;仓库当前只有 `v0.7.0` 的 Windows 安装包,低于现版本 `0.8.7`,所以切换后检查结果为「已是最新」。