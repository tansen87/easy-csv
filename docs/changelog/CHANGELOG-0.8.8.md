# Changelog

## [0.8.8] - 2026-12-17

2 commits since v0.8.7.

### Added

- **Gitee update source for the app and its plugins**: Settings → Update now has a GitHub / Gitee source picker. Selecting Gitee makes update checks ask the public Gitee API for `tansen87/easy-csv` instead of GitHub Releases: releases are ranked by semver (the highest wins, unparseable tags are ignored), the installer attachment for the current platform is selected (Windows prefers `-setup.exe`, then `.msi`), and the dialog shows the release notes and links to Gitee Releases. On Windows, **Download and install** streams the installer to a temporary folder with progress (the new `gitee-update-progress` event) and then starts the NSIS installer in update mode (`/P /UPDATE`) before the app hands over; other platforms, or a release without an installer for the platform, keep the manual download page. No Gitee token is stored anywhere — the public API needs none. Design `090_gitee-update-source`.
- **Plugins follow the same source**: with Gitee selected, the signed plugin catalog is read from `https://gitee.com/tansen87/easy-csv-plugins/raw/main/catalog.json` (the same signing key as the GitHub catalog, which stays as a fallback together with jsDelivr). Plugin downloads try the matching Gitee release URL first and fall back to the catalog's original GitHub URL; integrity still comes from the size and sha256 pinned in the signed catalog, so either host is safe. The download allowlist gained `gitee.com`, `raw.giteeusercontent.com` and `foruda.gitee.com`, cached catalogs remember which source they came from, and an open plugin list reloads from the new source after settings are saved.

### Changed

- **One source switch, not two**: app updates, the plugin catalog and plugin downloads are governed by a single `update_source` setting — the plugin source follows it automatically instead of having its own control, and the temporary Gitee token field was removed.
- **Command parameter descriptions tightened**: parameter copy across ten command definition files (aggregate, combine, custom, format, partition, plugins, scripting, search/filter, sort/dedup, transform) was shortened to plain statements and the Chinese punctuation normalized; two dedup labels in the parameter sheet were clarified to what they actually do (`选择要去重的列`, `验证选定项是否有重复`).

### Docs

- Design `090_gitee-update-source` added and `docs/AI/INDEX.md` refreshed for the shared source, the Gitee update/plugin paths and the new tests.