//! M4 DuckDB table browser: pick a `.duckdb` file, list user tables/views via
//! core `list_duckdb_tables`, and preview a table via `read_tabular_file`.

use cpui::{FileDialog, Ui};
use easycsv_core::tabular::{DuckdbTableInfo, TabularData};

use crate::i18n::{Locale, t};

pub const DUCKDB_DIALOG_KEY: &str = "tool-duckdb-tables";
pub const DUCKDB_PICK_FILE_KEY: &str = "duckdb-pick-file";

#[derive(Default)]
pub struct DuckdbState {
  pub path: String,
  pub tables: Vec<DuckdbTableInfo>,
  pub loading_tables: bool,
  pub tables_error: Option<String>,
  pub preview: Option<TabularData>,
  pub preview_table: Option<String>,
  pub preview_loading: bool,
  pub preview_error: Option<String>,
}

#[derive(Default)]
pub struct DuckdbActions {
  pub load_tables: Option<String>,
  pub load_preview: Option<(String, String)>,
}

impl DuckdbState {
  pub fn apply_tables(&mut self, result: Result<Vec<DuckdbTableInfo>, String>) {
    self.loading_tables = false;
    match result {
      Ok(tables) => {
        self.tables = tables;
        self.tables_error = None;
      }
      Err(error) => {
        self.tables.clear();
        self.tables_error = Some(error);
      }
    }
  }

  pub fn apply_preview(&mut self, result: Result<TabularData, String>) {
    self.preview_loading = false;
    match result {
      Ok(preview) => {
        self.preview = Some(preview);
        self.preview_error = None;
      }
      Err(error) => {
        self.preview = None;
        self.preview_error = Some(error);
      }
    }
  }
}

pub fn render_duckdb_dialog(
  ui: &mut Ui<'_>,
  state: &mut DuckdbState,
  locale: Locale,
) -> DuckdbActions {
  let mut actions = DuckdbActions::default();
  if !ui.is_dialog_open(DUCKDB_DIALOG_KEY) {
    return actions;
  }
  let theme = ui.theme();
  let mut pick_file = false;
  let mut load_clicked = false;
  let mut preview_table: Option<String> = None;
  let mut close_clicked = false;

  ui.dialog(DUCKDB_DIALOG_KEY)
    .title(t(locale, "tool_duckdb_tables"))
    .children(|ui| {
      ui.column().w(560.0).gap(8).children(|ui| {
        ui.text(t(locale, "duckdb_sub"))
          .text_sm()
          .text_color(theme.muted_foreground);
        ui.text(t(locale, "duckdb_file")).text_sm().muted();
        ui.row().w_fill().gap(6).items_center().children(|ui| {
          ui.text_input(&mut state.path)
            .placeholder(t(locale, "duckdb_file_placeholder"))
            .w_fill()
            .response();
          if ui
            .button(t(locale, "tool_pick"))
            .small()
            .outline()
            .clicked()
          {
            pick_file = true;
          }
          if ui
            .button(t(locale, "duckdb_list_tables"))
            .small()
            .primary()
            .disabled(state.loading_tables || state.path.trim().is_empty())
            .clicked()
          {
            load_clicked = true;
          }
        });
        if state.loading_tables {
          ui.row().gap(8).items_center().children(|ui| {
            let _ = ui.spinner();
            ui.text(t(locale, "duckdb_loading")).text_sm().muted();
          });
        }
        if let Some(error) = &state.tables_error {
          ui.text(format!("{}: {}", t(locale, "tool_failed"), error))
            .text_sm()
            .text_color(theme.danger);
        }
        ui.text(format_args!(
          "{} ({})",
          t(locale, "duckdb_tables"),
          state.tables.len()
        ))
        .font_medium()
        .text_color(theme.foreground);
        ui.scroll()
          .w_fill()
          .h(128.0)
          .p(6)
          .gap(3)
          .rounded(8)
          .border(1.0, theme.border)
          .children(|ui| {
            if state.tables.is_empty() && !state.loading_tables {
              ui.text(t(locale, "duckdb_no_tables")).text_sm().muted();
            }
            for table in &state.tables {
              ui.row().w_fill().gap(6).items_center().children(|ui| {
                ui.text(format!("{}.{}", table.schema, table.name))
                  .text_sm()
                  .text_color(theme.foreground);
                ui.spacer();
                ui.text(table.kind.clone()).text_sm().muted();
                if ui
                  .button(t(locale, "duckdb_preview"))
                  .small()
                  .outline()
                  .disabled(state.preview_loading)
                  .clicked()
                {
                  preview_table = Some(table.name.clone());
                }
              });
            }
          });
        if state.preview_loading {
          ui.row().gap(8).items_center().children(|ui| {
            let _ = ui.spinner();
            ui.text(t(locale, "duckdb_loading_preview"))
              .text_sm()
              .muted();
          });
        }
        if let Some(error) = &state.preview_error {
          ui.text(format!("{}: {}", t(locale, "tool_failed"), error))
            .text_sm()
            .text_color(theme.danger);
        }
        if let Some(preview) = &state.preview {
          ui.text(format_args!(
            "{}: {} · {} {}",
            t(locale, "duckdb_preview"),
            state.preview_table.as_deref().unwrap_or(""),
            preview.rows.len(),
            t(locale, "tool_result_rows")
          ))
          .text_sm()
          .muted();
          ui.scroll()
            .w_fill()
            .h(220.0)
            .p(6)
            .gap(2)
            .rounded(8)
            .border(1.0, theme.border)
            .children(|ui| {
              let headers: Vec<String> = preview.headers.iter().take(8).cloned().collect();
              ui.text(headers.join(" | "))
                .text_sm()
                .font_medium()
                .text_color(theme.foreground);
              for row in preview.rows.iter().take(50) {
                let cells: Vec<String> = row.iter().take(8).cloned().collect();
                ui.text(cells.join(" | "))
                  .text_sm()
                  .text_color(theme.muted_foreground);
              }
            });
        }
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          ui.spacer();
          if ui
            .button(t(locale, "convert_close"))
            .small()
            .outline()
            .clicked()
          {
            close_clicked = true;
          }
        });
      });
    });

  if pick_file {
    ui.show_file_dialog(
      DUCKDB_PICK_FILE_KEY,
      FileDialog::open_file()
        .title(t(locale, "duckdb_pick_title"))
        .filter("DuckDB", &["duckdb", "ddb"]),
    );
  }
  if load_clicked && !state.path.trim().is_empty() {
    state.loading_tables = true;
    state.tables_error = None;
    state.preview = None;
    state.preview_error = None;
    actions.load_tables = Some(state.path.trim().to_string());
  }
  if let Some(table) = preview_table {
    state.preview_loading = true;
    state.preview_error = None;
    state.preview_table = Some(table.clone());
    actions.load_preview = Some((state.path.trim().to_string(), table));
  }
  if close_clicked {
    ui.close_dialog(DUCKDB_DIALOG_KEY);
  }
  actions
}
