# Changelog

## [0.8.10] - 2026-12-27

18 commits since v0.8.9.

### Added

- **Concatenate CSV tool (Tools → Concatenate CSV)**: stack several CSV files into one table through the bundled `xan cat rows` command. Add files and/or folders (with an optional **Include subfolders** toggle), review the scanned CSV list, and keep **Align columns by name (union)** on (the default) to take the union of headers and leave missing cells empty — turn it off when every file must have identical headers. Pick the output CSV path (defaults to `<source>_cat.csv` beside the first source), see the exact command preview, and follow progress and a result summary; the last successful run (sources, options, output, stats) is persisted in `localStorage` (`easy-csv-cat-csv-last`) so the result is still shown after closing the dialog or restarting the app. The `cat` command metadata also gained the `--source-column` option to prepend a column with each row's source file path.
- **Batch Search tool (Tools → Batch Search)**: filter a CSV by the values of a column and write one CSV per value (`<base>_<value>.csv` next to the source file, or into a chosen output folder). Supports text and number operators (`equals`, `not_equals`, `starts_with`, `ends_with`, `contains`, `regex`, `is_null`/`is_not_null`, numeric comparisons), case-insensitive matching, and values either entered manually (one per line) or extracted from a column via `frequency`. Runs show live per-value progress, report generated files and failures in a summary, persist the last successful run (`easy-csv-batch-search-last`), show the elapsed timer in the Tools menu, and announce completion with a toast if the dialog was closed while running.
- **Unified right sidebar and bottom dock**: the AI assistant now lives in the right-hand dock as a fourth tab next to Version History, Data Profile and Pipeline Variables (`Alt+1`–`4`); the dock body stays mounted so the AI conversation survives switching tabs or closing the dock. Logs and per-step result tables share the bottom dock as tabs (`Alt+Q` bottom dock, `Alt+R` results), which now has a single accent top edge instead of inner dividers. The **查看** dropdown was replaced by a sidebar toggle icon that opens the version control panel directly.

### Changed

- **Settings use single-category pages**: the sidebar switches one category page at a time instead of scrolling through all groups; typing in the search box temporarily replaces the page with every matching category grouped together. Sections were regrouped into **General**, **Data & canvas**, **Window & notifications**, **Runs & logs**, **Shortcuts**, **Plugins**, **AI**, **Updates** and **Maintenance** (delimiter, headers and double-click fit view under Data & canvas; notifications and tray under Window & notifications; concurrency and log settings under Runs & logs).
- **Simple / Advanced toggle on the brand**: the segmented switch in the title bar was replaced by clicking the **Easy Csv** wordmark — its colour carries the mode (amber = Simple, ink = Advanced) and a toast announces the mode after switching.
- **CSV diff detects delimiters per file**: each file now resolves its own delimiter automatically (Rust `diff_csv_files` takes optional delimiters and falls back to auto-detection per file), so files using different separators compare correctly without selecting a delimiter in the dialog.
- **Pipeline and template file extensions renamed**: exported pipelines are now `.easycsv-flow.json` (was `.xanflow`) and templates `.easycsv-template.json`; import dialogs, bootstrap detection and copy were updated.
- **Rounded window corners clipped purely in CSS**: native Windows frame-region hacks (`SetWindowRgn`) were removed; the frameless window clips to an 8px rounded shape via CSS `clip-path` with transparent root backgrounds, and disables decorations/shadow through the Tauri window API.
- **Canvas middle-button panning disabled**: panning is now left drag (pan tool / swap) or Space + drag; help shortcuts were updated for the new layout (`Alt+Q` bottom dock, `Alt+R` results, `Alt+A` AI, `Alt+1`–`4` sidebar panels).
- **Release workflow publishes automatically**: once every platform job succeeds, a `finalize-release` job publishes the GitHub draft release and marks it as **Latest**, removing the manual publish step.

### Fixed

- **CSV diff key-column chips** now scroll inside a `ScrollArea` (with the horizontal scrollbar hidden) instead of overflowing the dialog.
- **Scrollbars only show on overflow**: dialogs and panels switched to `ScrollArea type="auto"` so scrollbars no longer stay visible when content fits.

### Removed

- **Data lineage panel removed**: the View → Data lineage entry, panel, fullscreen swimlane graph, lineage hook/types/i18n, JSON export and the `save_lineage_data` / `load_lineage_data` backend commands and storage were deleted (design 045 is kept as a decision record).
- **Legacy batch commands retired**: the `batch-search` command and quick action were removed in favour of the dedicated Batch Search tool, and the `batch-from` / `batch-to` commands, forms and `useBatchConvert` hook were removed now that the unified Format Conversion tool covers batch conversion.

### Docs

- README, README_ZH and `docs/AI/USAGE.md` refreshed for the new right sidebar, bottom dock, Tools menu entries and keyboard shortcuts; design notes for the removed lineage panel and view dock were updated to match.