use cpui::{App, Appearance, FileDialog, FileDialogOutcome, TableColumn, Ui};
use easycsv_core::csv::CsvData;

use crate::i18n::{t, Language, Locale};
use crate::task::{AppEvent, TaskEngine};

struct LoadedCsv {
  path: String,
  data: CsvData,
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
}

impl NativeApp {
  pub fn new() -> Self {
    // Read the existing config.db through the shared core (data compatibility).
    let config = easycsv_core::config::load_config().unwrap_or_default();
    let fallback_delimiter = config.default_delimiter.unwrap_or_else(|| ",".to_string());
    let force_delimiter = config.auto_detect_delimiter == Some(false);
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
    }
  }

  fn open_path(&mut self, path: String) {
    let locale = self.language.resolve();
    self.error = None;
    self.file = None;
    self.status = format!("{} {path}", t(locale, "loading"));
    self.tasks.open_csv(
      path,
      self.fallback_delimiter.clone(),
      self.force_delimiter,
    );
  }

  fn drain_events(&mut self) {
    let locale = self.language.resolve();
    for event in self.tasks.drain() {
      match event {
        AppEvent::CsvLoaded { path, result } => match result {
          Ok(data) => {
            let rows = data.rows.len();
            let cols = data.columns;
            self.file = Some(LoadedCsv { path: path.clone(), data });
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

impl App for NativeApp {
  fn ui(&mut self, ui: &mut Ui<'_>) {
    self.drain_events();
    let locale = self.language.resolve();

    if self.appearance_dirty {
      ui.set_appearance(self.appearance);
      self.appearance_dirty = false;
    }

    // File dialog outcome from the previous frame (CPUI dialogs are non-blocking).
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

    let mut open_clicked = false;
    let mut appearance_changed = false;
    let mut language_changed = false;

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
          ui.row().gap(12).children(|ui| {
            ui.badge(format_args!("{} {}", csv.rows.len(), t(locale, "rows_cols")))
              .primary();
            ui.badge(format_args!(
              "{} {}",
              csv.columns,
              t(locale, "columns")
            ));
            ui.badge(format_args!(
              "{} '{}' ({})",
              t(locale, "delimiter"),
              display_delimiter(&csv.delimiter),
              source_label(locale, &csv.delimiter_source)
            ));
          });

          let columns: Vec<TableColumn<'_>> = if csv.headers.is_empty() {
            vec![TableColumn::new(t(locale, "no_headers")).w_fill()]
          } else {
            csv
              .headers
              .iter()
              .map(|header| TableColumn::new(header.as_str()).w(180.0).resizable())
              .collect()
          };
          ui.table(&columns, csv.rows.len())
            .row_height(28.0)
            .h_fill()
            .show(|row, index| {
              if let Some(cells) = csv.rows.get(index) {
                for cell in cells {
                  row.text(cell);
                }
              }
            });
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
    if self.tasks.pending() > 0 {
      ui.request_repaint();
    }
  }
}