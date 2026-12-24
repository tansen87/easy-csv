use std::time::{Instant, SystemTime, UNIX_EPOCH};

use cpui::{App, Appearance, FileDialog, FileDialogOutcome, TableColumn, Ui};
use easycsv_core::csv::{CsvData, ParsedTable};
use easycsv_core::pipeline::ExecutionResult;

use crate::flow::{FlowFileInfo, FlowState, Tool};
use crate::i18n::{Language, Locale, t};
use crate::task::{self, AppEvent, TaskEngine};

struct LoadedCsv {
  path: String,
  data: CsvData,
}

struct RunResult {
  execution: ExecutionResult,
  table: Option<ParsedTable>,
  parse_error: Option<String>,
  elapsed_ms: u64,
}

pub struct NativeApp {
  appearance: Appearance,
  appearance_dirty: bool,
  language: Language,
  tasks: TaskEngine,
  file: Option<LoadedCsv>,
  error: Option<String>,
  status: String,
  xan: Option<bool>,
  fallback_delimiter: String,
  force_delimiter: bool,
  no_headers: bool,
  flow: FlowState,
  running_run_id: Option<String>,
  running_started: Option<Instant>,
  result: Option<RunResult>,
  run_error: Option<String>,
  show_result: bool,
  exporting: bool,
}

impl NativeApp {
  pub fn new() -> Self {
    // Read the existing config.db through the shared core (data compatibility).
    let config = easycsv_core::config::load_config().unwrap_or_default();
    let fallback_delimiter = config.default_delimiter.unwrap_or_else(|| ",".to_string());
    let force_delimiter = config.auto_detect_delimiter == Some(false);
    let no_headers = config.no_headers.unwrap_or(false);
    let mut tasks = TaskEngine::new();
    tasks.check_xan();

    let language = Language::System;
    let locale = language.resolve();
    NativeApp {
      appearance: Appearance::System,
      appearance_dirty: true,
      language,
      tasks,
      file: None,
      error: None,
      status: format!("{} `{}`", t(locale, "settings_loaded"), fallback_delimiter),
      xan: None,
      fallback_delimiter,
      force_delimiter,
      no_headers,
      flow: FlowState::new(),
      running_run_id: None,
      running_started: None,
      result: None,
      run_error: None,
      show_result: false,
      exporting: false,
    }
  }

  fn open_path(&mut self, path: String) {
    let locale = self.language.resolve();
    if let Some(run_id) = &self.running_run_id {
      self.tasks.cancel_run(run_id);
    }
    self.running_run_id = None;
    self.running_started = None;
    self.result = None;
    self.run_error = None;
    self.show_result = false;
    self.flow.reset();
    self.error = None;
    self.file = None;
    self.status = format!("{} {path}", t(locale, "loading"));
    self
      .tasks
      .open_csv(path, self.fallback_delimiter.clone(), self.force_delimiter);
  }

  fn start_run(&mut self) {
    let locale = self.language.resolve();
    let Some(file) = &self.file else {
      self.status = t(locale, "no_file").to_string();
      return;
    };
    if self.running_run_id.is_some() {
      return;
    }
    if self.xan == Some(false) {
      self.status = t(locale, "xan_needed").to_string();
      return;
    }
    let filter_steps = self.flow.pipeline_expressions();
    if filter_steps.is_empty() {
      self.status = t(locale, "no_steps").to_string();
      return;
    }
    if let Some((id, _)) = filter_steps
      .iter()
      .find(|(_, expression)| expression.trim().is_empty())
    {
      self.flow.select_only(*id);
      self.status = t(locale, "filter_expr_required").to_string();
      return;
    }
    let expressions: Vec<String> = filter_steps
      .iter()
      .map(|(_, expression)| expression.trim().to_string())
      .collect();

    let stamp = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|duration| duration.as_nanos())
      .unwrap_or_default();
    let run_id = format!("native-run-{stamp:x}");
    self.result = None;
    self.run_error = None;
    self.show_result = false;
    self.running_started = Some(Instant::now());
    self.running_run_id = Some(run_id.clone());
    self.status = format!("{}…", t(locale, "running"));
    self.tasks.run_filters(
      run_id,
      file.path.clone(),
      file.data.delimiter.clone(),
      self.no_headers,
      expressions,
    );
  }

  fn cancel_run(&mut self) {
    let locale = self.language.resolve();
    if let Some(run_id) = &self.running_run_id {
      self.tasks.cancel_run(run_id);
      self.status = format!("{}…", t(locale, "cancel"));
    }
  }

  fn drain_events(&mut self) {
    let locale = self.language.resolve();
    for event in self.tasks.drain() {
      match event {
        AppEvent::CsvLoaded { path, result } => match result {
          Ok(data) => {
            let rows = data.rows.len();
            let cols = data.columns;
            self.file = Some(LoadedCsv {
              path: path.clone(),
              data,
            });
            self.error = None;
            self.status = format!(
              "{path} · {rows} {} · {cols} {}",
              t(locale, "rows_cols"),
              t(locale, "columns")
            );
          }
          Err(error) => {
            self.error = Some(error);
            self.status = format!("{}: {path}", t(locale, "open_failed"));
          }
        },
        AppEvent::XanChecked(installed) => {
          self.xan = Some(installed);
        }
        AppEvent::PipelineFinished {
          run_id,
          result,
          elapsed_ms,
        } => {
          if self.running_run_id.as_deref() != Some(run_id.as_str()) {
            continue;
          }
          self.running_run_id = None;
          self.running_started = None;
          match result {
            Ok(outcome) => {
              if outcome.execution.cancelled {
                self.result = None;
                self.show_result = false;
                self.status = t(locale, "run_cancelled").to_string();
              } else if !outcome.execution.success {
                self.status = format!(
                  "{}: {}",
                  t(locale, "run_failed"),
                  one_line(&outcome.execution.error)
                );
                self.result = Some(RunResult {
                  execution: outcome.execution,
                  table: outcome.table,
                  parse_error: outcome.parse_error,
                  elapsed_ms,
                });
                self.show_result = true;
              } else {
                let rows = outcome
                  .table
                  .as_ref()
                  .map(|table| table.total_rows)
                  .unwrap_or(0);
                if let Some(error) = &outcome.parse_error {
                  self.status = format!("{}: {}", t(locale, "parse_failed"), one_line(error));
                } else {
                  self.status = format!(
                    "{} · {rows} {} · {:.1}ms",
                    t(locale, "run_ok"),
                    t(locale, "result_rows"),
                    elapsed_ms as f64
                  );
                }
                self.result = Some(RunResult {
                  execution: outcome.execution,
                  table: outcome.table,
                  parse_error: outcome.parse_error,
                  elapsed_ms,
                });
                self.show_result = true;
              }
            }
            Err(error) => {
              self.run_error = Some(error.clone());
              self.status = format!("{}: {}", t(locale, "run_failed"), one_line(&error));
              self.show_result = true;
            }
          }
        }
        AppEvent::CsvExported { path, result } => {
          self.exporting = false;
          match result {
            Ok(()) => {
              self.status = format!("{} {path}", t(locale, "export_done"));
            }
            Err(error) => {
              self.status = format!("{}: {}", t(locale, "export_failed"), one_line(&error));
            }
          }
        }
      }
    }
  }
}

impl Default for NativeApp {
  fn default() -> Self {
    Self::new()
  }
}

const APPEARANCES: [(Appearance, &str); 3] = [
  (Appearance::System, "System / 跟随系统"),
  (Appearance::Light, "Light / 浅色"),
  (Appearance::Dark, "Dark / 深色"),
];

fn source_label(locale: Locale, source: &str) -> &'static str {
  match source {
    "detected" => t(locale, "source_detected"),
    "forced" => t(locale, "source_forced"),
    _ => t(locale, "source_fallback"),
  }
}

fn display_delimiter(delimiter: &str) -> String {
  match delimiter {
    "\t" => "\\t".to_string(),
    other => other.to_string(),
  }
}

/// Keep status-bar messages to one compact line; full multi-line errors stay in the result card.
fn one_line(text: &str) -> String {
  let line = text
    .lines()
    .map(str::trim)
    .find(|line| !line.is_empty())
    .unwrap_or("");
  if line.chars().count() > 140 {
    let mut short: String = line.chars().take(140).collect();
    short.push('…');
    short
  } else {
    line.to_string()
  }
}

fn render_table(ui: &mut Ui<'_>, headers: &[String], rows: &[Vec<String>], locale: Locale) {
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

impl App for NativeApp {
  fn ui(&mut self, ui: &mut Ui<'_>) {
    self.drain_events();
    let locale = self.language.resolve();

    if self.appearance_dirty {
      ui.set_appearance(self.appearance);
      self.appearance_dirty = false;
    }

    // File dialog outcomes from the previous frame (CPUI dialogs are non-blocking).
    if let Some(outcome) = ui.file_dialog_outcome("open-csv") {
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          if let Some(path) = paths.first() {
            self.open_path(path.display().to_string());
          }
        }
        FileDialogOutcome::Cancelled => {
          self.status = t(locale, "cancelled").to_string();
        }
        FileDialogOutcome::Unavailable => {
          self.status = t(locale, "dialog_unavailable").to_string();
        }
        _ => {}
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("export-csv") {
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          if let (Some(path), Some(content)) = (
            paths.first(),
            self
              .result
              .as_ref()
              .map(|result| result.execution.output.clone()),
          ) {
            let path = path.display().to_string();
            self.exporting = true;
            self.status = format!("{} {path}", t(locale, "exporting"));
            self.tasks.export_csv(path, content);
          }
        }
        FileDialogOutcome::Cancelled => {
          self.status = t(locale, "cancelled").to_string();
        }
        FileDialogOutcome::Unavailable => {
          self.status = t(locale, "dialog_unavailable").to_string();
        }
        _ => {}
      }
    }

    let mut open_clicked = false;
    let mut appearance_changed = false;
    let mut language_changed = false;
    let mut add_step_palette = false;
    let mut tool_pan_clicked = false;
    let mut tool_marquee_clicked = false;
    let mut flow_changed = false;
    let mut run_clicked = false;
    let mut cancel_clicked = false;
    let mut export_clicked = false;
    let running = self.running_run_id.is_some();

    ui.column().fill().children(|ui| {
      // ---- top bar ----
      ui.row()
        .w_fill()
        .p(12)
        .gap(12)
        .items_center()
        .children(|ui| {
          ui.heading("Easy Csv");
          ui.badge(t(locale, "native_preview")).primary();

          let xan_text = match self.xan {
            Some(true) => t(locale, "xan_ready"),
            Some(false) => t(locale, "xan_missing"),
            None => t(locale, "xan_checking"),
          };
          ui.text(xan_text).text_sm().muted();

          ui.spacer();

          if ui.button(t(locale, "open_file")).primary().clicked() {
            open_clicked = true;
          }

          ui.text(t(locale, "language")).text_sm().muted();
          if ui.select(&mut self.language, &Language::OPTIONS).changed() {
            language_changed = true;
          }

          ui.text(t(locale, "appearance")).text_sm().muted();
          if ui.select(&mut self.appearance, &APPEARANCES).changed() {
            appearance_changed = true;
          }
        });

      // ---- main workspace ----
      ui.column().fill().p(16).gap(10).children(|ui| {
        if let Some(error) = &self.error {
          ui.card().children(|ui| {
            ui.heading(format_args!("{}:", t(locale, "open_failed")));
            ui.text(error).muted();
          });
        } else if self.file.is_none() && self.tasks.pending() > 0 {
          ui.row().gap(8).items_center().children(|ui| {
            let _ = ui.spinner();
            ui.text(t(locale, "loading")).muted();
          });
        } else if let Some(file) = &self.file {
          let csv = &file.data;
          ui.text(&file.path).text_sm().muted();
          ui.row().gap(12).items_center().children(|ui| {
            ui.badge(format_args!(
              "{} {}",
              csv.rows.len(),
              t(locale, "rows_cols")
            ))
            .primary();
            ui.badge(format_args!("{} {}", csv.columns, t(locale, "columns")));
            ui.badge(format_args!(
              "{} '{}' ({})",
              t(locale, "delimiter"),
              display_delimiter(&csv.delimiter),
              source_label(locale, &csv.delimiter_source)
            ));
          });

          // ---- flow canvas toolbar + run / cancel / export ----
          ui.row().w_fill().gap(8).items_center().children(|ui| {
            if ui
              .button(t(locale, "add_step"))
              .small()
              .outline()
              .disabled(running)
              .clicked()
            {
              add_step_palette = true;
            }
            if self.flow.tool == Tool::Pan {
              if ui.button(t(locale, "tool_pan")).small().primary().clicked() {
                tool_pan_clicked = true;
              }
            } else if ui.button(t(locale, "tool_pan")).small().outline().clicked() {
              tool_pan_clicked = true;
            }
            if self.flow.tool == Tool::Marquee {
              if ui
                .button(t(locale, "tool_marquee"))
                .small()
                .primary()
                .clicked()
              {
                tool_marquee_clicked = true;
              }
            } else if ui
              .button(t(locale, "tool_marquee"))
              .small()
              .outline()
              .clicked()
            {
              tool_marquee_clicked = true;
            }
            ui.spacer();
            if ui
              .button(t(locale, "run"))
              .primary()
              .loading(running)
              .clicked()
            {
              run_clicked = true;
            }
            if running {
              let elapsed = self
                .running_started
                .map(|started| started.elapsed().as_secs_f32())
                .unwrap_or(0.0);
              let _ = ui.spinner();
              ui.text(format!("{} {:.1}s", t(locale, "running"), elapsed))
                .text_sm()
                .muted();
              if ui.button(t(locale, "cancel")).danger().clicked() {
                cancel_clicked = true;
              }
            }
            if let Some(result) = &self.result {
              if result.execution.success && !result.execution.output.is_empty() {
                if ui
                  .button(t(locale, "export_csv"))
                  .outline()
                  .loading(self.exporting)
                  .clicked()
                {
                  export_clicked = true;
                }
              }
              if self.show_result {
                if ui
                  .button(t(locale, "view_source"))
                  .small()
                  .outline()
                  .clicked()
                {
                  self.show_result = false;
                }
              } else if ui
                .button(t(locale, "view_result"))
                .small()
                .outline()
                .clicked()
              {
                self.show_result = true;
              }
            }
          });

          // ---- M2 flow canvas ----
          let file_name = std::path::Path::new(&file.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&file.path)
            .to_string();
          let flow_info = FlowFileInfo {
            name: file_name,
            rows: csv.rows.len(),
            cols: csv.columns,
            delimiter: display_delimiter(&csv.delimiter),
          };
          let canvas_border = ui.theme().border;
          ui.stack()
            .w_fill()
            .h(326.0)
            .rounded(12.0)
            .border(1.0, canvas_border)
            .children(|ui| {
              flow_changed = self.flow.ui(ui, locale, Some(&flow_info), running);
            });

          // ---- result or source table ----
          if let Some(error) = &self.run_error {
            ui.card().children(|ui| {
              ui.heading(format_args!("{}:", t(locale, "run_failed")));
              ui.text(error).muted();
            });
          } else if self.show_result {
            if let Some(result) = &self.result {
              if !result.execution.success {
                ui.card().children(|ui| {
                  ui.heading(format_args!("{}:", t(locale, "run_failed")));
                  ui.text(&result.execution.error).muted();
                });
              } else if let Some(table) = &result.table {
                ui.row().gap(12).items_center().children(|ui| {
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
                });
                if table.truncated {
                  ui.text(t(locale, "result_truncated")).text_sm().muted();
                }
                render_table(ui, &table.headers, &table.rows, locale);
              } else if let Some(error) = &result.parse_error {
                ui.card().children(|ui| {
                  ui.heading(format_args!("{}:", t(locale, "parse_failed")));
                  ui.text(error).muted();
                });
              }
            }
          } else {
            render_table(ui, &csv.headers, &csv.rows, locale);
          }
        } else {
          ui.card().children(|ui| {
            ui.heading(t(locale, "empty_title"));
            ui.text(t(locale, "empty_body")).muted();
            ui.text(format_args!(
              "{} `{}` · config.db",
              t(locale, "settings_loaded"),
              self.fallback_delimiter
            ))
            .text_sm()
            .muted();
          });
        }
      });

      // ---- status bar ----
      ui.row()
        .w_fill()
        .p(10)
        .gap(12)
        .items_center()
        .children(|ui| {
          ui.text(&self.status).text_sm().muted();
          ui.spacer();
          ui.text(t(locale, "shell_footer")).text_sm().muted();
        });
    });

    if add_step_palette {
      self.flow.open_palette();
      ui.request_repaint();
    }
    if tool_pan_clicked {
      self.flow.tool = Tool::Pan;
    }
    if tool_marquee_clicked {
      self.flow.tool = Tool::Marquee;
    }
    if self.flow.take_run_request() && !running {
      run_clicked = true;
    }
    if flow_changed && self.running_run_id.is_none() {
      self.result = None;
      self.run_error = None;
      self.show_result = false;
    }
    if cancel_clicked {
      self.cancel_run();
    }
    if run_clicked && !running {
      self.start_run();
    }
    if export_clicked {
      if let Some(file) = &self.file {
        let mut dialog = FileDialog::save_file()
          .title(t(locale, "export_csv"))
          .file_name(task::default_export_name(&file.path));
        if let Some(directory) = task::parent_dir(&file.path) {
          dialog = dialog.directory(directory);
        }
        ui.show_file_dialog("export-csv", dialog);
      }
    }
    if open_clicked {
      ui.show_file_dialog(
        "open-csv",
        FileDialog::open_file()
          .filter("CSV", &["csv", "tsv", "txt"])
          .title(t(locale, "open_file")),
      );
    }
    if appearance_changed {
      self.appearance_dirty = true;
    }
    if language_changed {
      self.status = format!(
        "{} `{}`",
        t(self.language.resolve(), "settings_loaded"),
        self.fallback_delimiter
      );
    }

    // While background tasks are pending, keep polling the event channel.
    if self.tasks.pending() > 0 || running {
      ui.request_repaint();
    }
  }
}
#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn status_snippet_stays_on_one_line() {
    let multiline = "xan filter: could not parse expression\n |\n1 | amount > 100\n | ^---";
    assert_eq!(
      one_line(multiline),
      "xan filter: could not parse expression"
    );
    assert_eq!(one_line("   \n  "), "");
  }
}
