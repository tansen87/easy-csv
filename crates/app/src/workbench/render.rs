//! M3 workbench UI: result/log/run bottom dock and simple-mode work surface.

use cpui::{Align, CursorIcon, IconName, Style, TableColumn, Ui};

use crate::flow::NodeId;
use crate::i18n::{Locale, t};
use crate::workbench::{
  DockTab, HistoryRecord, LogFilter, LogLevel, OutputSummary, Workbench, one_line,
};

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
          row.text(cell).text_size(12.5);
        }
      }
    });
}

fn log_level_style(_locale: Locale, level: LogLevel) -> &'static str {
  level.label()
}

fn history_status_label(locale: Locale, status: &str) -> &'static str {
  match status {
    "success" => t(locale, "history_status_success"),
    "cancelled" => t(locale, "history_status_cancelled"),
    _ => t(locale, "history_status_error"),
  }
}

#[derive(Default)]
pub struct DockActions {
  pub clear_history: bool,
  /// Export CSV requested from the result tab's header meta.
  pub export_request: bool,
  /// Save the current log text to `data/logs/export-*.log`.
  pub export_logs: bool,
  /// Text captured when `export_logs` was requested.
  pub export_log_text: String,
  /// Open the standalone execution-history dialog (log header "history").
  pub open_history: bool,
  pub open_logs_dir: bool,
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
    history,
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
  let result_count = usize::from(tabs[tab_idx].result.is_some());
  let runs_count = history.len();
  let mut pick_tab: Option<DockTab> = None;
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
        let tabs_def: [(DockTab, &str, usize); 3] = [
          (DockTab::Logs, t(locale, "dock_logs"), logs_count),
          (DockTab::Result, t(locale, "dock_result"), result_count),
          (DockTab::Runs, t(locale, "dock_runs"), runs_count),
        ];
        ui.container(Style::row().gap(2.0).items_center()).children(|ui| {
          for (kind, label, count) in tabs_def {
            let active = dock_kind == kind;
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
                ui.text(format!("{count}"))
                  .mono()
                  .tabular_nums(true)
                  .text_size(9.5)
                  .text_color(theme.muted_foreground);
              });
            if resp.clicked() {
              pick_tab = Some(kind);
            }
          }
        });
        // Active-tab meta slot in the dock header (LogPanel filter controls
        // live here instead of inside the log body).
        if dock_kind == DockTab::Logs {
          let scope_label = if *log_scope_all {
            t(locale, "log_scope_all")
          } else {
            t(locale, "log_scope_current")
          };
          if ui.button(scope_label).small().outline().clicked() {
            *log_scope_all = !*log_scope_all;
          }
          let options = [
            (LogFilter::All, t(locale, "log_level_all")),
            (LogFilter::Info, t(locale, "log_level_info")),
            (LogFilter::Warn, t(locale, "log_level_warn")),
            (LogFilter::Error, t(locale, "log_level_error")),
          ];
          let _ = ui.select(log_filter, &options);
          let _ = ui
            .text_input(log_search)
            .placeholder(t(locale, "log_search_placeholder"))
            .w(150.0);
          let has_logs = !tabs[tab_idx].logs.is_empty();
          if ui
            .button(t(locale, "log_copy"))
            .small()
            .outline()
            .disabled(!has_logs)
            .tooltip(t(locale, "log_copy_tip"))
            .clicked()
          {
            ui.copy_text(&log_copy_text);
          }
          if ui
            .button(t(locale, "log_clear"))
            .small()
            .outline()
            .disabled(!has_logs)
            .tooltip(t(locale, "log_clear_tip"))
            .clicked()
          {
            clear_logs = true;
          }
          if ui
            .button(t(locale, "log_export"))
            .small()
            .outline()
            .disabled(!has_logs)
            .tooltip(t(locale, "log_export_tip"))
            .clicked()
          {
            actions.export_logs = true;
            actions.export_log_text = log_copy_text.clone();
          }
          if ui
            .button(t(locale, "log_history"))
            .small()
            .outline()
            .tooltip(t(locale, "log_history_tip"))
            .clicked()
          {
            actions.open_history = true;
          }
          if ui
            .button("")
            .icon(IconName::FolderOpen)
            .small()
            .ghost()
            .icon_only()
            .tooltip(t(locale, "log_open_dir_tip"))
            .clicked()
          {
            actions.open_logs_dir = true;
          }
        }
        ui.spacer();
        if active_running {
          let _ = ui.spinner();
          ui.text(t(locale, "dock_running_hint"))
            .text_size(11.0)
            .text_color(theme.muted_foreground);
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
            );
          }
          DockTab::Result => {
            let tab = &mut tabs[tab_idx];
            if render_result(ui, tab, locale) {
              actions.export_request = true;
            }
          }
          DockTab::Runs => {
            actions.clear_history = render_runs(ui, history, locale);
          }
        }
      });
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
) {
  let needle = search.trim().to_lowercase();
  let mut rows: Vec<[String; 4]> = Vec::new();
  let mut visit = |tab: &crate::workbench::TabState| {
    for entry in &tab.logs {
      if !level_filter.matches(entry.level) {
        continue;
      }
      if !needle.is_empty() && !entry.message.to_lowercase().contains(&needle) {
        continue;
      }
      rows.push([
        entry.time.clone(),
        log_level_style(locale, entry.level).to_string(),
        entry.tab_name.clone(),
        entry.message.clone(),
      ]);
    }
  };
  if *scope_all {
    for tab in tabs {
      visit(tab);
    }
  } else if let Some(tab) = tabs.get(tab_idx) {
    visit(tab);
  }

  if rows.is_empty() {
    ui.text(t(locale, "log_empty")).text_sm().muted();
    return;
  }
  let columns = vec![
    TableColumn::new(t(locale, "log_col_time")).w(72.0),
    TableColumn::new(t(locale, "log_col_level")).w(56.0),
    TableColumn::new(t(locale, "log_col_tab")).w(116.0),
    TableColumn::new(t(locale, "log_col_message"))
      .w(620.0)
      .resizable(),
  ];
  let theme = ui.theme().clone();
  let error_label = t(locale, "log_level_error");
  let warn_label = t(locale, "log_level_warn");
  let table_resp = ui
    .table(&columns, rows.len())
    .row_height(24.0)
    .h_fill()
    .show(|row, index| {
      if let Some(cells) = rows.get(index) {
        for (column, cell) in cells.iter().enumerate() {
          if column == 1 {
            if cell == error_label {
              row.text(cell).font_medium().text_color(theme.danger);
            } else if cell == warn_label {
              row.text(cell).font_medium().text_color(theme.accent);
            } else {
              row.text(cell).text_color(theme.muted_foreground);
            }
          } else {
            row.text(cell);
          }
        }
      }
    });
  // Double-click (or Enter on a focused table) copies the whole log row as
  // tab-separated text to the clipboard (React LogPanel row copy).
  if let Some(index) = table_resp.activated() {
    if let Some(cells) = rows.get(index) {
      ui.copy_text(cells.join("\t"));
    }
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

fn render_result(
  ui: &mut Ui<'_>,
  tab: &mut crate::workbench::TabState,
  locale: Locale,
) -> bool {
  let mut export_request = false;
  let theme = ui.theme();
  // Branch tabs: only when the latest run executed more than one branch.
  if tab.branches.len() > 1 {
    let labels: Vec<(String, bool, bool)> = tab
      .branches
      .iter()
      .enumerate()
      .map(|(slot, branch)| {
        let glyph = match branch.status {
          crate::workbench::BranchStatus::Done => "✓",
          crate::workbench::BranchStatus::Failed => "✗",
          crate::workbench::BranchStatus::Cancelled => "–",
          _ => "◌",
        };
        let title = t(locale, "branch_tab").replace("{n}", &(branch.index + 1).to_string());
        (
          format!("{glyph} {title}"),
          slot == tab.active_branch,
          branch.status == crate::workbench::BranchStatus::Running,
        )
      })
      .collect();
    let mut chosen = None;
    ui.row().w_fill().gap(4).items_center().children(|ui| {
      for (slot, (label, active, running)) in labels.into_iter().enumerate() {
        let clicked = if active {
          ui.button(label).small().primary().loading(running).clicked()
        } else {
          ui.button(label).small().outline().loading(running).clicked()
        };
        if clicked {
          chosen = Some(slot);
        }
      }
    });
    if let Some(slot) = chosen {
      tab.select_branch(slot);
    }
    ui.separator();
  }
  if let Some(error) = &tab.run_error {
    result_error_card(
      ui,
      &format!("{}:", t(locale, "run_failed")),
      error,
      locale,
    );
    return false;
  }
  // Result meta: numbered step chain (01 › 02 › 03). Prefer the active
  // branch's step labels; fall back to the whole graph's step order.
  let active_chain = tab
    .branches
    .get(tab.active_branch)
    .map(|branch| {
      branch
        .labels
        .iter()
        .take(6)
        .enumerate()
        .map(|(index, label)| format!("{:02} {}", index + 1, label))
        .collect::<Vec<_>>()
        .join(" › ")
    })
    .unwrap_or_default();
  let chain: String = if active_chain.is_empty() {
    tab
      .flow
      .step_order()
      .into_iter()
      .filter_map(|id| {
        tab
          .flow
          .nodes
          .iter()
          .find(|node| node.id == id)
          .map(|node| {
            easycsv_core::commands::find_command(&node.command_id)
              .map(|spec| spec.name.clone())
              .unwrap_or_else(|| node.command_id.clone())
          })
      })
      .take(6)
      .enumerate()
      .map(|(index, name)| format!("{:02} {}", index + 1, name))
      .collect::<Vec<_>>()
      .join(" › ")
  } else {
    active_chain
  };
  if tab.show_result {
    if let Some(result) = &tab.result {
      if !result.execution.success {
        result_error_card(
          ui,
          &format!("{}:", t(locale, "run_failed")),
          &result.execution.error,
          locale,
        );
      } else if let Some(table) = &result.table {
        let meta = format!(
          "{} × {} · {} {}",
          table.total_rows,
          table.headers.len(),
          t(locale, "elapsed"),
          format!("{:.1}ms", result.elapsed_ms as f64)
        );
        if !chain.is_empty() {
          ui.text(chain.clone())
            .mono()
            .text_size(10.5)
            .text_color(theme.muted_foreground);
        }
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          ui.badge(format_args!(
            "{} {}",
            table.total_rows,
            t(locale, "result_rows")
          ))
          .primary();
          ui.text(meta.clone()).text_sm().muted();
          if table.truncated {
            ui.text(t(locale, "result_truncated")).text_sm().muted();
          }
          ui.spacer();
          let copy_label = format!("{} ▾", t(locale, "result_copy"));
          let copy_btn = ui.button(copy_label).small().outline().response();
          ui.dropdown_menu(&copy_btn).children(|ui| {
            if ui.menu_item("CSV").clicked() {
              let content = if result.execution.output.trim().is_empty() {
                table_to_csv(&table.headers, &table.rows)
              } else {
                result.execution.output.clone()
              };
              ui.copy_text(content);
            }
            if ui.menu_item("Markdown").clicked() {
              ui.copy_text(table_to_markdown(&table.headers, &table.rows));
            }
          });
          if !result.execution.output.is_empty()
            && ui
              .button(t(locale, "export_csv"))
              .small()
              .outline()
              .loading(tab.exporting)
              .clicked()
          {
            export_request = true;
          }
          if ui
            .button(t(locale, "view_source"))
            .small()
            .outline()
            .clicked()
          {
            tab.show_result = false;
          }
        });
        render_table(ui, &table.headers, &table.rows, locale);
      } else if let Some(error) = &result.parse_error {
        result_error_card(
          ui,
          &format!("{}:", t(locale, "parse_failed")),
          error,
          locale,
        );
      }
    }
  } else if let Some(file) = &tab.file {
    ui.row().gap(10).items_center().children(|ui| {
      ui.text(format_args!(
        "{} {}",
        file.data.rows.len(),
        t(locale, "rows_cols")
      ))
      .text_sm()
      .muted();
      ui.spacer();
      if tab.result.is_some()
        && ui
          .button(t(locale, "view_result"))
          .small()
          .outline()
          .clicked()
      {
        tab.show_result = true;
      }
    });
    render_table(ui, &file.data.headers, &file.data.rows, locale);
  } else {
    ui.text(t(locale, "no_file")).muted();
  }
  export_request
}

fn render_runs(ui: &mut Ui<'_>, history: &[HistoryRecord], locale: Locale) -> bool {
  let mut clear = false;
  ui.row().w_fill().items_center().gap(8).children(|ui| {
    ui.text(format_args!(
      "{} {}",
      history.len(),
      t(locale, "history_count")
    ))
    .text_sm()
    .muted();
    ui.spacer();
    if !history.is_empty()
      && ui
        .button(t(locale, "history_clear"))
        .small()
        .outline()
        .clicked()
    {
      clear = true;
    }
  });
  if history.is_empty() {
    ui.text(t(locale, "history_empty")).text_sm().muted();
    return clear;
  }
  let columns = vec![
    TableColumn::new(t(locale, "history_col_time")).w(140.0),
    TableColumn::new(t(locale, "history_col_tab")).w(130.0),
    TableColumn::new(t(locale, "history_col_status")).w(78.0),
    TableColumn::new(t(locale, "history_col_rows")).w(70.0),
    TableColumn::new(t(locale, "history_col_duration")).w(84.0),
    TableColumn::new(t(locale, "history_col_summary"))
      .w(360.0)
      .resizable(),
  ];
  ui.table(&columns, history.len())
    .row_height(24.0)
    .h_fill()
    .show(|row, index| {
      if let Some(record) = history.get(index) {
        row.text(&record.started_at);
        row.text(&record.tab_name);
        row.text(history_status_label(locale, &record.status));
        row.text(record.rows.to_string());
        row.text(format!("{:.1}ms", record.duration_ms as f64));
        if let Some(summary) = OutputSummary::parse(&record.output_summary) {
          row.text(format!(
            "{} {}",
            summary.rows,
            t(locale, "history_rows_unit")
          ));
        } else {
          row.text(&record.output_summary);
        }
      }
    });
  clear
}

#[derive(Default)]
pub struct SimpleActions {
  pub run_export: bool,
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
  let filter_count = wb.tabs[tab_idx].flow.filter_nodes().len();

  ui.container(Style::column().w_fill().fill().bg(canvas).gap(6.0))
    .children(|ui| {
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
                render_table(ui, &csv.headers, &csv.rows, locale);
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
                let filters = tab.flow.filter_nodes();
                if filters.is_empty() {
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
                      for (index, (id, expression)) in filters.iter().enumerate() {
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
                          ui.container(
                            Style::column()
                              .w_fill()
                              .gap(4.0),
                          )
                          .children(|ui| {
                            ui.text(t(locale, "simple_op_search"))
                              .font_medium()
                              .text_size(10.5)
                              .text_color(theme.muted_foreground);
                            let mut value = expression.clone();
                            let highlights =
                              crate::expression::highlight_ranges(&value, &theme);
                            let mut input = ui
                              .text_input(&mut value)
                              .placeholder(t(locale, "filter_placeholder"))
                              .w_fill()
                              .disabled(running);
                            for (range, color) in highlights {
                              input = input.highlight(range, color);
                            }
                            let resp = input.response();
                            if resp.changed() && &value != expression {
                              edits.push((*id, value));
                            }
                            if resp.submitted() {
                              actions.run_export = true;
                            }
                            ui.row().gap(4.0).items_center().children(|ui| {
                              if ui
                                .button("ƒx")
                                .small()
                                .ghost()
                                .disabled(running)
                                .clicked()
                              {
                                actions.open_expression = Some(*id);
                              }
                              ui.spacer();
                              if ui
                                .button(t(locale, "simple_remove"))
                                .small()
                                .ghost()
                                .disabled(running)
                                .clicked()
                              {
                                remove_id = Some(*id);
                              }
                            });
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
            actions.run_export = true;
          }
        });
      });
    });

  let tab = &mut wb.tabs[tab_idx];
  for (id, value) in edits {
    tab.flow.set_filter_expression(id, value);
  }
  if let Some(id) = remove_id {
    tab.flow.remove_simple_filter(id);
  }
  if add_step {
    tab.flow.add_simple_filter();
  }
  tab.flow.take_changed()
}
