//! M3 workbench UI: result/log/run bottom dock and simple-mode work surface.

use cpui::{TableColumn, Ui};

use crate::flow::NodeId;
use crate::i18n::{Locale, t};
use crate::workbench::{DockTab, HistoryRecord, LogFilter, LogLevel, Workbench, one_line};

pub fn render_table(ui: &mut Ui<'_>, headers: &[String], rows: &[Vec<String>], locale: Locale) {
  let columns: Vec<TableColumn<'_>> = if headers.is_empty() {
    vec![TableColumn::new(t(locale, "no_headers")).w_fill()]
  } else {
    headers
      .iter()
      .map(|header| TableColumn::new(header.as_str()).w(180.0).resizable())
      .collect()
  };
  ui.table(&columns, rows.len())
    .row_height(28.0)
    .h_fill()
    .show(|row, index| {
      if let Some(cells) = rows.get(index) {
        for cell in cells {
          row.text(cell);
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
}

pub fn render_bottom_dock(
  ui: &mut Ui<'_>,
  wb: &mut Workbench,
  tab_idx: usize,
  locale: Locale,
  active_running: bool,
) -> DockActions {
  let mut actions = DockActions::default();
  let Workbench {
    tabs,
    history,
    log_filter,
    log_scope_all,
    log_search,
    dock_open,
    ..
  } = wb;
  if tab_idx >= tabs.len() {
    return actions;
  }

  ui.column().w_fill().gap(6).children(|ui| {
    // Dock tab strip: Logs is always first (design 084).
    ui.row().w_fill().gap(6).items_center().children(|ui| {
      let tab = &mut tabs[tab_idx];
      let tabs_def: [(DockTab, &str, usize); 3] = [
        (DockTab::Logs, t(locale, "dock_logs"), tab.logs.len()),
        (
          DockTab::Result,
          t(locale, "dock_result"),
          if tab.result.is_some() { 1 } else { 0 },
        ),
        (DockTab::Runs, t(locale, "dock_runs"), history.len()),
      ];
      for (kind, label, count) in tabs_def {
        let text = format!("{label} {count}");
        let active = tab.dock_tab == kind;
        let clicked = if active {
          ui.button(text).small().primary().clicked()
        } else {
          ui.button(text).small().outline().clicked()
        };
        if clicked {
          tab.dock_tab = kind;
          *dock_open = true;
        }
      }
      ui.spacer();
      if active_running {
        let _ = ui.spinner();
        ui.text(t(locale, "dock_running_hint")).text_sm().muted();
      }
      if *dock_open {
        if ui
          .button(t(locale, "dock_collapse"))
          .small()
          .outline()
          .clicked()
        {
          *dock_open = false;
        }
      } else if ui
        .button(t(locale, "dock_expand"))
        .small()
        .outline()
        .clicked()
      {
        *dock_open = true;
      }
    });

    if !*dock_open {
      return;
    }

    let dock_theme = ui.theme();
    ui.column()
      .w_fill()
      .h(232.0)
      .gap(6)
      .rounded(10.0)
      .bg(dock_theme.surface)
      .border(1.0, dock_theme.border)
      .p(10)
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
            render_result(ui, tab, locale);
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
  ui.row().w_fill().gap(8).items_center().children(|ui| {
    let scope_label = if *scope_all {
      t(locale, "log_scope_all")
    } else {
      t(locale, "log_scope_current")
    };
    if ui.button(scope_label).small().outline().clicked() {
      *scope_all = !*scope_all;
    }
    let options = [
      (LogFilter::All, t(locale, "log_level_all")),
      (LogFilter::Info, t(locale, "log_level_info")),
      (LogFilter::Warn, t(locale, "log_level_warn")),
      (LogFilter::Error, t(locale, "log_level_error")),
    ];
    let _ = ui.select(level_filter, &options);
    let _ = ui
      .text_input(search)
      .placeholder(t(locale, "log_search_placeholder"))
      .w(230.0);
    ui.spacer();
    ui.text(t(locale, "log_hint_persisted")).text_sm().muted();
  });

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
  ui.table(&columns, rows.len())
    .row_height(24.0)
    .h_fill()
    .show(|row, index| {
      if let Some(cells) = rows.get(index) {
        for cell in cells {
          row.text(cell);
        }
      }
    });
}

fn render_result(ui: &mut Ui<'_>, tab: &mut crate::workbench::TabState, locale: Locale) {
  if let Some(error) = &tab.run_error {
    ui.heading(format_args!("{}:", t(locale, "run_failed")));
    ui.text(error).muted();
    return;
  }
  if tab.show_result {
    if let Some(result) = &tab.result {
      if !result.execution.success {
        ui.heading(format_args!("{}:", t(locale, "run_failed")));
        ui.text(&result.execution.error).muted();
      } else if let Some(table) = &result.table {
        ui.row().gap(10).items_center().children(|ui| {
          ui.badge(format_args!(
            "{} {}",
            table.total_rows,
            t(locale, "result_rows")
          ))
          .primary();
          ui.text(format_args!(
            "{} {:.1}ms",
            t(locale, "elapsed"),
            result.elapsed_ms as f64
          ))
          .text_sm()
          .muted();
          ui.spacer();
          if ui
            .button(t(locale, "view_source"))
            .small()
            .outline()
            .clicked()
          {
            tab.show_result = false;
          }
        });
        if table.truncated {
          ui.text(t(locale, "result_truncated")).text_sm().muted();
        }
        render_table(ui, &table.headers, &table.rows, locale);
      } else if let Some(error) = &result.parse_error {
        ui.heading(format_args!("{}:", t(locale, "parse_failed")));
        ui.text(error).muted();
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
        row.text(&record.output_summary);
      }
    });
  clear
}

#[derive(Default)]
pub struct SimpleActions {
  pub run_export: bool,
  pub open_expression: Option<NodeId>,
}

/// Simple mode: left source preview + right linear filter steps sharing the
/// active tab's FlowState pipeline; returns whether the graph changed.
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

  ui.row().w_fill().gap(10).items_start().children(|ui| {
    let tab = &mut wb.tabs[tab_idx];
    let Some(file) = &tab.file else {
      return;
    };
    let csv = &file.data;
    // left: source preview
    ui.card().w(500.0).h(276.0).children(|ui| {
      ui.row().w_fill().items_center().children(|ui| {
        ui.text(t(locale, "simple_preview_title")).font_medium();
        ui.spacer();
        ui.text(format_args!("{} × {}", csv.rows.len(), csv.columns))
          .text_sm()
          .muted();
      });
      let preview_rows = &csv.rows[..csv.rows.len().min(16)];
      render_table(ui, &csv.headers, preview_rows, locale);
    });

    // right: linear steps
    ui.card().w_fill().h(276.0).children(|ui| {
      ui.row().w_fill().items_center().gap(8).children(|ui| {
        ui.text(t(locale, "simple_steps_title")).font_medium();
        ui.spacer();
        if ui
          .button(t(locale, "simple_add_step"))
          .small()
          .outline()
          .disabled(running)
          .clicked()
        {
          add_step = true;
        }
      });
      let filters = tab.flow.filter_nodes();
      if filters.is_empty() {
        ui.text(t(locale, "simple_steps_empty")).text_sm().muted();
      } else {
        for (index, (id, expression)) in filters.iter().enumerate() {
          ui.row().w_fill().gap(8).items_center().children(|ui| {
            ui.badge(format!("{:02}", index + 1)).primary();
            let mut value = expression.clone();
            let theme = ui.theme();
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
            if resp.changed() && &value != expression {
              edits.push((*id, value));
            }
            if resp.submitted() {
              actions.run_export = true;
            }
            if ui
              .button("ƒx")
              .small()
              .outline()
              .disabled(running)
              .clicked()
            {
              actions.open_expression = Some(*id);
            }
            if ui
              .button(t(locale, "simple_remove"))
              .small()
              .outline()
              .disabled(running)
              .clicked()
            {
              remove_id = Some(*id);
            }
          });
        }
      }
      ui.spacer();
      ui.row().w_fill().items_center().gap(10).children(|ui| {
        let status_text = if running {
          format!("{}…", t(locale, "running"))
        } else {
          tab.status.clone()
        };
        ui.text(status_text).text_sm().muted();
        ui.spacer();
        if ui
          .button(t(locale, "simple_run_export"))
          .primary()
          .loading(running)
          .disabled(running)
          .clicked()
        {
          actions.run_export = true;
        }
      });
      if let Some(error) = &tab.run_error {
        ui.text(format_args!(
          "{}: {}",
          t(locale, "run_failed"),
          one_line(error)
        ))
        .text_sm();
      } else if let Some(result) = &tab.result {
        if !result.execution.success {
          ui.text(format_args!(
            "{}: {}",
            t(locale, "run_failed"),
            one_line(&result.execution.error)
          ))
          .text_sm();
        }
      }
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
