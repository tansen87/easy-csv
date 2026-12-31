# Easy Csv

**English** | [简体中文](README_ZH.md)

**The CSV tool for people who don't write code.** Open a file to preview it, work through common clean-up steps with guided forms and export the result, then save those steps as a flow to replay on the next file.

Two workspaces: **Table** (the default landing surface for a fresh install: a lightweight preview with guided steps and export) and **Flow** (the original node canvas with branches, connections and every advanced operation).

Built with [Tauri](https://tauri.app/) v2 + React 19 + React Flow, and powered by [xan](https://github.com/medialab/xan) as the underlying CSV toolkit.

## Contents

- [Screenshots](#screenshots)
- [Download and install](#download-and-install)
- [Features](#features)
- [Prerequisites](#prerequisites)
- [Build from source](#build-from-source)
- [Development](#development)
- [Building](#building)
- [Testing](#testing)
- [Usage](#usage)
  - [Keyboard shortcuts](#keyboard-shortcuts)
- [AI Assistant](#ai-assistant)
- [Documentation](#documentation)
- [License](#license)

## Screenshots

![empty](/docs/img/empty.jpg)

![light](/docs/img/light.jpg)

![dark](/docs/img/dark.jpg)

## Download and install

Grab the file for your platform from the [latest release](https://github.com/tansen87/easy-csv/releases/latest) - every asset carries its version in the name, so pick the row that matches your machine.

| Platform | Download | How to install |
|----------|----------|----------------|
| **Windows 10/11 (x64)** | `EasyCsv_<version>_x64-setup.exe` | Double-click and follow the wizard. It installs per-user into `%LOCALAPPDATA%\EasyCsv` - no administrator rights, no UAC prompt. SmartScreen may warn about an unrecognised app on first run: **More info → Run anyway**. |
| **macOS (Apple silicon)** | `EasyCsv_<version>_aarch64.dmg` | Open the dmg and drag **EasyCsv** into **`~/Applications`** (your home folder, not the system-wide `/Applications`). That is what keeps in-app updates working without a password prompt. |
| **macOS (Intel)** | `EasyCsv_<version>_x64.dmg` | Same as above, with the Intel build. |
| **Linux (x64, portable)** | `EasyCsv_<version>_amd64.AppImage` | `chmod +x EasyCsv_*_amd64.AppImage && ./EasyCsv_*_amd64.AppImage`. The AppImage is the only Linux form that can update itself in place. |
| **Linux (x64, Debian/Ubuntu)** | `EasyCsv_<version>_amd64.deb` | `sudo apt install ./EasyCsv_*_amd64.deb` (or `sudo dpkg -i`). Installed this way, in-app updates are off - download new versions from the releases page instead. |

Notes:

- **`xan` is prepared on first launch.** EasyCsv has no bundled CSV engine; on the first launch it downloads and installs the `xan` component in the background (verifying the manifest signature and the asset's `sha256`) — no trip to Settings → Plugins. If the download fails, retry or place it in the plugin folder yourself.
- **In-app updates** are fetched from GitHub Releases, verified against a signing key, and installed over the running install without touching your data. They work for the Windows installer, a macOS app in `~/Applications`, and the Linux AppImage; they are disabled for the `.deb` and for a macOS app in `/Applications` (see the table).
- **Not sure which files are for you?** `*.sig` and `latest.json` are updater metadata, and the `.app.tar.gz` assets are macOS update payloads - you never download those by hand.

## Features

- **Table workspace** - the default entry: lightweight preview of the first 16 rows, steps recorded on the right for sorting, filtering, deduplication, grouping and more, plus export and copy equivalent xan command
- **Visual pipeline editor** - drag, connect and configure xan commands on a node canvas (dagre auto-layout, cut/fall animations, undo/redo, copy/paste, tidy / fit / zoom / lock tools, left-button select or pan, mouse-button swap)
- **61 built-in xan commands** - from basic `sort` / `filter` / `select` to `pivot`, `window`, `join`, `stats`, `split`, `partition`, `to` / `from` conversion and more, each with a dedicated configuration dialog
- **Guided quick actions** - open forms for sorting, filtering, deduplication, keeping columns, splitting, trimming, case conversion, find/replace, date formatting, rounding, grouping and more from "Add step" or the suggestion rows; pick a column and fill in the parameters to create a step
- **Cleaning and conversion tools** - concatenate CSV files (including folder input and a source-filename column), batch search by column value into per-value output files, split bad rows, clean special characters, convert encoding, split by row count, enumerate within groups, format conversion, CSV → Excel, merge workbooks, and diff two CSVs (with per-file delimiter auto-detection)
- **Charts** - line, scatter, bar, histogram, pie, heatmap and word-cloud views, with SVG export
- **AI assistant** - describe what you want in natural language (Chinese/English), and the assistant generates ready-to-insert pipeline steps via DeepSeek / Qwen / GLM, with saved conversation sessions (history list, rename, delete) and RAG over per-command docs
- **Expression editor** - syntax highlighting and autocomplete for 200+ [Moonblade](https://github.com/medialab/xan) functions
- **Data profiling** - one-click column statistics (count, nulls, min/max/mean, etc.) via `xan stats`
- **Built-in templates** - the template library ships with starting points (a runnable sample pipeline, quick clean-up, profiling, grouping, sort + top N)
- **Pipeline versioning** - save / restore / delete pipeline versions with tags
- **Right sidebar** - version history, data profile, pipeline variables and the AI assistant in one dock (`Alt+1`–`4`)
- **Bottom dock** - logs and per-step result tables in one tabbed dock (`Alt+Q` / `Alt+R`); the log view opens automatically when a run starts and keeps per-step output
- **Settings** - category-by-category settings with cross-category search, editable keyboard shortcuts, theme presets and automatic saving
- **Bilingual UI** - English / Chinese / system language, plus dark/light/system themes

## Prerequisites

- [Node.js](https://nodejs.org/) (v18 or higher)
- [pnpm](https://pnpm.io/)
- [Rust](https://www.rust-lang.org/) toolchain (1.94 or higher)

## Build from source

1. Provide an `xan` binary for local development: put `xan.exe` in `src-tauri/resources/plugins/windows-x86_64/` (the app also looks on `PATH`). Release installers do not bundle it - users install `xan` once from **Settings → Plugins**. You can build it with `cargo build --release` from the [xan](https://github.com/medialab/xan) source, or download a pre-built binary from [xan releases](https://github.com/medialab/xan/releases).
2. Install project dependencies:

```bash
pnpm install
```

## Development

```bash
pnpm tauri dev
```

## Building

```bash
pnpm tauri build
```

## Testing

```bash
pnpm test        # run the vitest suite
pnpm test:watch  # watch mode
```

## Usage

1. **Open a CSV** - drag & drop a file onto the window, or use `Ctrl+O`. Nothing to hand yet? Click **Try the sample data** on the welcome screen for a sample dataset plus a pipeline that already runs.
2. **Add a step** - in the Table workspace pick a suggestion row or **Add step**; in the Flow workspace press `Ctrl+F` for command search and click any of the 61 xan commands, or press `Alt+A` to describe what you need and let the assistant build the step.
3. **Pipelines and branches** - a new step becomes **its own branch** and applies straight to the input, so it runs without being connected. To chain two steps, **right-press on an operation node** and drag onto the target (the connection must start on an operation node; the canvas's gesture card lists the rest).
4. **Configure parameters** - click the gear icon on a step card, or double-click the node.
5. **Execute** - press `Ctrl+R`. A progress rail runs along the canvas top, while the tab row reports the current branch, step and elapsed time with a cancel action. The bottom dock opens automatically when a run starts and keeps each step's logs and result tabs.
6. **Export** - add a `to` or `output` step to write results to disk. `Ctrl+S` / `Ctrl+E` save and export the pipeline itself, and the template library (`Ctrl+T`) ships with built-in starting points.

### Keyboard shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+F` | Command search |
| `Ctrl+O` / `Ctrl+N` | Open file / open file in new tab |
| `Ctrl+S` / `Ctrl+E` | Save / export pipeline |
| `Ctrl+I` | Import pipeline |
| `Ctrl+T` | Template library |
| `Ctrl+Z` / `Ctrl+Y` | Undo / redo |
| `Ctrl+R` | Execute pipeline |
| `F5` | Refresh input file |
| `Alt+Q` / `Alt+R` | Bottom dock / Results |
| `Alt+A` | AI Assistant |
| `Alt+1` / `2` / `3` / `4` | Sidebar: Version History / Data Profile / Variables / AI |
| `W`/`A`/`S`/`D` | Pan canvas (hold `Shift` to speed up) |

Shortcuts can be rebound in **Settings → Shortcuts**.

## AI Assistant

Configure your provider and API key in **Settings → AI**. You can open the AI panel from the right sidebar (`Alt+A` or `Alt+4`).

Supported providers:

| Provider | Model examples |
|----------|----------------|
| DeepSeek | `deepseek-v4-flash`, `deepseek-v4-pro` |
| Qwen | `qwen-turbo`, `qwen-max`, `qwen3.7-plus` |
| GLM | `glm-4.7-flash`, `glm-4-flash-250414`, `glm-4-flash` |

The assistant keeps each conversation as a session: open the history list from the AI panel to switch, rename, or delete one, and follow-up messages are answered with that session's context. Generated commands are automatically connected to the last step in your pipeline.

## Documentation

- [docs/AI/INDEX.md](docs/AI/INDEX.md) - full architecture and codebase index (Rust backend, frontend, hooks, components, how to modify each area)
- [docs/AI/USAGE.md](docs/AI/USAGE.md) - merged usage docs for the bundled xan commands
- [src/docs/AI_usage/](src/docs/AI_usage) - generated per-command docs (source: `pnpm run generate-ai-usage`)
- [src/docs/cmd/](src/docs/cmd) - per-command help docs (English)
- [docs/cmd_zh/](docs/cmd_zh) - per-command help docs (Chinese)

## License

MIT
