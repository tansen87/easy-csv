# Changelog

## [0.8.11] - 2027-01-01

25 commits since v0.8.10.

### Added

- **Table workspace is now the default, with a redesigned landing page** (design `097_editor-first-redesign`): a fresh install opens in the table workspace, while returning installs keep the surface they were using; the two workspaces are renamed **Table** and **Flow** and still render the same pipeline. The table workspace is one sheet with header actions: **Add step** stays in the header (the bottom "Add another step" button is gone), steps can be dragged to reorder and a row menu offers **Add step after this** (only when the flow is a straight chain; the check is topology-based), a run or export in flight can be stopped with **Cancel run** ("Run cancelled"), durations read in whole seconds, and **Open export folder** only appears after something has been exported. The export dialog uses the header close icon and shortens the Excel label, and the "more operations" hint now points at the **Easy Csv** wordmark. The new landing page reads "Drop a CSV here and edit it", keeps CSV/Excel/Parquet/DuckDB cards with **Import flow** and GitHub star actions, offers five common tasks (Merge CSV files, Batch search, Convert format, Compare two CSVs, Separate bad rows) with a hint to the Tools menu, replays the Sales cleanup example through its three steps, and lists recent flows.
- **Equivalent xan command preview**: the table workspace footer has a right-aligned **Equivalent xan command** button that opens a floating dialog with the generated `xan` command and a copy button.
- **Fullscreen table preview**: the input data preview on the canvas can expand to a fullscreen dialog showing up to 100 rows and closes with `Esc`.
- **Unified workflow and template file format, and a clearer import flow**: templates and exported workflows now share one `{version: 2, kind: "workflow", workflows: [{name, description, snapshot}]}` format that carries the pipeline, edges, input path and variables but never parsed rows. The parser still reads v1 template files, bare arrays or single templates, and the old flat `.easycsv-flow.json`, so existing files keep working. Importing a workflow asks whether to **Add to library** or **Open in current tab** (a multi-workflow file goes to the library), and the template library, command palette section (**Templates & workflows**) and drag-and-drop share that flow.
- **DuckDB SQL editor revamp** (design `096_duckdb-editor-optimization`): DuckDB gets its own dialog with a rebuilt SQL editor — corrected highlighting for strings (including `''` escapes and `$$...$$`), quoted identifiers, comments, numbers and operators; line numbers with current-line highlighting, bracket matching, auto-indent/pairing, Tab indent and comment toggle; find & replace (find, replace, replace all); an expand/collapse editor toggle; cursor-aware SQL templates grouped into Basic / Aggregate / Window / Join; a visible **Columns** list that inserts at the cursor; context-aware completion with proper listbox accessibility; inline prechecks for unclosed strings, parentheses and block comments with line numbers; and a status bar showing `Ln / Col` plus the `input` / `src.<table>` hint. IME composition and the native undo stack are no longer disturbed.
- **Theme fine-tuning**: Settings → General gains an **accent hue** slider (0–360°) that shifts the chosen preset's hue while keeping its lightness and chroma locked — picking a preset clears the override — and a **Surface tint** switch that mixes a touch of the accent into canvas and card surfaces without changing the light/dark hierarchy. Both persist locally.
- **Interface colour presets**: the window and canvas background can be set to Paper, Neutral, Cool or White (暖纸 / 中性 / 冷灰 / 纯白); the setting was renamed from "Canvas colour" to **Interface colour**, and the chosen tone now also reaches dialogs (Settings, Help) and paper surfaces.
- **Run duration in the log header**: each log group header shows how long the run took, formatted with minutes and hours (`xh ym zs`), and elapsed readouts across timers and history use whole-second formatting.
- **About dialog and app icons refreshed**: About now has a centred app icon header and a floating close button; the application icon set was regenerated for all Windows/macOS/Linux sizes.

### Changed

- **AI panel uses the shared dock header**, and the right-hand dock gained the same 2px accent top edge as the bottom dock.
- **Dialog footers simplified**: redundant Cancel buttons were removed from the command form shell, parameter sheet and quick-action shell; the header close button, `Esc` and backdrop still close them.
- **Design documents moved** into `docs/design/documents/` (62 files moved, references updated).
- **Copy and layout polish**: the Chinese filter group label is now 筛选行, the trailing ellipsis was dropped from "Export this step's result", the add-step header layout was fixed, and the lint `max-lines` limit was raised to 1200.

### Fixed

- **Browser context menu suppressed** in the onboarding guide, settings dialog, empty state, side dock, table workspace, add-step menu and export dialog.
- **Empty state hides both docks**: with no input file and no steps, the side dock and bottom dock stay closed and their toggles do nothing.
- **Split bad rows opens the Separate CSV dialog** from the landing page's common tasks, and the streaming/quoting hints were shortened ("Streaming", "Ignore quoting", "Select when the file is very large", "Select when double quotes are plain text only").
- **Reorder eligibility uses a topology check** (`isLinearChain`), so a branched flow correctly locks drag-reorder in the table workspace.

### Docs

- Designs `096_duckdb-editor-optimization` and `097_editor-first-redesign` added (alongside prototypes `094` theme system and `095` step ordering), design documents relocated to `docs/design/documents/`, and README / README_ZH / `docs/AI/INDEX.md` refreshed for the table workspace, new landing page, workflow format and theme controls.