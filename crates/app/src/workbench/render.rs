//! M3 workbench UI: result/log/run bottom dock and simple-mode work surface.

use cpui::{Align, Color, CursorIcon, IconName, Key, Style, TableColumn, Theme, Ui};

use crate::flow::model::NodeKind;
use crate::flow::NodeId;
use crate::i18n::{Locale, t, tr};
use crate::workbench::{
  BranchStatus, DockTab, LogFilter, LogLevel, SimpleColumnMenu, Workbench, one_line,
};

/// State of the simple-mode export confirmation (`SimpleExportDialog`).
#[derive(Clone, Debug)]
pub struct SimpleExportDialogState {
  pub tab_id: String,
  pub format: String,
  pub delimiter: String,
  pub path: String,
}

pub enum SimpleExportDialogResult {
  None,
  Cancel,
  Submit {
    format: String,
    delimiter: String,
    path: String,
  },
}

/// `<source dir><base>_easycsv_<stamp>.<ext>` — the export always lands beside
/// the source file (v0.8.10 `buildExportPath`).
pub fn build_simple_export_path(
  input_file: &str,
  file_name: &str,
  format: &str,
  stamp: &str,
) -> String {
  let source = input_file.trim();
  let sep = source.rfind(['/', '\\']);
  let directory = sep.map(|index| &source[..=index]).unwrap_or("");
  let name = std::path::Path::new(file_name.trim())
    .file_stem()
    .and_then(|stem| stem.to_str())
    .filter(|stem| !stem.is_empty())
    .unwrap_or("result");
  let extension = if format == "xlsx" { "xlsx" } else { "csv" };
  format!("{directory}{name}_easycsv_{stamp}.{extension}")
}

fn replace_simple_export_ext(path: &str, format: &str) -> String {
  let next = if format == "xlsx" { "xlsx" } else { "csv" };
  let path_ref = std::path::Path::new(path);
  let has_known_ext = path_ref
    .extension()
    .and_then(|ext| ext.to_str())
    .is_some_and(|ext| ext.eq_ignore_ascii_case("csv") || ext.eq_ignore_ascii_case("xlsx"));
  if has_known_ext {
    path_ref.with_extension(next).display().to_string()
  } else {
    path.to_string()
  }
}

fn export_file_name(path: &str) -> String {
  let sep = path.rfind(['/', '\\']);
  sep.map(|index| path[index + 1..].to_string())
    .unwrap_or_else(|| path.to_string())
}

pub fn render_table(ui: &mut Ui<'_>, headers: &[String], rows: &[Vec<String>], locale: Locale) {
  let numeric: Vec<bool> = headers
    .iter()
    .enumerate()
    .map(|(column, _)| {
      let mut any = false;
      for row in rows.iter().take(200) {
        let value = row.get(column).map(|cell| cell.trim()).unwrap_or("");
        if value.is_empty() {
          continue;
        }
        if value.parse::<f64>().is_err() {
          return false;
        }
        any = true;
      }
      any
    })
    .collect();
  let columns: Vec<TableColumn<'_>> = if headers.is_empty() {
    vec![TableColumn::new(t(locale, "no_headers")).w_fill()]
  } else {
    headers
      .iter()
      .enumerate()
      .map(|(index, header)| {
        let column = TableColumn::new(header.as_str()).w(180.0).resizable();
        if numeric.get(index).copied().unwrap_or(false) {
          column.align(Align::End)
        } else {
          column
        }
      })
      .collect()
  };
  ui.table(&columns, rows.len())
    .row_height(28.0)
    .h_fill()
    .show(|row, index| {
      if let Some(cells) = rows.get(index) {
        for cell in cells {
          row.text(cell).text_size(13.0);
        }
      }
    });
}

fn log_level_style(_locale: Locale, level: LogLevel) -> &'static str {
  level.label()
}

#[derive(Default)]
pub struct DockActions {
  /// Save the current log text to `data/logs/export-*.log`.
  pub export_logs: bool,
  /// Text captured when `export_logs` was requested.
  pub export_log_text: String,
  /// Open the standalone execution-history dialog (log header "history").
  pub open_history: bool,
  pub open_logs_dir: bool,
  /// Run panel: open a branch's result in the Result tab.
  pub open_branch_result: Option<usize>,
  /// Run panel: re-run one branch alone.
  pub rerun_branch: Option<usize>,
  /// Run panel: run the branches that were not selected for the last run.
  pub run_remaining: bool,
  /// Run panel: cancel the in-flight run.
  pub cancel_run: bool,
}

pub fn render_bottom_dock(
  ui: &mut Ui<'_>,
  wb: &mut Workbench,
  tab_idx: usize,
  locale: Locale,
  active_running: bool,
  max_height: f32,
) -> DockActions {
  let mut actions = DockActions::default();
  let Workbench {
    tabs,
    log_filter,
    log_scope_all,
    log_search,
    dock_open,
    dock_height,
    dock_maximized,
    dock_drag_start,
    ..
  } = wb;
  if !*dock_open || tab_idx >= tabs.len() {
    return actions;
  }
  // Bottom drawer (design 084): flush with the canvas desk (--canvas-bg), a
  // single 2px accent rule on top, an 8px-tall header with tab-selected pills,
  // and maximize/close icon buttons. Default 260px, drag the 5px top grip to
  // resize (min 160), maximize fills the canvas column.
  let max_h = max_height.max(160.0);
  let pointer_y = ui.input().pointer.map(|p| p.1);
  let down = ui.input().down;
  if let Some((start_y, start_h)) = *dock_drag_start {
    if down {
      if let Some(py) = pointer_y {
        *dock_height = (start_h + (start_y - py)).clamp(160.0, max_h);
        *dock_maximized = false;
        ui.set_cursor(CursorIcon::ResizeVertical);
      }
    } else {
      *dock_drag_start = None;
    }
  }
  if !*dock_maximized {
    *dock_height = (*dock_height).clamp(160.0, max_h);
  }
  let height = if *dock_maximized { max_h } else { *dock_height };
  let theme = ui.theme().clone();
  let dark = crate::theme::is_dark(&theme);
  let canvas = crate::theme::canvas(&theme);
  let logs_count = tabs[tab_idx].logs.len();
  let runs_count = tabs[tab_idx].branches.len();
  let result_branches: Vec<usize> = tabs[tab_idx]
    .branches
    .iter()
    .enumerate()
    .filter(|(_, branch)| branch.result.is_some() || branch.error.is_some())
    .map(|(position, _)| position)
    .collect();
  // React dockTabs: the Run tab only exists while the tab has run branches and
  // one result tab exists per branch with a result/error; a stale selection
  // falls back to Logs.
  if tabs[tab_idx].dock_tab == DockTab::Runs && runs_count == 0 {
    tabs[tab_idx].dock_tab = DockTab::Logs;
  }
  if tabs[tab_idx].dock_tab == DockTab::Result && result_branches.is_empty() {
    tabs[tab_idx].dock_tab = DockTab::Logs;
  }
  let mut pick_tab: Option<DockTab> = None;
  let mut pick_branch: Option<usize> = None;
  let mut close_dock = false;
  let mut toggle_maximize = false;
  let mut clear_logs = false;
  let log_copy_text = tabs[tab_idx]
    .logs
    .iter()
    .map(|entry| {
      format!(
        "{} {} {} {}",
        entry.time,
        log_level_style(locale, entry.level),
        entry.tab_name,
        entry.message
      )
    })
    .collect::<Vec<_>>()
    .join("\n");

  ui.container(Style::column().w_fill().h(height).bg(canvas))
    .children(|ui| {
      // 5px drag grip above the accent edge (hidden while maximized).
      if !*dock_maximized {
        let ((), grip) = ui
          .container(
            Style::row()
              .w_fill()
              .h(5.0)
              .bg(theme.background.alpha(0.0)),
          )
          .hover(|s| s.bg(theme.accent.alpha(0.15)))
          .children_with_response(|_| {});
        if grip.hovered() || grip.pressed() {
          ui.set_cursor(CursorIcon::ResizeVertical);
        }
        if grip.pressed() {
          if let Some(py) = pointer_y {
            *dock_drag_start = Some((py, height));
          }
        }
      }

      // Theme edge: the only line on the dock.
      ui.container(Style::row().w_fill().h(2.0).bg(theme.accent.alpha(0.40)))
        .children(|_| {});

      // Header row: tabs on the left, running hint + maximize/close on the right.
      ui.container(
        Style::row()
          .w_fill()
          .h(32.0)
          .px(8.0)
          .gap(8.0)
          .items_center(),
      )
      .children(|ui| {
        let dock_kind = tabs[tab_idx].dock_tab;
        let active_branch = tabs[tab_idx].active_branch;
        let mut tabs_def: Vec<(DockTab, Option<usize>, String, String, bool)> = vec![(
          DockTab::Logs,
          None,
          t(locale, "dock_logs").to_string(),
          logs_count.to_string(),
          false,
        )];
        if runs_count > 0 {
          tabs_def.push((
            DockTab::Runs,
            None,
            t(locale, "dock_runs").to_string(),
            runs_count.to_string(),
            false,
          ));
        }
        for (order, position) in result_branches.iter().enumerate() {
          let branch = &tabs[tab_idx].branches[*position];
          let label =
            t(locale, "branch_tab").replace("{n}", &format!("{:02}", branch.index + 1));
          let count = if branch.error.is_some() {
            t(locale, "run_state_failed").to_string()
          } else if let Some(table) = branch
            .result
            .as_ref()
            .and_then(|result| result.table.as_ref())
          {
            if table.truncated {
              t(locale, "result_truncated_rows")
                .replace("{n}", &table.total_rows.to_string())
            } else {
              table.total_rows.to_string()
            }
          } else {
            "—".to_string()
          };
          let unseen = order == 0 && tabs[tab_idx].result_unread;
          tabs_def.push((DockTab::Result, Some(*position), label, count, unseen));
        }
        ui.container(Style::row().gap(2.0).items_center()).children(|ui| {
          for (kind, branch_pos, label, count, unseen) in tabs_def {
            let active = match branch_pos {
              Some(position) => dock_kind == DockTab::Result && active_branch == position,
              None => dock_kind == kind,
            };
            let tab_bg = if active {
              theme.surface.mix(theme.accent, if dark { 0.14 } else { 0.12 })
            } else {
              theme.surface.alpha(0.0)
            };
            let mut tab_style = Style::row()
              .h(24.0)
              .px(8.0)
              .gap(6.0)
              .items_center()
              .rounded(5.0)
              .bg(tab_bg);
            if active {
              if dark {
                tab_style = tab_style.ring(1.0, theme.accent.alpha(0.30));
              } else {
                tab_style = tab_style.shadow(2.0, 1.0, theme.foreground.alpha(0.08));
              }
            }
            let ((), resp) = ui
              .container(tab_style)
              .hover(|s| {
                if active {
                  s
                } else {
                  s.bg(theme.muted.alpha(0.60))
                }
              })
              .children_with_response(|ui| {
                let mut text = ui
                  .text(label)
                  .text_size(11.5)
                  .text_color(if active {
                    theme.foreground
                  } else {
                    theme.muted_foreground
                  });
                if active {
                  text = text.font_medium();
                }
                drop(text);
                ui.text(count)
                  .mono()
                  .tabular_nums(true)
                  .text_size(9.5)
                  .text_color(theme.muted_foreground);
                if unseen {
                  ui.container(Style::row().w(4.0).h(4.0).rounded(2.0).bg(theme.accent))
                    .children(|_| {});
                }
              });
            if resp.clicked() {
              if let Some(position) = branch_pos {
                pick_branch = Some(position);
                pick_tab = Some(DockTab::Result);
              } else {
                pick_tab = Some(kind);
              }
            }
          }
        });
        // Active-tab meta slot in the dock header (LogPanel filter controls
        // live here instead of inside the log body).
        if dock_kind == DockTab::Logs {
          // Level chips (React LogPanel toolbar): 全部 + one chip per level,
          // each carrying its count over the tab scope.
          let mut totals = [0usize; 4];
          {
            let scope_tabs: &[crate::workbench::TabState] = if *log_scope_all {
              tabs
            } else {
              &tabs[tab_idx..tab_idx + 1]
            };
            for tab in scope_tabs {
              for entry in &tab.logs {
                let slot = match entry.level {
                  LogLevel::Info => 0,
                  LogLevel::Success => 1,
                  LogLevel::Warn => 2,
                  LogLevel::Error => 3,
                };
                totals[slot] += 1;
              }
            }
          }
          let chip_defs: [(LogFilter, &str, usize, Option<Color>); 5] = [
            (LogFilter::All, t(locale, "all_logs"), totals[0] + totals[1] + totals[2] + totals[3], None),
            (LogFilter::Info, t(locale, "log_level_info"), totals[0], Some(theme.accent)),
            (LogFilter::Success, t(locale, "log_level_success"), totals[1], Some(theme.success)),
            (LogFilter::Warn, t(locale, "log_level_warn"), totals[2], Some(theme.warning)),
            (LogFilter::Error, t(locale, "log_level_error"), totals[3], Some(theme.danger)),
          ];
          for (filter_value, label, count, dot) in chip_defs {
            let active = *log_filter == filter_value;
            let mut chip_style = Style::row()
              .h(22.0)
              .px(8.0)
              .gap(4.0)
              .items_center()
              .rounded(11.0)
              .bg(if active { theme.muted } else { theme.muted.alpha(0.0) });
            if active {
              chip_style = chip_style.border(1.0, theme.border);
            }
            let ((), chip_resp) = ui
              .container(chip_style)
              .hover(|s| {
                if active {
                  s
                } else {
                  s.bg(theme.muted.alpha(0.6))
                }
              })
              .children_with_response(|ui| {
                if let Some(color) = dot {
                  ui.container(
                    Style::row().w(6.0).h(6.0).rounded(3.0).bg(color),
                  )
                  .children(|_| {});
                }
                ui.text(label)
                  .text_size(10.5)
                  .text_color(if active {
                    theme.foreground
                  } else {
                    theme.muted_foreground
                  });
                ui.text(count.to_string())
                  .mono()
                  .tabular_nums(true)
                  .text_size(9.5)
                  .text_color(theme.muted_foreground);
              });
            if chip_resp.clicked() {
              *log_filter = filter_value;
            }
          }
          // Tab scope segmented pill: 当前标签页 / 全部.
          ui.container(
            Style::row()
              .h(22.0)
              .rounded(11.0)
              .border(1.0, theme.border)
              .overflow_hidden(),
          )
          .children(|ui| {
            for (label, is_all) in [
              (t(locale, "log_scope_current"), false),
              (t(locale, "all_logs"), true),
            ] {
              let active = *log_scope_all == is_all;
              let ((), resp) = ui
                .container(
                  Style::row()
                    .h_fill()
                    .px(8.0)
                    .gap(4.0)
                    .items_center()
                    .bg(if active { theme.muted } else { theme.muted.alpha(0.0) }),
                )
                .hover(|s| {
                  if active {
                    s
                  } else {
                    s.bg(theme.muted.alpha(0.5))
                  }
                })
                .children_with_response(|ui| {
                  ui.text(label)
                    .text_size(10.5)
                    .text_color(if active {
                      theme.foreground
                    } else {
                      theme.muted_foreground
                    });
                });
              if resp.clicked() {
                *log_scope_all = is_all;
              }
            }
          });
        } else if dock_kind == DockTab::Result {
          render_result_meta(ui, &tabs[tab_idx], locale);
        } else if dock_kind == DockTab::Runs {
          // React RunMeta: quiet lamps + counts for the active run.
          let branches = &tabs[tab_idx].branches;
          let running = branches
            .iter()
            .filter(|branch| branch.status == BranchStatus::Running)
            .count();
          let done = branches
            .iter()
            .filter(|branch| branch.status == BranchStatus::Done)
            .count();
          let failed = branches
            .iter()
            .filter(|branch| branch.status == BranchStatus::Failed)
            .count();
          ui.container(Style::row().gap(10.0).items_center()).children(|ui| {
            for (count, label, color) in [
              (running, t(locale, "run_state_running"), theme.accent),
              (done, t(locale, "run_state_done"), theme.success),
              (failed, t(locale, "run_state_failed"), theme.danger),
            ] {
              if count == 0 {
                continue;
              }
              ui.container(Style::row().gap(4.0).items_center()).children(|ui| {
                ui.container(Style::row().w(6.0).h(6.0).rounded(3.0).bg(color))
                  .children(|_| {});
                ui.text(format!("{count}"))
                  .mono()
                  .text_size(10.0)
                  .text_color(theme.foreground);
                ui.text(label)
                  .mono()
                  .text_size(10.0)
                  .text_color(theme.muted_foreground);
              });
            }
          });
        }
        ui.spacer();
        if active_running {
          let _ = ui.spinner();
          ui.text(t(locale, "dock_running_hint"))
            .text_size(11.0)
            .text_color(theme.muted_foreground);
        }
        // Logs tab: search + actions sit flush right, ahead of the dock
        // maximize/close (main LogPanel toolbar: search is `ml-auto`).
        if dock_kind == DockTab::Logs {
          let _ = ui
            .text_input(log_search)
            .placeholder(t(locale, "log_search_placeholder"))
            .w(150.0);
          let has_logs = !tabs[tab_idx].logs.is_empty();
          if ui
            .button(t(locale, "log_export"))
            .icon(IconName::Download)
            .small()
            .ghost()
            .icon_only()
            .disabled(!has_logs)
            .tooltip(t(locale, "log_export_tip"))
            .clicked()
          {
            actions.export_logs = true;
            actions.export_log_text = log_copy_text.clone();
          }
          if ui
            .button(t(locale, "log_open_dir_tip"))
            .icon(IconName::FolderOpen)
            .small()
            .ghost()
            .icon_only()
            .tooltip(t(locale, "log_open_dir_tip"))
            .clicked()
          {
            actions.open_logs_dir = true;
          }
          if ui
            .button(t(locale, "log_history"))
            .icon(IconName::History)
            .small()
            .ghost()
            .icon_only()
            .tooltip(t(locale, "log_history_tip"))
            .clicked()
          {
            actions.open_history = true;
          }
          if ui
            .button(t(locale, "log_clear"))
            .icon(IconName::Trash)
            .small()
            .ghost()
            .icon_only()
            .disabled(!has_logs)
            .tooltip(t(locale, "log_clear_tip"))
            .clicked()
          {
            clear_logs = true;
          }
        }
        let max_label = if *dock_maximized {
          t(locale, "header_restore")
        } else {
          t(locale, "header_maximize")
        };
        if ui
          .button(max_label)
          .icon(if *dock_maximized {
            IconName::Shrink
          } else {
            IconName::Expand
          })
          .small()
          .ghost()
          .icon_only()
          .tooltip(max_label)
          .clicked()
        {
          toggle_maximize = true;
        }
        if ui
          .button(t(locale, "header_close"))
          .icon(IconName::Close)
          .small()
          .ghost()
          .icon_only()
          .tooltip(t(locale, "header_close"))
          .clicked()
        {
          close_dock = true;
        }
      });

      if let Some(position) = pick_branch {
        tabs[tab_idx].select_branch(position);
      }
      if let Some(kind) = pick_tab {
        tabs[tab_idx].dock_tab = kind;
        if kind == DockTab::Result {
          tabs[tab_idx].result_unread = false;
        }
      }
      if clear_logs {
        tabs[tab_idx].logs.clear();
      }
      if toggle_maximize {
        *dock_maximized = !*dock_maximized;
      }
      if close_dock {
        *dock_open = false;
        *dock_maximized = false;
        return;
      }

      let mut toggle_collapse: Option<String> = None;
      let mut log_rerun_branch: Option<usize> = None;
      let mut log_hover_updates: Vec<(String, bool)> = Vec::new();
      ui.container(
        Style::column()
          .w_fill()
          .fill()
          .px(12.0)
          .pb(10.0)
          .gap(6.0),
      )
      .children(|ui| {
        let dock_kind = tabs[tab_idx].dock_tab;
        match dock_kind {
          DockTab::Logs => {
            render_logs(
              ui,
              tabs,
              tab_idx,
              locale,
              log_filter,
              log_scope_all,
              log_search,
              &tabs[tab_idx].log_collapsed,
              &tabs[tab_idx].log_hover,
              &mut log_hover_updates,
              &mut toggle_collapse,
              &mut log_rerun_branch,
            );
          }
          DockTab::Result => {
            let tab = &mut tabs[tab_idx];
            render_result(ui, tab, locale);
          }
          DockTab::Runs => {
            render_run_panel(ui, &mut tabs[tab_idx], locale, active_running, &mut actions);
          }
        }
      });
      if let Some(key) = toggle_collapse {
        let tab = &mut tabs[tab_idx];
        if !tab.log_collapsed.remove(&key) {
          tab.log_collapsed.insert(key);
        }
      }
      for (key, hovered) in log_hover_updates {
        if hovered {
          tabs[tab_idx].log_hover.insert(key, true);
        } else {
          tabs[tab_idx].log_hover.remove(&key);
        }
      }
      if let Some(position) = log_rerun_branch {
        actions.rerun_branch = Some(position);
      }
    });
  actions
}

fn render_logs(
  ui: &mut Ui<'_>,
  tabs: &[crate::workbench::TabState],
  tab_idx: usize,
  locale: Locale,
  level_filter: &mut LogFilter,
  scope_all: &mut bool,
  search: &mut String,
  collapsed: &std::collections::HashSet<String>,
  hover: &std::collections::HashMap<String, bool>,
  hover_updates: &mut Vec<(String, bool)>,
  toggle_collapse: &mut Option<String>,
  rerun_branch: &mut Option<usize>,
) {
  let theme = ui.theme().clone();
  let needle = search.trim().to_lowercase();
  let scope_tabs: &[crate::workbench::TabState] = if *scope_all {
    tabs
  } else {
    &tabs[tab_idx..tab_idx + 1]
  };
  let mut all_scoped: Vec<&crate::workbench::LogEntry> = Vec::new();
  for tab in scope_tabs {
    for entry in &tab.logs {
      all_scoped.push(entry);
    }
  }
  let entries: Vec<&crate::workbench::LogEntry> = all_scoped
    .iter()
    .copied()
    .filter(|entry| {
      level_filter.matches(entry.level)
        && (needle.is_empty() || entry.message.to_lowercase().contains(&needle))
    })
    .collect();

  let today =
    crate::workbench::day_number_from_ms(crate::workbench::now_epoch_ms());

  if entries.is_empty() {
    let raw_empty = all_scoped.is_empty();
    ui.column().w_fill().pt(20.0).gap(2.0).children(|ui| {
      ui.text(if raw_empty {
        t(locale, "no_logs_yet")
      } else {
        t(locale, "no_matching_logs")
      })
      .text_size(12.5)
      .font_medium()
      .text_color(theme.muted_foreground);
      if raw_empty {
        ui.text(t(locale, "execute_pipeline_hint"))
          .text_size(11.5)
          .text_color(theme.muted_foreground.alpha(0.7));
      }
    });
    return;
  }

  let groups = crate::workbench::log_groups::build_log_groups(&entries);
  ui.scroll().w_fill().h_fill().children(|ui| {
    let mut previous_day: Option<i64> = None;
    // Timeline (design 071 prototype): an 11px gutter + 17px rail cell keeps
    // the 1px rail line at x=15 and the content column at x=28 (`pl-7`),
    // the status node (9px) centred on the line at x=15.5.
    ui.column().w_fill().pl(11.0).pb(8.0).children(|ui| {
      for group in &groups {
        if previous_day != Some(group.day) {
          ui.row().w_fill().items_stretch().children(|ui| {
            // The rail keeps running through day separators.
            ui.stack().w(17.0).children(|ui| {
              ui.container(
                Style::column()
                  .absolute()
                  .left(4.0)
                  .top(0.0)
                  .bottom(0.0)
                  .w(1.0)
                  .bg(theme.border),
              )
              .children(|_| {});
            });
            ui.column().w_fill().children(|ui| {
              ui.container(Style::row().h(12.0)).children(|_| {});
              ui.text(log_day_label(group.day, today, locale))
                .mono()
                .tabular_nums(true)
                .text_size(9.5)
                .text_color(theme.muted_foreground);
            });
          });
          previous_day = Some(group.day);
        }
        let is_collapsed = collapsed.contains(&group.key);
        // Actions reveal on header hover (main: opacity-0 group-hover/head:
        // opacity-100). cpui computes the response after children render, so
        // visibility rides on the previous frame's hover state.
        let was_hovered = hover.get(&group.key).copied().unwrap_or(false);
        let group_text = group
          .entries
          .iter()
          .map(|entry| {
            format!(
              "{} {} {} {}",
              entry.time,
              entry.level.label(),
              entry.tab_name,
              entry.message
            )
          })
          .collect::<Vec<_>>()
          .join("\n");
        ui.row().w_fill().items_stretch().children(|ui| {
          // Timeline gutter: the 1px rail line runs the full row height and
          // the node sits on top of it, centred on the 32px header row.
          let (dot_border, dot_bg) = match group.status {
            crate::workbench::log_groups::GroupStatus::Info => {
              (theme.muted_foreground.alpha(0.6), theme.surface)
            }
            crate::workbench::log_groups::GroupStatus::Success => {
              (theme.success, theme.success.alpha(0.2))
            }
            crate::workbench::log_groups::GroupStatus::Warning => {
              (theme.warning, theme.warning.alpha(0.2))
            }
            crate::workbench::log_groups::GroupStatus::Error => {
              (theme.danger, theme.danger.alpha(0.2))
            }
          };
          ui.stack().w(17.0).children(|ui| {
            ui.container(
              Style::column()
                .absolute()
                .left(4.0)
                .top(0.0)
                .bottom(0.0)
                .w(1.0)
                .bg(theme.border),
            )
            .children(|_| {});
            ui.container(
              Style::row()
                .absolute()
                .left(0.0)
                .top(11.0)
                .w(9.0)
                .h(9.0)
                .rounded(4.5)
                .border(1.5, dot_border)
                .bg(dot_bg),
            )
            .children(|_| {});
          });
          // Content column: header + (expanded) entries.
          ui.column().w_fill().children(|ui| {
            let ((), header_resp) = ui
              .row()
              .w_fill()
              .h(32.0)
              .pr(4.0)
              .gap(8.0)
              .items_center()
              .rounded(6.0)
              .hover(|s| s.bg(theme.muted.alpha(0.40)))
              .children_with_response(|ui| {
                ui.icon(if is_collapsed {
                  IconName::ChevronRight
                } else {
                  IconName::ChevronDown
                })
                .size(12.0)
                .text_color(theme.muted_foreground);
                // Label: natural width capped at 220 (main `max-w-[220px]
                // truncate`) so the meta stays right beside a short name.
                ui.container(Style::row().max_w(220.0)).children(|ui| {
                  ui.text(group.label.clone())
                    .truncate()
                    .text_size(11.5)
                    .font_medium()
                    .text_color(theme.foreground);
                });
                let unit = t(locale, "log_count_unit");
                let meta_text = group
                  .entries
                  .first()
                  .map(|entry| entry.time.clone())
                  .unwrap_or_default();
                let meta_text = if unit.is_empty() {
                  format!("{meta_text} · {}", group.entries.len())
                } else {
                  format!("{meta_text} · {} {unit}", group.entries.len())
                };
                ui.text(meta_text)
                  .mono()
                  .tabular_nums(true)
                  .text_size(10.0)
                  .text_color(theme.muted_foreground);
                if group.error_count > 0 {
                  ui.text(format!(
                    "{} {}",
                    group.error_count,
                    t(locale, "log_level_error")
                  ))
                  .mono()
                  .tabular_nums(true)
                  .text_size(10.0)
                  .text_color(theme.danger);
                }
                if group.warn_count > 0 {
                  ui.text(format!(
                    "{} {}",
                    group.warn_count,
                    t(locale, "log_level_warn")
                  ))
                  .mono()
                  .tabular_nums(true)
                  .text_size(10.0)
                  .text_color(theme.warning);
                }
                if group.status == crate::workbench::log_groups::GroupStatus::Success {
                  ui.text(t(locale, "log_level_success"))
                    .mono()
                    .text_size(10.0)
                    .text_color(theme.muted_foreground);
                }
                ui.spacer();
                // Invisible until the row is hovered; keeps its space either
                // way (opacity, not display, in main).
                let action_color = if was_hovered {
                  theme.muted_foreground
                } else {
                  theme.muted_foreground.alpha(0.0)
                };
                let ((), copy_resp) = ui
                  .container(
                    Style::row()
                      .h(22.0)
                      .px(6.0)
                      .items_center()
                      .rounded(5.0),
                  )
                  .hover(|s| s.bg(theme.muted.alpha(0.4)))
                  .children_with_response(|ui| {
                    ui.text(t(locale, "log_copy_all"))
                      .text_size(11.0)
                      .text_color(action_color);
                  });
                if was_hovered && copy_resp.clicked() {
                  ui.copy_text(group_text);
                }
                let rerun_position = group.run_id.as_ref().and_then(|run_id| {
                  tabs[tab_idx]
                    .branches
                    .iter()
                    .position(|branch| &branch.run_id == run_id)
                });
                if let Some(position) = rerun_position {
                  let ((), rerun_resp) = ui
                    .container(
                      Style::row()
                        .h(22.0)
                        .px(6.0)
                        .items_center()
                        .rounded(5.0),
                    )
                    .hover(|s| s.bg(theme.muted.alpha(0.4)))
                    .children_with_response(|ui| {
                      ui.text(t(locale, "log_rerun"))
                        .text_size(11.0)
                        .text_color(action_color);
                    });
                  if was_hovered && rerun_resp.clicked() {
                    *rerun_branch = Some(position);
                  }
                }
              });
            hover_updates.push((group.key.clone(), header_resp.hovered()));
            if header_resp.clicked() {
              *toggle_collapse = Some(group.key.clone());
            }
            if !is_collapsed {
              for entry in &group.entries {
                ui.row().w_fill().gap(8.0).items_start().children(|ui| {
                  ui.container(Style::row().w(48.0).pt(3.0)).children(|ui| {
                    ui.text(entry.time.clone())
                      .mono()
                      .tabular_nums(true)
                      .text_size(10.0)
                      .text_color(theme.muted_foreground.alpha(0.7));
                  });
                  ui.container(Style::row().pt(6.0)).children(|ui| {
                    ui.container(
                      Style::row()
                        .w(6.0)
                        .h(6.0)
                        .rounded(3.0)
                        .bg(log_dot_color(&theme, entry.level)),
                    )
                    .children(|_| {});
                  });
                  ui.text(entry.message.clone())
                    .w_fill()
                    .mono()
                    .text_size(11.0)
                    .line_height(17.0)
                    .text_color(theme.foreground);
                });
              }
            }
          });
        });
      }
    });
  });
}

/// Dot colour for a log level (info rides the accent, like the old table's
/// muted WARN tone; success/warning/error carry their semantic colours).
fn log_dot_color(theme: &Theme, level: LogLevel) -> Color {
  match level {
    LogLevel::Info => theme.accent,
    LogLevel::Success => theme.success,
    LogLevel::Warn => theme.warning,
    LogLevel::Error => theme.danger,
  }
}

/// `今天 · 01-01` / `昨天 · 12-31` / `12-31` for a UTC+8 day number.
fn log_day_label(day: i64, today: i64, locale: Locale) -> String {
  let (month, d) = crate::workbench::civil_month_day(day);
  let md = format!("{month:02}-{d:02}");
  if day == today {
    format!("{} · {md}", t(locale, "log_day_today"))
  } else if day + 1 == today {
    format!("{} · {md}", t(locale, "log_day_yesterday"))
  } else {
    md
  }
}

/// Escape one CSV cell for clipboard export.
fn csv_cell(cell: &str) -> String {
  if cell.contains(',') || cell.contains('"') || cell.contains('\n') || cell.contains('\r') {
    format!("\"{}\"", cell.replace('"', "\"\""))
  } else {
    cell.to_string()
  }
}

/// Serialize the result table as CSV (used when `execution.output` is empty).
pub fn table_to_csv(headers: &[String], rows: &[Vec<String>]) -> String {
  let mut lines = Vec::with_capacity(rows.len() + 1);
  if !headers.is_empty() {
    lines.push(headers.iter().map(|cell| csv_cell(cell)).collect::<Vec<_>>().join(","));
  }
  for row in rows {
    lines.push(row.iter().map(|cell| csv_cell(cell)).collect::<Vec<_>>().join(","));
  }
  lines.join("\n")
}

/// Serialize the result table as a pipe table Markdown block.
pub fn table_to_markdown(headers: &[String], rows: &[Vec<String>]) -> String {
  if headers.is_empty() {
    return String::new();
  }
  let escape = |cell: &str| cell.replace('|', "\\|").replace('\n', "<br>");
  let mut lines = Vec::new();
  lines.push(format!(
    "| {} |",
    headers.iter().map(|cell| escape(cell)).collect::<Vec<_>>().join(" | ")
  ));
  lines.push(format!(
    "| {} |",
    headers.iter().map(|_| "---").collect::<Vec<_>>().join(" | ")
  ));
  for row in rows {
    let cells: Vec<String> = (0..headers.len())
      .map(|index| escape(row.get(index).map(String::as_str).unwrap_or("")))
      .collect();
    lines.push(format!("| {} |", cells.join(" | ")));
  }
  lines.join("\n")
}

/// Destructive-tinted inline card for failed runs / parse errors (React
/// ResultsPanel error card: `border-destructive/30 bg-destructive/5`).
fn result_error_card(ui: &mut Ui<'_>, title: &str, message: &str, locale: Locale) {
  let theme = ui.theme();
  ui.column().w_fill().gap(8.0).children(|ui| {
    ui.container(
      Style::column()
        .w_fill()
        .p(12.0)
        .gap(6.0)
        .rounded(8.0)
        .bg(theme.danger.alpha(0.07))
        .border(1.0, theme.danger.alpha(0.32)),
    )
    .children(|ui| {
      ui.text(title)
        .text_size(12.5)
        .font_medium()
        .text_color(theme.danger);
      ui.text(message)
        .text_size(12.0)
        .text_color(theme.foreground);
      ui.row().gap(6.0).items_center().children(|ui| {
        ui.text(t(locale, "result_error_hint"))
          .text_size(11.0)
          .text_color(theme.muted_foreground);
      });
    });
  });
}

/// React `ResultMeta`, rendered in the dock's tab row: branch badge, numbered
/// step chain (`01 › 02 › 03`), `rows x cols` meta and the copy-format menu.
fn render_result_meta(ui: &mut Ui<'_>, tab: &crate::workbench::TabState, locale: Locale) {
  let theme = ui.theme().clone();
  let failed = tab.run_error.is_some()
    || tab
      .result
      .as_ref()
      .is_some_and(|result| !result.execution.success);
  ui.container(Style::row().fill().gap(6.0).items_center()).children(|ui| {
    if let Some(branch) = tab.branches.get(tab.active_branch) {
      let label = t(locale, "branch_tab")
        .replace("{n}", &format!("{:02}", branch.index + 1));
      ui.container(
        Style::row()
          .h(16.0)
          .px(4.0)
          .rounded(3.0)
          .items_center()
          .bg(theme.accent.alpha(0.10)),
      )
      .children(|ui| {
        ui.text(label)
          .mono()
          .text_size(9.5)
          .text_color(theme.accent);
      });
    }
    let labels: Vec<String> = tab
      .branches
      .get(tab.active_branch)
      .map(|branch| branch.labels.clone())
      .filter(|labels| !labels.is_empty())
      .unwrap_or_else(|| {
        tab.flow
          .step_order()
          .into_iter()
          .filter_map(|id| {
            tab.flow
              .nodes
              .iter()
              .find(|node| node.id == id)
              .map(|node| {
                easycsv_core::commands::find_command(&node.command_id)
                  .map(|spec| spec.name.clone())
                  .unwrap_or_else(|| node.command_id.clone())
              })
          })
          .collect()
      });
    for (index, label) in labels.iter().take(6).enumerate() {
      if index > 0 {
        ui.text("›")
          .text_size(10.0)
          .text_color(theme.muted_foreground.alpha(0.60));
      }
      ui.container(Style::row().gap(4.0).items_center()).children(|ui| {
        ui.container(
          Style::row()
            .h(16.0)
            .px(4.0)
            .rounded(3.0)
            .items_center()
            .bg(theme.muted),
        )
        .children(|ui| {
          ui.text(format!("{:02}", index + 1))
            .mono()
            .text_size(9.5)
            .text_color(theme.muted_foreground);
        });
        ui.text(label.clone())
          .text_size(11.5)
          .text_color(theme.foreground);
      });
    }
    ui.spacer();
    let meta = if failed {
      t(locale, "run_state_failed").to_string()
    } else if let Some(table) = tab
      .result
      .as_ref()
      .and_then(|result| result.table.as_ref())
    {
      let key = if table.truncated {
        "result_rows_cols_truncated"
      } else {
        "result_rows_cols"
      };
      let base = t(locale, key)
        .replace("{rows}", &table.total_rows.to_string())
        .replace("{cols}", &table.headers.len().to_string());
      match tab.result.as_ref() {
        Some(result) if result.elapsed_ms > 0 => {
          format!(
            "{base} · {} {:.1}ms",
            t(locale, "elapsed"),
            result.elapsed_ms as f64
          )
        }
        _ => base,
      }
    } else {
      String::new()
    };
    if !meta.is_empty() {
      ui.text(meta)
        .mono()
        .text_size(11.0)
        .text_color(theme.muted_foreground);
    }
    if !failed {
      if let Some(result) = &tab.result {
        if let Some(table) = &result.table {
          let trigger = ui
            .button("")
            .icon(IconName::Copy)
            .small()
            .ghost()
            .icon_only()
            .tooltip(t(locale, "result_copy"))
            .response();
          ui.dropdown_menu(&trigger).children(|ui| {
            if ui.menu_item(t(locale, "copy_csv")).clicked() {
              let content = if result.execution.output.trim().is_empty() {
                table_to_csv(&table.headers, &table.rows)
              } else {
                result.execution.output.clone()
              };
              ui.copy_text(content);
            }
            if ui.menu_item(t(locale, "copy_markdown")).clicked() {
              ui.copy_text(table_to_markdown(&table.headers, &table.rows));
            }
          });
        }
      }
    }
  });
}

fn render_result(
  ui: &mut Ui<'_>,
  tab: &mut crate::workbench::TabState,
  locale: Locale,
) {
  if let Some(error) = &tab.run_error {
    result_error_card(
      ui,
      &format!("{}:", t(locale, "run_failed")),
      error,
      locale,
    );
    return;
  }
  if let Some(result) = &tab.result {
    if !result.execution.success {
      result_error_card(
        ui,
        &format!("{}:", t(locale, "run_failed")),
        &result.execution.error,
        locale,
      );
    } else if let Some(table) = &result.table {
      render_table(ui, &table.headers, &table.rows, locale);
    } else if let Some(error) = &result.parse_error {
      result_error_card(
        ui,
        &format!("{}:", t(locale, "parse_failed")),
        error,
        locale,
      );
    }
  } else if tab.file.is_none() {
    ui.text(t(locale, "no_file")).muted();
  } else {
    ui.text(t(locale, "result_empty")).text_sm().muted();
  }
}

fn format_elapsed_ms(ms: u64) -> String {
  if ms == 0 {
    return "—".to_string();
  }
  if ms < 1000 {
    format!("{ms} ms")
  } else {
    format!("{:.1} s", ms as f64 / 1000.0)
  }
}

/// React `RunPanel` + `RunRow` (design 086 · A2): the selected branches of the
/// current run as 34px timeline rows, plus a footer for "run remaining" or
/// cancel. The execution-history table moved out to the standalone dialog
/// opened from the log header's History button.
fn render_run_panel(
  ui: &mut Ui<'_>,
  tab: &mut crate::workbench::TabState,
  locale: Locale,
  active_running: bool,
  actions: &mut DockActions,
) {
  let theme = ui.theme().clone();
  let plan_total = tab.flow.branches().len();
  let selected_indexes: Vec<usize> = tab.branches.iter().map(|branch| branch.index).collect();
  let unselected: Vec<usize> = (0..plan_total)
    .filter(|index| !selected_indexes.contains(index))
    .collect();
  let running = tab
    .branches
    .iter()
    .any(|branch| branch.status == BranchStatus::Running);

  ui.scroll().w_fill().h_fill().gap(0.0).children(|ui| {
    for branch in tab.branches.iter() {
      let (status_label, dot_color, pending) = match branch.status {
        BranchStatus::Running => (t(locale, "run_state_running"), theme.accent, false),
        BranchStatus::Done => (t(locale, "run_state_done"), theme.success, false),
        BranchStatus::Failed => (t(locale, "run_state_failed"), theme.danger, false),
        BranchStatus::Cancelled => (
          t(locale, "branch_state_cancelled"),
          theme.muted_foreground.alpha(0.40),
          false,
        ),
        BranchStatus::Queued => (
          t(locale, "branch_state_pending"),
          theme.muted_foreground.alpha(0.40),
          true,
        ),
      };
      let mut row_style = Style::row().w_fill().h(34.0).px(2.0).items_center();
      if branch.status == BranchStatus::Failed {
        row_style = row_style.bg(theme.danger.alpha(0.05));
      }
      ui.container(row_style).children(|ui| {
        ui.container(Style::row().w(34.0).items_center()).children(|ui| {
          ui.text(format!("{:02}", branch.index + 1))
            .mono()
            .text_size(9.5)
            .text_color(theme.muted_foreground);
        });
        ui.container(Style::row().fill().gap(6.0).items_center()).children(|ui| {
          for (index, label) in branch.labels.iter().enumerate() {
            if index > 0 {
              ui.text("›")
                .text_size(9.0)
                .text_color(theme.muted_foreground.alpha(0.60));
            }
            ui.text(label.clone())
              .text_size(11.5)
              .text_color(theme.foreground);
          }
        });
        ui.container(Style::row().w(84.0).gap(6.0).items_center()).children(|ui| {
          if pending {
            ui.container(
              Style::row()
                .w(6.0)
                .h(6.0)
                .rounded(3.0)
                .border(1.0, theme.muted_foreground.alpha(0.40)),
            )
            .children(|_| {});
          } else {
            ui.container(Style::row().w(6.0).h(6.0).rounded(3.0).bg(dot_color))
              .children(|_| {});
          }
          ui.text(status_label)
            .text_size(10.5)
            .text_color(theme.muted_foreground);
        });
        ui.container(Style::row().w(112.0).items_center()).children(|ui| {
          let detail = branch.error.as_deref().unwrap_or("—");
          ui.text(one_line(detail))
            .text_size(9.5)
            .text_color(theme.muted_foreground);
        });
        ui.container(Style::row().w(58.0).justify_end().items_center()).children(|ui| {
          ui.text(format_elapsed_ms(branch.elapsed_ms))
            .mono()
            .text_size(10.0)
            .text_color(theme.muted_foreground);
        });
        ui.container(Style::row().w(96.0).gap(10.0).justify_end().items_center()).children(|ui| {
          if branch.status != BranchStatus::Running && branch.result.is_some()
            && ui.button(t(locale, "dock_result")).small().ghost().clicked()
          {
            actions.open_branch_result = Some(branch.index);
          }
          if !running
            && matches!(
              branch.status,
              BranchStatus::Done | BranchStatus::Failed | BranchStatus::Cancelled
            )
            && ui
              .button(t(locale, "run_rerun_branch"))
              .small()
              .ghost()
              .clicked()
          {
            actions.rerun_branch = Some(branch.index);
          }
        });
      });
      ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.40)))
        .children(|_| {});
    }
  });

  if !unselected.is_empty() || (running && active_running) {
    ui.container(
      Style::row()
        .w_fill()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .bg(theme.muted.alpha(0.30)),
    )
    .children(|ui| {
      if !unselected.is_empty() {
        ui.text(
          t(locale, "run_unselected_hint")
            .replace("{count}", &unselected.len().to_string()),
        )
        .text_size(10.5)
        .text_color(theme.muted_foreground);
        ui.spacer();
        if ui
          .button(t(locale, "run_remaining"))
          .small()
          .ghost()
          .disabled(running || active_running)
          .clicked()
        {
          actions.run_remaining = true;
        }
      } else if running && active_running {
        ui.spacer();
        if ui
          .button(t(locale, "run_cancel"))
          .small()
          .ghost()
          .clicked()
        {
          actions.cancel_run = true;
        }
      }
    });
  }
}

#[derive(Default)]
pub struct SimpleActions {
  /// Open `SimpleExportDialog` (the "Run & export" action always confirms the
  /// format / delimiter / path first, matching v0.8.10).
  pub open_export: bool,
  pub open_expression: Option<NodeId>,
  pub open_file: bool,
}

/// Simple mode (design 089 / `SimpleWorkspace`): warm canvas desk, 40px file
/// header, left preview card + footer meta, right linear step card (46% width,
/// timeline rows, suggestions when empty, add-step footer), and the bottom
/// 52px action bar holding the status readout + Run & Export button.
pub fn render_simple(
  ui: &mut Ui<'_>,
  wb: &mut Workbench,
  tab_idx: usize,
  locale: Locale,
  running: bool,
  actions: &mut SimpleActions,
) -> bool {
  if tab_idx >= wb.tabs.len() {
    return false;
  }
  let mut edits: Vec<(NodeId, String)> = Vec::new();
  let mut remove_id: Option<NodeId> = None;
  let mut add_step = false;
  let theme = ui.theme().clone();
  let dark = crate::theme::is_dark(&theme);
  let canvas = crate::theme::canvas(&theme);
  let filter_count = wb.tabs[tab_idx].flow.simple_steps().len();

  let mut menu_trigger: Option<SimpleColumnMenu> = None;
  let mut menu_action: Option<(&'static str, usize)> = None;
  ui.stack().w_fill().fill().children(|ui| {
    let ((), root_resp) = ui
      .container(Style::column().w_fill().fill().bg(canvas).gap(6.0))
      .children_with_response(|ui| {
      ui.container(
        Style::column()
          .w_fill()
          .fill()
          .px(12.0)
          // React SimpleWorkspace leaves room for the floating tab strip
          // (title bar 36 + tab strip 36 + 6px breathing room = 78 from window
          // top; the native workspace already starts below the 36px title bar).
          .pt(42.0)
          .gap(0.0),
      )
      .children(|ui| {
        let tab = &mut wb.tabs[tab_idx];
        let Some(file) = &tab.file else {
          return;
        };
        let csv = &file.data;
        let file_name = {
          let path = std::path::Path::new(&file.path);
          path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| file.path.clone())
        };

        // 40px file header (rounded top, part of the sheet).
        ui.container(
          Style::row()
            .w_fill()
            .h(40.0)
            .px(16.0)
            .gap(12.0)
            .items_center()
            .rounded(12.0)
            .bg(theme.surface)
            .border(1.0, theme.border),
        )
        .children(|ui| {
          ui.text(file_name)
            .font_medium()
            .text_size(13.0)
            .text_color(theme.foreground);
          ui.spacer();
          let ((), change_resp) = ui
            .container(Style::row().h(24.0).px(6.0).items_center().rounded(4.0))
            .hover(|s| s.bg(theme.muted.alpha(0.60)))
            .children_with_response(|ui| {
              ui.text(t(locale, "simple_change_file"))
                .text_size(11.0)
                .text_color(theme.muted_foreground);
            });
          if change_resp.clicked() {
            actions.open_file = true;
          }
        });

        // Two cards: preview (flex-1) and steps (min 420 / max 600, 46%).
        ui.row()
          .w_fill()
          .fill()
          .gap(4.0)
          .items_stretch()
          .children(|ui| {
            // ---- Left: data preview card ----
            ui.container(
              Style::column()
                .fill()
                .rounded(12.0)
                .bg(theme.surface)
                .border(1.0, theme.border),
            )
            .overflow_hidden()
            .children(|ui| {
              ui.container(Style::column().w_fill().fill().p(4.0)).children(|ui| {
                if let Some(trigger) =
                  render_simple_preview_table(ui, &theme, &csv.headers, &csv.rows, locale)
                {
                  menu_trigger = Some(trigger);
                }
              });
              ui.container(
                Style::row()
                  .w_fill()
                  .h(1.0)
                  .bg(theme.foreground.alpha(0.06)),
              )
              .children(|_| {});
              ui.container(
                Style::row()
                  .w_fill()
                  .h(36.0)
                  .px(20.0)
                  .gap(8.0)
                  .items_center(),
              )
              .children(|ui| {
                ui.text(t(locale, "simple_data_preview"))
                  .font_medium()
                  .text_size(11.0)
                  .text_color(theme.foreground.alpha(0.70));
                ui.container(Style::row().w(1.0).h(10.0).bg(theme.border))
                  .children(|_| {});
                let columns_text = match locale {
                  Locale::Zh => format!("{} 列", csv.columns),
                  Locale::En => format!("{} cols", csv.columns),
                };
                ui.text(columns_text)
                  .mono()
                  .tabular_nums(true)
                  .text_size(10.0)
                  .text_color(theme.muted_foreground);
                ui.container(Style::row().w(1.0).h(10.0).bg(theme.border))
                  .children(|_| {});
                let shown = csv.rows.len().min(50);
                let rows_text = match locale {
                  Locale::Zh => {
                    format!("预览 {shown} 行 · 共 {} 行", csv.rows.len())
                  }
                  Locale::En => {
                    format!("Preview {shown} rows · {} total", csv.rows.len())
                  }
                };
                ui.text(rows_text)
                  .text_size(10.0)
                  .text_color(theme.muted_foreground);
              });
            });

            // ---- Right: linear steps card ----
            ui.container(
              Style::column()
                .w(480.0)
                .h_fill()
                .rounded(12.0)
                .bg(theme.surface)
                .border(1.0, theme.border),
            )
            .overflow_hidden()
            .children(|ui| {
              ui.container(Style::column().w_fill().fill()).children(|ui| {
                let steps = tab.flow.simple_steps();
                if steps.is_empty() {
                  ui.container(
                    Style::column()
                      .w_fill()
                      .fill()
                      .justify_center()
                      .px(24.0)
                      .gap(6.0),
                  )
                  .children(|ui| {
                    ui.text(t(locale, "simple_empty_title"))
                      .font_medium()
                      .text_size(15.0)
                      .line_height(22.0)
                      .text_color(theme.foreground);
                    ui.container(
                      Style::row()
                        .w_fill()
                        .h(1.0)
                        .bg(theme.foreground.alpha(0.06)),
                    )
                    .children(|_| {});
                    for (label_key, eg_key) in [
                      ("simple_suggest_search", "simple_suggest_search_eg"),
                      ("simple_suggest_sort", "simple_suggest_sort_eg"),
                      ("simple_suggest_pivot", "simple_suggest_pivot_eg"),
                    ] {
                      ui.container(
                        Style::column()
                          .w_fill()
                          .py(4.0)
                          .gap(2.0),
                      )
                      .children(|ui| {
                        ui.text(t(locale, label_key))
                          .font_medium()
                          .text_size(12.5)
                          .text_color(theme.foreground);
                        ui.text(t(locale, eg_key))
                          .text_size(11.0)
                          .text_color(theme.muted_foreground);
                      });
                    }
                  });
                } else {
                  ui.scroll()
                    .w_fill()
                    .h_fill()
                    .p(12.0)
                    .gap(8.0)
                    .children(|ui| {
                      for (index, step_id) in steps.iter().enumerate() {
                        let Some(node) = tab.flow.nodes.iter().find(|node| node.id == *step_id).cloned() else {
                          continue;
                        };
                        ui.container(
                          Style::row()
                            .w_fill()
                            .gap(8.0)
                            .items_start()
                            .py(4.0),
                        )
                        .children(|ui| {
                          // Step index (timeline marker).
                          ui.container(
                            Style::row()
                              .w(22.0)
                              .pt(18.0)
                              .justify_center(),
                          )
                          .children(|ui| {
                            ui.text(format!("{:02}", index + 1))
                              .mono()
                              .tabular_nums(true)
                              .text_size(10.5)
                              .text_color(theme.muted_foreground);
                          });
                          ui.container(Style::column().w_fill().gap(4.0)).children(|ui| {
                            if node.kind == NodeKind::Filter {
                              ui.text(t(locale, "simple_op_search"))
                                .font_medium()
                                .text_size(10.5)
                                .text_color(theme.muted_foreground);
                              let mut value = node.expression.clone();
                              let highlights = crate::expression::highlight_ranges(&value, &theme);
                              let mut input = ui
                                .text_input(&mut value)
                                .placeholder(t(locale, "filter_placeholder"))
                                .w_fill()
                                .disabled(running);
                              for (range, color) in highlights {
                                input = input.highlight(range, color);
                              }
                              let resp = input.response();
                              if resp.changed() && &value != &node.expression {
                                edits.push((node.id, value));
                              }
                              if resp.submitted() {
                                actions.open_export = true;
                              }
                              ui.row().gap(4.0).items_center().children(|ui| {
                                if ui
                                  .button("ƒx")
                                  .small()
                                  .ghost()
                                  .disabled(running)
                                  .clicked()
                                {
                                  actions.open_expression = Some(node.id);
                                }
                                ui.spacer();
                                if ui
                                  .button(t(locale, "simple_remove"))
                                  .small()
                                  .ghost()
                                  .disabled(running)
                                  .clicked()
                                {
                                  remove_id = Some(node.id);
                                }
                              });
                            } else {
                              ui.text(tr(locale, "表格操作", "Table action"))
                                .font_medium()
                                .text_size(10.5)
                                .text_color(theme.muted_foreground);
                              ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                                ui.text(node.display_title())
                                  .font_medium()
                                  .text_size(13.0)
                                  .text_color(theme.foreground);
                                ui.spacer();
                                if ui
                                  .button(t(locale, "simple_remove"))
                                  .small()
                                  .ghost()
                                  .disabled(running)
                                  .clicked()
                                {
                                  remove_id = Some(node.id);
                                }
                              });
                              let mut parts: Vec<String> = Vec::new();
                              for (name, value) in &node.params {
                                if value.is_empty() {
                                  continue;
                                }
                                if value == "true" {
                                  parts.push(format!("--{name}"));
                                } else {
                                  parts.push(format!("{name}={}", one_line(value)));
                                }
                              }
                              if !parts.is_empty() {
                                ui.text(parts.join(" · "))
                                  .text_size(11.0)
                                  .text_color(theme.muted_foreground);
                              }
                            }
                          });
                        });
                      }
                    });
                }
              });
              // Steps footer: order hint + "+ 添加步骤".
              ui.container(
                Style::row()
                  .w_fill()
                  .h(36.0)
                  .px(16.0)
                  .gap(8.0)
                  .items_center()
                  .border(1.0, theme.foreground.alpha(0.06)),
              )
              .children(|ui| {
                ui.text(t(locale, "simple_footer_order"))
                  .text_size(10.0)
                  .text_color(theme.muted_foreground);
                ui.spacer();
                let ((), add_resp) = ui
                  .container(
                    Style::row()
                      .h(26.0)
                      .px(8.0)
                      .gap(4.0)
                      .items_center()
                      .rounded(5.0),
                  )
                  .hover(|s| {
                    if running {
                      s
                    } else {
                      s.bg(theme.muted.alpha(0.60))
                    }
                  })
                  .children_with_response(|ui| {
                    ui.icon(IconName::Plus)
                      .size(12.0)
                      .text_color(if running {
                        theme.muted_foreground.alpha(0.45)
                      } else {
                        theme.muted_foreground
                      });
                    ui.text(t(locale, "simple_add_step"))
                      .text_size(11.0)
                      .font_medium()
                      .text_color(if running {
                        theme.muted_foreground.alpha(0.45)
                      } else {
                        theme.foreground.alpha(0.70)
                      });
                  });
                if !running && add_resp.clicked() {
                  add_step = true;
                }
              });
            });
          });
      });

      // Bottom action bar (outside the cards, 52px, rounded-xl).
      ui.container(Style::row().w_fill().px(12.0).pb(12.0)).children(|ui| {
        let tab = &wb.tabs[tab_idx];
        ui.container(
          Style::row()
            .w_fill()
            .h(52.0)
            .pl(16.0)
            .pr(10.0)
            .gap(12.0)
            .items_center()
            .rounded(12.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(
              if dark { 0.0 } else { 2.0 },
              if dark { 0.0 } else { 1.0 },
              theme.foreground.alpha(0.06),
            ),
        )
        .children(|ui| {
          if running {
            let _ = ui.spinner();
            let elapsed = tab
              .run
              .as_ref()
              .map(|run| run.started_at.elapsed().as_secs_f32())
              .unwrap_or(0.0);
            ui.text(format!(
              "{} · {} {} · {:.1}s",
              t(locale, "simple_running"),
              filter_count,
              t(locale, "simple_step_unit"),
              elapsed
            ))
            .text_size(11.0)
            .text_color(theme.foreground.alpha(0.80));
          } else {
            let (status_text, is_error) = if let Some(error) = &tab.run_error {
              (
                format!("{}: {}", t(locale, "run_failed"), one_line(error)),
                true,
              )
            } else if let Some(result) = &tab.result {
              if !result.execution.success {
                (
                  format!(
                    "{}: {}",
                    t(locale, "run_failed"),
                    one_line(&result.execution.error)
                  ),
                  true,
                )
              } else {
                (tab.status.clone(), false)
              }
            } else {
              (tab.status.clone(), false)
            };
            if !status_text.is_empty() {
              ui.container(
                Style::row()
                  .w(6.0)
                  .h(6.0)
                  .rounded(3.0)
                  .bg(if is_error {
                    theme.danger
                  } else {
                    theme.success
                  }),
              )
              .children(|_| {});
              ui.text(one_line(&status_text))
                .text_size(11.0)
                .text_color(if is_error {
                  theme.danger
                } else {
                  theme.foreground.alpha(0.80)
                });
            }
          }
          ui.spacer();
          if ui
            .button(t(locale, "simple_run_export"))
            .primary()
            .loading(running)
            .disabled(running || filter_count == 0)
            .clicked()
          {
            actions.open_export = true;
          }
        });
      });
    });
    let root_rect = root_resp.rect();
    if let Some(trigger) = menu_trigger {
      wb.simple_column_menu = Some(trigger);
    }
    if let Some(menu) = wb.simple_column_menu {
      let header_len = wb.tabs[tab_idx]
        .file
        .as_ref()
        .map(|file| file.data.headers.len())
        .unwrap_or(0);
      if menu.col >= header_len {
        wb.simple_column_menu = None;
      } else {
        let menu_w = 208.0;
        let menu_h = 24.0 + 8.0 * 26.0 + 3.0 * 7.0 + 8.0;
        let mx = (menu.x - root_rect.x).clamp(4.0, (root_rect.w - menu_w - 4.0).max(4.0));
        let my = (menu.y - root_rect.y).clamp(4.0, (root_rect.h - menu_h - 4.0).max(4.0));
        ui.container(
          Style::column()
            .absolute()
            .left(mx)
            .top(my)
            .w(menu_w)
            .p(4.0)
            .gap(0.0)
            .rounded(8.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(18.0, 8.0, theme.foreground.alpha(0.18)),
        )
        .children(|ui| {
          ui.container(
            Style::row()
              .w_fill()
              .h(24.0)
              .px(8.0)
              .items_center(),
          )
          .children(|ui| {
            ui.text(tr(locale, "快捷操作", "Quick actions"))
              .font_medium()
              .text_size(11.0)
              .text_color(theme.muted_foreground);
          });
          for (kind, label) in [
            ("empty", tr(locale, "仅保留空值", "Keep empty rows")),
            ("non-empty", tr(locale, "排除空值", "Exclude empty rows")),
            ("blank", tr(locale, "向下填充空值", "Fill blanks down")),
          ] {
            if simple_menu_item(ui, &theme, label) {
              menu_action = Some((kind, menu.col));
            }
          }
          simple_menu_sep(ui, &theme);
          if simple_menu_item(ui, &theme, tr(locale, "按此列去重", "Deduplicate by column")) {
            menu_action = Some(("dedup", menu.col));
          }
          simple_menu_sep(ui, &theme);
          for (kind, label) in [
            ("copy-name", tr(locale, "复制列名", "Copy column name")),
            ("copy-column", tr(locale, "复制该列数据", "Copy column values")),
          ] {
            if simple_menu_item(ui, &theme, label) {
              menu_action = Some((kind, menu.col));
            }
          }
          simple_menu_sep(ui, &theme);
          for (kind, label) in [
            ("drop", tr(locale, "删除此列", "Delete column")),
            ("keep", tr(locale, "仅保留此列", "Keep only this column")),
          ] {
            if simple_menu_item(ui, &theme, label) {
              menu_action = Some((kind, menu.col));
            }
          }
        });
        if menu_action.is_none() && ui.input().pressed {
          if let Some((px, py)) = ui.input().pointer {
            let inside = px >= root_rect.x + mx
              && px <= root_rect.x + mx + menu_w
              && py >= root_rect.y + my
              && py <= root_rect.y + my + menu_h;
            if !inside {
              wb.simple_column_menu = None;
            }
          }
        }
        if ui.input().keys.contains(&Key::Escape) {
          wb.simple_column_menu = None;
        }
      }
    }
  });

  if let Some((kind, col)) = menu_action {
    wb.simple_column_menu = None;
    let (header, values) = {
      let data = wb.tabs[tab_idx].file.as_ref().map(|file| &file.data);
      let header = data
        .and_then(|data| data.headers.get(col))
        .cloned()
        .unwrap_or_default();
      let values = data
        .map(|data| {
          data
            .rows
            .iter()
            .filter_map(|row| row.get(col).cloned())
            .collect::<Vec<_>>()
        })
        .unwrap_or_default();
      (header, values)
    };
    if kind == "copy-name" {
      ui.copy_text(header);
    } else if kind == "copy-column" {
      ui.copy_text(values.join("\n"));
    } else if !header.is_empty() {
      let flow = &mut wb.tabs[tab_idx].flow;
      match kind {
        "empty" => {
          let label = format!("{} · {header}", tr(locale, "仅保留空值", "Keep empty rows"));
          flow.add_simple_command(
            "search",
            &[("select", header.clone()), ("empty", "true".to_string())],
            &label,
          );
        }
        "non-empty" => {
          let label = format!("{} · {header}", tr(locale, "排除空值", "Exclude empty rows"));
          flow.add_simple_command(
            "search",
            &[
              ("select", header.clone()),
              ("non-empty", "true".to_string()),
            ],
            &label,
          );
        }
        "blank" => {
          let label = format!("{} · {header}", tr(locale, "向下填充空值", "Fill blanks down"));
          flow.add_simple_command("blank", &[("select", header.clone())], &label);
        }
        "dedup" => {
          let label = format!("{} · {header}", tr(locale, "按此列去重", "Deduplicate by column"));
          flow.add_simple_command("dedup", &[("select", header.clone())], &label);
        }
        "drop" => {
          let label = format!("{} · {header}", tr(locale, "删除此列", "Delete column"));
          flow.add_simple_command("drop", &[("selection", header.clone())], &label);
        }
        "keep" => {
          let label = format!("{} · {header}", tr(locale, "仅保留此列", "Keep only this column"));
          flow.add_simple_command("select", &[("selection", header.clone())], &label);
        }
        _ => {}
      }
    }
  }

  let tab = &mut wb.tabs[tab_idx];
  for (id, value) in edits {
    tab.flow.set_filter_expression(id, value);
  }
  if let Some(id) = remove_id {
    tab.flow.remove_simple_step(id);
  }
  if add_step {
    tab.flow.add_simple_filter();
  }
  tab.flow.take_changed()
}

fn truncate_cell(text: &str, max_chars: usize) -> String {
  if text.chars().count() <= max_chars {
    text.to_string()
  } else {
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
  }
}

/// Simple-mode ledger preview table (`SimpleTable`): `#` gutter + header cells,
/// 34px rows, hairline separators, numeric right alignment, empty cells as a
/// short hairline. The header cells are hit-tested for right-click so the
/// caller can open the column quick-action menu.
fn render_simple_preview_table(
  ui: &mut Ui<'_>,
  theme: &Theme,
  headers: &[String],
  rows: &[Vec<String>],
  locale: Locale,
) -> Option<SimpleColumnMenu> {
  let mut menu = None;
  if headers.is_empty() {
    ui.container(
      Style::row()
        .w_fill()
        .h_fill()
        .items_center()
        .justify_center(),
    )
    .children(|ui| {
      ui.text(tr(locale, "暂无数据", "No data"))
        .text_size(11.5)
        .text_color(theme.muted_foreground);
    });
    return None;
  }
  let numeric: Vec<bool> = headers
    .iter()
    .enumerate()
    .map(|(column, _)| {
      let mut any = false;
      for row in rows.iter().take(200) {
        let value = row.get(column).map(|cell| cell.trim()).unwrap_or("");
        if value.is_empty() {
          continue;
        }
        if value.parse::<f64>().is_err() {
          return false;
        }
        any = true;
      }
      any
    })
    .collect();
  let window = ui.window_size();
  let available = (window.0 - 24.0 - 480.0 - 4.0 - 8.0).max(240.0);
  let gutter = 38.0;
  let col_w = ((available - gutter) / headers.len() as f32).max(84.0);
  let max_chars = ((col_w - 16.0) / 7.5).max(5.0) as usize;

  ui.container(Style::row().w_fill().h(32.0).items_center()).children(|ui| {
    ui.container(
      Style::row()
        .w(gutter)
        .h(32.0)
        .px(8.0)
        .justify_end()
        .items_center(),
    )
    .children(|ui| {
      ui.text("#")
        .mono()
        .text_size(9.5)
        .text_color(theme.muted_foreground.alpha(0.60));
    });
    for (index, header) in headers.iter().enumerate() {
      let is_numeric = numeric.get(index).copied().unwrap_or(false);
      let mut header_style = Style::row()
        .w(col_w)
        .h(32.0)
        .px(10.0)
        .items_center()
        .bg(theme.surface);
      if is_numeric {
        header_style = header_style.justify_end();
      }
      let ((), resp) = ui
        .container(header_style)
        .children_with_response(|ui| {
          ui.text(truncate_cell(header, max_chars))
            .font_medium()
            .text_size(10.5)
            .text_color(theme.muted_foreground);
        });
      if ui.input().secondary {
        if let Some((px, py)) = ui.input().pointer {
          let rect = resp.rect();
          if px >= rect.x && px <= rect.x + rect.w && py >= rect.y && py <= rect.y + rect.h
          {
            menu = Some(SimpleColumnMenu {
              col: index,
              x: px,
              y: py,
            });
          }
        }
      }
    }
  });
  ui.container(
    Style::row()
      .w_fill()
      .h(1.0)
      .bg(theme.border.alpha(0.55)),
  )
  .children(|_| {});
  ui.scroll().w_fill().fill().children(|ui| {
    for (row_index, row) in rows.iter().take(16).enumerate() {
      ui.container(Style::row().w_fill().h(34.0).items_center()).children(|ui| {
        ui.container(
          Style::row()
            .w(gutter)
            .h(34.0)
            .px(8.0)
            .justify_end()
            .items_center(),
        )
        .children(|ui| {
          ui.text((row_index + 1).to_string())
            .mono()
            .tabular_nums(true)
            .text_size(9.5)
            .text_color(theme.muted_foreground.alpha(0.50));
        });
        for (column, _) in headers.iter().enumerate() {
          let raw = row.get(column).cloned().unwrap_or_default();
          let is_numeric = numeric.get(column).copied().unwrap_or(false);
          let empty = raw.trim().is_empty();
          let mut cell = ui.container(
            Style::row()
              .w(col_w)
              .h(34.0)
              .px(10.0)
              .items_center(),
          );
          if is_numeric {
            cell = cell.justify_end();
          }
          cell.children(|ui| {
            if empty {
              ui.container(
                Style::row()
                  .w(12.0)
                  .h(1.0)
                  .bg(theme.foreground.alpha(0.25)),
              )
              .children(|_| {});
            } else if is_numeric {
              ui.text(truncate_cell(&raw, max_chars + 2))
                .mono()
                .tabular_nums(true)
                .text_size(11.0)
                .text_color(theme.foreground);
            } else {
              ui.text(truncate_cell(&raw, max_chars))
                .text_size(12.0)
                .text_color(theme.foreground);
            }
          });
        }
      });
      ui.container(
        Style::row()
          .w_fill()
          .h(1.0)
          .bg(theme.border.alpha(0.30)),
      )
      .children(|_| {});
    }
  });
  menu
}

fn simple_menu_item(ui: &mut Ui<'_>, theme: &Theme, label: &str) -> bool {
  let ((), resp) = ui
    .container(
      Style::row()
        .w_fill()
        .h(26.0)
        .px(8.0)
        .items_center()
        .rounded(4.0),
    )
    .hover(|s| s.bg(theme.muted.alpha(0.55)))
    .children_with_response(|ui| {
      ui.text(label.to_string())
        .text_size(12.0)
        .text_color(theme.foreground);
    });
  resp.clicked()
}

fn simple_menu_sep(ui: &mut Ui<'_>, theme: &Theme) {
  ui.container(
    Style::row()
      .w_fill()
      .h(1.0)
      .my(3.0)
      .bg(theme.border.alpha(0.60)),
  )
  .children(|_| {});
}

/// `SimpleExportDialog` (v0.8.10): 380px card over a 20% scrim; CSV/XLSX
/// segmented format switch, CSV delimiter select, read-only file name beside
/// the source file, and Cancel / Run & Export actions.
pub fn render_simple_export_dialog(
  ui: &mut Ui<'_>,
  state: &mut SimpleExportDialogState,
  locale: Locale,
) -> SimpleExportDialogResult {
  let theme = ui.theme().clone();
  let window = ui.window_size();
  let panel_w = (window.0 - 32.0).min(380.0).max(300.0);
  let panel_h = (if state.format == "csv" { 344.0_f32 } else { 292.0_f32 })
    .min((window.1 - 16.0).max(280.0));
  let px = ((window.0 - panel_w) / 2.0).max(0.0);
  let py = ((window.1 - panel_h) / 2.0).max(0.0);
  let mut close = false;
  let mut submit = false;

  ui.stack().absolute().inset(0.0).children(|ui| {
    let ((), backdrop) = ui
      .container(
        Style::row()
          .w_fill()
          .h_fill()
          .bg(theme.foreground.alpha(0.20)),
      )
      .children_with_response(|ui| {
        ui.container(
          Style::column()
            .absolute()
            .left(px)
            .top(py)
            .w(panel_w)
            .h(panel_h)
            .rounded(12.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(40.0, 16.0, theme.foreground.alpha(0.22)),
        )
        .children(|ui| {
          ui.column()
            .w_fill()
            .px(20.0)
            .pt(18.0)
            .pb(16.0)
            .gap(12.0)
            .children(|ui| {
              ui.text(t(locale, "simple_run_export"))
                .font_medium()
                .text_size(13.0)
                .text_color(theme.foreground);

              // Format: segmented CSV / Excel (.xlsx).
              ui.column().w_fill().gap(6.0).children(|ui| {
                ui.text(tr(locale, "导出格式", "Export format"))
                  .font_medium()
                  .text_size(10.5)
                  .text_color(theme.muted_foreground);
                ui.container(
                  Style::row()
                    .w_fill()
                    .h(38.0)
                    .p(4.0)
                    .gap(4.0)
                    .rounded(8.0)
                    .bg(theme.foreground.alpha(0.04)),
                )
                .children(|ui| {
                  for (value, label) in [
                    ("csv", "CSV"),
                    ("xlsx", tr(locale, "Excel (.xlsx)", "Excel (.xlsx)")),
                  ] {
                    let active = state.format == value;
                    let ((), resp) = ui
                      .container(
                        Style::row()
                          .w_fill()
                          .h(30.0)
                          .items_center()
                          .justify_center()
                          .rounded(6.0)
                          .bg(if active {
                            theme.surface
                          } else {
                            theme.surface.alpha(0.0)
                          }),
                      )
                      .children_with_response(|ui| {
                        ui.text(label)
                          .font_medium()
                          .text_size(11.5)
                          .text_color(if active {
                            theme.foreground
                          } else {
                            theme.muted_foreground
                          });
                      });
                    if resp.clicked() && !active {
                      state.format = value.to_string();
                      state.path = replace_simple_export_ext(&state.path, value);
                    }
                  }
                });
              });

              if state.format == "csv" {
                ui.column().w_fill().gap(6.0).children(|ui| {
                  ui.text(tr(locale, "分隔符", "Delimiter"))
                    .font_medium()
                    .text_size(10.5)
                    .text_color(theme.muted_foreground);
                  let options = vec![
                    (",".to_string(), tr(locale, "逗号 (,)", "Comma (,)").to_string()),
                    (";".to_string(), tr(locale, "分号 (;)", "Semicolon (;)").to_string()),
                    ("\t".to_string(), tr(locale, "制表符 (Tab)", "Tab").to_string()),
                    ("|".to_string(), tr(locale, "竖线 (|)", "Pipe (|)").to_string()),
                    ("^".to_string(), "^".to_string()),
                  ];
                  ui.select(&mut state.delimiter, &options).w_fill();
                });
              }

              ui.column().w_fill().gap(6.0).children(|ui| {
                ui.text(tr(locale, "保存位置", "Save location"))
                  .font_medium()
                  .text_size(10.5)
                  .text_color(theme.muted_foreground);
                ui.container(
                  Style::row()
                    .w_fill()
                    .h(32.0)
                    .px(10.0)
                    .items_center()
                    .rounded(6.0)
                    .border(1.0, theme.border)
                    .bg(theme.foreground.alpha(0.03)),
                )
                .children(|ui| {
                  ui.text(truncate_cell(&export_file_name(&state.path), 60))
                    .mono()
                    .text_size(11.0)
                    .text_color(theme.foreground.alpha(0.80));
                });
                ui.text(tr(
                  locale,
                  "文件将保存到源文件所在目录",
                  "Saved next to the source file",
                ))
                .text_size(10.0)
                .text_color(theme.muted_foreground);
              });
            });
          ui.container(
            Style::row()
              .w_fill()
              .h(1.0)
              .bg(theme.border.alpha(0.55)),
          )
          .children(|_| {});
          ui.container(
            Style::row()
              .w_fill()
              .h(48.0)
              .px(20.0)
              .gap(8.0)
              .items_center(),
          )
          .children(|ui| {
            ui.spacer();
            if ui.button(t(locale, "cancel")).small().ghost().clicked() {
              close = true;
            }
            if ui
              .button(t(locale, "simple_run_export"))
              .small()
              .primary()
              .clicked()
            {
              submit = true;
            }
          });
        });
      });
    if backdrop.clicked() {
      close = true;
    }
  });

  if ui.input().keys.contains(&Key::Escape) {
    close = true;
  }
  if close {
    return SimpleExportDialogResult::Cancel;
  }
  if submit {
    return SimpleExportDialogResult::Submit {
      format: state.format.clone(),
      delimiter: state.delimiter.clone(),
      path: state.path.clone(),
    };
  }
  SimpleExportDialogResult::None
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn simple_export_path_lands_beside_source_and_switches_extension() {
    let path = build_simple_export_path(
      "C:\\data\\sales.csv",
      "sales.csv",
      "csv",
      "20261228120000",
    );
    assert_eq!(path, "C:\\data\\sales_easycsv_20261228120000.csv");
    assert_eq!(
      replace_simple_export_ext(&path, "xlsx"),
      "C:\\data\\sales_easycsv_20261228120000.xlsx"
    );
    assert_eq!(replace_simple_export_ext(&path, "csv"), path);
    assert_eq!(
      export_file_name(&path),
      "sales_easycsv_20261228120000.csv"
    );
    let unix = build_simple_export_path("/tmp/orders.tsv", "orders.tsv", "xlsx", "42");
    assert_eq!(unix, "/tmp/orders_easycsv_42.xlsx");
  }
}

#[cfg(test)]
mod timeline_tests {
  use super::*;
  use crate::workbench::LogEntry;
  use cpui_test::{Harness, Setup};

  struct LogsOnly {
    wb: Workbench,
  }

  impl cpui::App for LogsOnly {
    fn ui(&mut self, ui: &mut Ui<'_>) {
      let wb = &mut self.wb;
      let mut toggle: Option<String> = None;
      let mut rerun: Option<usize> = None;
      let mut hover_updates: Vec<(String, bool)> = Vec::new();
      render_logs(
        ui,
        &wb.tabs,
        0,
        Locale::Zh,
        &mut wb.log_filter,
        &mut wb.log_scope_all,
        &mut wb.log_search,
        &wb.tabs[0].log_collapsed,
        &wb.tabs[0].log_hover,
        &mut hover_updates,
        &mut toggle,
        &mut rerun,
      );
      for (key, hovered) in hover_updates {
        if hovered {
          wb.tabs[0].log_hover.insert(key, true);
        } else {
          wb.tabs[0].log_hover.remove(&key);
        }
      }
    }
  }

  /// The log drawer draws the timeline rail: a 1px line at x=15 (design 071
  /// prototype `.rail`) running past the group nodes, with the node on top.
  #[test]
  fn log_timeline_rail_line_is_painted() {
    let mut wb = Workbench::new(2);
    let at_ms = 1_700_000_000_000u64;
    wb.tabs[0].logs = vec![
      LogEntry {
        time: "20:00:01".to_string(),
        level: LogLevel::Info,
        tab_name: "示例".to_string(),
        message: "first line".to_string(),
        run_id: Some("run-a".to_string()),
        at_ms,
        day: crate::workbench::day_number_from_ms(at_ms),
      },
      LogEntry {
        time: "20:00:02".to_string(),
        level: LogLevel::Success,
        tab_name: "示例".to_string(),
        message: "second line".to_string(),
        run_id: Some("run-a".to_string()),
        at_ms: at_ms + 1000,
        day: crate::workbench::day_number_from_ms(at_ms + 1000),
      },
    ];
    let mut harness = Harness::with(Setup::new().size(600.0, 300.0), LogsOnly { wb });
    harness.frame();
    let snap = harness.snapshot();
    let w = snap.width as usize;
    let bg = snap.pixels[60 * w + 500];
    // The rail column paints continuously through the whole list (day
    // separator + header + entries ≈ 100px at scale 1).
    let mut painted = 0;
    for y in 4..96 {
      if snap.pixels[y * w + 15] != bg {
        painted += 1;
      }
    }
    assert!(
      painted > 60,
      "timeline rail line should paint column x=15 (painted={painted} of 92)"
    );
    // Content stays clear of the gutter: column x=24 is background.
    let mut content_ink = 0;
    for y in 4..96 {
      if snap.pixels[y * w + 24] != bg {
        content_ink += 1;
      }
    }
    assert!(
      content_ink < 10,
      "gutter beside the line should stay clear (ink={content_ink})"
    );
    // Meta (time · count · success) sits beside the short label "示例",
    // not pushed out by a fixed 220px label width: look for text ink in
    // the x window right after the label on the header row.
    let mut meta_ink = 0;
    for y in 30..56 {
      for x in 80..220 {
        if snap.pixels[y * w + x] != bg {
          meta_ink += 1;
        }
      }
    }
    assert!(
      meta_ink > 20,
      "header meta should start beside the label (meta_ink={meta_ink})"
    );

    // Hover-revealed actions (main: opacity-0 group-hover/head:opacity-100):
    // hidden by default, shown after the pointer enters the header row.
    let ink_in_actions = |snap: &cpui::Snapshot, w: usize| {
      let mut ink = 0;
      for y in 30..54 {
        for x in 470..595 {
          if snap.pixels[y * w + x] != bg {
            ink += 1;
          }
        }
      }
      ink
    };
    let hidden_ink = ink_in_actions(snap, w);
    assert!(
      hidden_ink < 20,
      "copy/re-run actions must stay hidden without hover (ink={hidden_ink})"
    );
    harness.move_to((520.0, 42.0));
    for _ in 0..3 {
      harness.frame();
    }
    let shown_ink = ink_in_actions(harness.snapshot(), w);
    assert!(
      shown_ink > 20,
      "copy/re-run actions should reveal on row hover (ink={shown_ink})"
    );
  }
}
