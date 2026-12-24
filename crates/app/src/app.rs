use std::time::Duration;

use cpui::{
  App, Appearance, Color, FileDialog, FileDialogOutcome, Frame, IconName, Key, Rect, Response,
  Shortcut, Style, Theme, Ui, Widget,
};
use easycsv_core::commands::CommandSpec;
use easycsv_core::config::AppConfig;
use easycsv_core::update::UpdateInfo;

use crate::expression::{
  DUCKDB_SQL_DIALOG_KEY, DuckdbSqlAction, DuckdbSqlEditorState, DuckdbSqlTarget, EXPR_PAINT_TAG,
  EXPRESSION_DIALOG_KEY, ExpressionDialogAction, ExpressionEditorState, ExpressionTarget,
  SQL_PAINT_TAG, paint_expression_overlay, paint_sql_overlay, render_duckdb_sql_dialog,
  render_expression_dialog,
};
use crate::flow::{FlowFileInfo, FlowState, Tool};
use crate::i18n::{Language, Locale, t};
use crate::settings::{SETTINGS_DIALOG_KEY, SettingsAction, SettingsState, render_settings_dialog};
use crate::shortcuts::{ShortcutAction, ShortcutMap, combo_to_shortcut};
use crate::task::{self, AppEvent, TaskEngine};
use crate::tools::ToolsState;
use crate::tools::convert::{CONVERT_DIALOG_KEY, LastConvertRecord, render_convert_dialog};
use crate::tools::duckdb::{DUCKDB_DIALOG_KEY, DUCKDB_PICK_FILE_KEY, render_duckdb_dialog};
use crate::tools::simple::{
  PICK_A_KEY, PICK_B_KEY, PICK_OUT_DIR_KEY, PICK_OUT_FILE_KEY, PICK_ROOTS_FILES_KEY,
  PICK_ROOTS_FOLDER_KEY, PickTarget, SimpleTool, render_simple_dialog,
};
use crate::tools::templates::{
  TEMPLATES_DIALOG_KEY, TemplateAction, TemplateEntry, render_templates_dialog,
};
use crate::workbench::render::{SimpleActions, render_bottom_dock, render_simple};
use crate::workbench::viewdock::{ViewDockActions, render_view_dock};
use crate::workbench::{
  DockTab, LogLevel, RunPhase, ViewPanel, Workbench, one_line, parse_versions,
};

/// Title-bar close button, 46x36 like the React shell's `.titlebar-btn--close`.
struct TitleCloseButton;

impl Widget for TitleCloseButton {
  fn show(self, ui: &mut Ui<'_>) -> Response {
    let theme = ui.theme();
    let hovered = ui.local("title-shell-close-hover", || false);
    let ((), response) = ui
      .container(
        Style::row()
          .w(46.0)
          .h(36.0)
          .items_center()
          .justify_center()
          .bg(if hovered {
            Color::hex(0xC42B1C)
          } else {
            theme.background.alpha(0.0)
          }),
      )
      .children_with_response(|ui| {
        ui.icon(IconName::Close).size(12.0).text_color(if hovered {
          Color::hex(0xFFFFFF)
        } else {
          theme.muted_foreground
        });
      });
    if response.hovered() != hovered {
      ui.local_mut(
        "title-shell-close-hover",
        || false,
        |value| {
          *value = response.hovered();
        },
      );
      ui.request_repaint_after(Duration::from_millis(16));
    }
    response
  }
}

enum PaletteResult {
  None,
  Close,
  Pick(String),
}

enum PaletteRow {
  Group {
    index: Option<&'static str>,
    label: &'static str,
    count: usize,
  },
  Item(&'static CommandSpec),
}

fn truncate_chars(text: &str, max: usize) -> String {
  let count = text.chars().count();
  let mut out: String = text.chars().take(max).collect();
  if count > max {
    out.push('…');
  }
  out
}

fn palette_keycap(ui: &mut Ui<'_>, label: &str, theme: &Theme) {
  ui.container(
    Style::row()
      .h(18.0)
      .px(5.0)
      .items_center()
      .justify_center()
      .rounded(3.0)
      .border(1.0, theme.border),
  )
  .children(|ui| {
    ui.text(label)
      .mono()
      .text_size(10.0)
      .text_color(theme.muted_foreground);
  });
}

/// React `CommandPalette` (design 073/074): a 620px panel centred under the
/// menu-bar field, a directory grouped by the 14 command categories when the
/// query is empty, a ranked command list while searching, and a keycap footer.
fn render_command_palette(
  ui: &mut Ui<'_>,
  locale: Locale,
  theme: &Theme,
  flow: &mut FlowState,
  with_input: bool,
) -> PaletteResult {
  const CATEGORIES: [(&str, &str, &str, &str); 14] = [
    ("Explore & visualize", "01", "探查", "Explore"),
    ("Search & filter", "02", "筛选", "Filter"),
    ("Sort & deduplicate", "03", "排序去重", "Sort"),
    (
      "Add, transform, drop and move columns",
      "04",
      "列操作",
      "Columns",
    ),
    ("Aggregate", "05", "聚合", "Aggregate"),
    ("Transpose & pivot", "06", "转置透视", "Pivot"),
    ("Combine multiple CSV files", "07", "合并文件", "Combine"),
    (
      "Format, convert & recombobulate",
      "08",
      "格式转换",
      "Format",
    ),
    ("Split a CSV file into multiple", "09", "拆分", "Split"),
    ("Generate CSV files", "10", "生成", "Generate"),
    ("Output", "11", "输出", "Output"),
    ("Scripting", "12", "脚本", "Scripting"),
    ("Batch method", "13", "批量", "Batch"),
    ("Plugins", "14", "插件", "Plugins"),
  ];
  let query = flow.palette_query.trim().to_lowercase();
  let searching = !query.is_empty();
  let all = easycsv_core::commands::all_commands();
  let mut rows: Vec<PaletteRow> = Vec::new();
  let mut items: Vec<&'static CommandSpec> = Vec::new();
  if searching {
    let mut matched: Vec<(u8, usize, &'static CommandSpec)> = all
      .iter()
      .enumerate()
      .filter_map(|(index, spec)| {
        let name = spec.name.to_lowercase();
        let id = spec.id.to_lowercase();
        let score = if name == query || id == query {
          0
        } else if name.starts_with(&query) || id.starts_with(&query) {
          1
        } else if name.contains(&query) || id.contains(&query) {
          2
        } else if spec.description.to_lowercase().contains(&query)
          || spec
            .description_cn
            .as_deref()
            .is_some_and(|cn| cn.to_lowercase().contains(&query))
        {
          3
        } else if spec.category.to_lowercase().contains(&query) {
          4
        } else {
          return None;
        };
        Some((score, index, spec))
      })
      .collect();
    matched.sort_by_key(|(score, index, _)| (*score, *index));
    for (_, _, spec) in matched {
      rows.push(PaletteRow::Item(spec));
      items.push(spec);
    }
  } else {
    let zh = locale == Locale::Zh;
    let mut known: Vec<&str> = Vec::new();
    for (key, index, zh_label, en_label) in CATEGORIES {
      let group: Vec<&'static CommandSpec> =
        all.iter().filter(|spec| spec.category == key).collect();
      if group.is_empty() {
        continue;
      }
      known.push(key);
      rows.push(PaletteRow::Group {
        index: Some(index),
        label: if zh { zh_label } else { en_label },
        count: group.len(),
      });
      for spec in group {
        rows.push(PaletteRow::Item(spec));
        items.push(spec);
      }
    }
    let rest: Vec<&'static CommandSpec> = all
      .iter()
      .filter(|spec| !known.iter().any(|key| *key == spec.category))
      .collect();
    if !rest.is_empty() {
      rows.push(PaletteRow::Group {
        index: None,
        label: t(locale, "palette_commands"),
        count: rest.len(),
      });
      for spec in rest {
        rows.push(PaletteRow::Item(spec));
        items.push(spec);
      }
    }
  }

  let keys = ui.input().keys.clone();
  let preedit = !ui.input().preedit.is_empty();
  let mut selected = flow.palette_selected.min(items.len().saturating_sub(1));
  if !items.is_empty() {
    if keys.contains(&Key::Down) {
      selected = if selected + 1 >= items.len() {
        0
      } else {
        selected + 1
      };
    }
    if keys.contains(&Key::Up) {
      selected = if selected == 0 {
        items.len() - 1
      } else {
        selected - 1
      };
    }
  }
  let mut picked: Option<String> = None;
  if keys.contains(&Key::Enter) && !preedit {
    if let Some(spec) = items.get(selected) {
      if crate::flow::canvas::command_runnable(spec) {
        picked = Some(spec.id.clone());
      }
    }
  }

  let mut clicked_id: Option<String> = None;
  let mut closed = false;
  let mut query_changed = false;
  let list_height = if rows.is_empty() {
    96.0
  } else {
    let mut height: f32 = 12.0;
    for row in &rows {
      height += match row {
        PaletteRow::Group { .. } => 28.0,
        PaletteRow::Item(_) => 34.0,
      };
    }
    height.clamp(60.0, 352.0)
  };
  let mut item_idx = 0usize;
  ui.stack().absolute().inset(0.0).children(|ui| {
    let ((), backdrop) = ui
      .container(Style::column().w_fill().h_fill())
      .children_with_response(|ui| {
        ui.container(Style::row().w_fill().pt(42.0).justify_center())
          .children(|ui| {
            ui.container(
              Style::column()
                .w(620.0)
                .rounded(12.0)
                .bg(theme.surface)
                .border(1.0, theme.border)
                .shadow(36.0, 12.0, theme.foreground.alpha(0.20)),
            )
            .children_with_response(|ui| {
              if with_input {
                ui.row()
                  .w_fill()
                  .h(44.0)
                  .px(12.0)
                  .gap(8.0)
                  .items_center()
                  .children(|ui| {
                    ui.text("›").mono().text_size(14.0).text_color(theme.accent);
                    let resp = ui
                      .text_input(&mut flow.palette_query)
                      .placeholder(t(locale, "palette_placeholder"))
                      .unframed()
                      .mono()
                      .w_fill()
                      .autofocus()
                      .response();
                    if resp.changed() {
                      query_changed = true;
                    }
                    if !resp.focused() {
                      ui.focus(&resp);
                    }
                  });
                ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                  .children(|_| {});
              }
              ui.row()
                .w_fill()
                .h(34.0)
                .px(12.0)
                .gap(6.0)
                .items_center()
                .children(|ui| {
                  if searching {
                    ui.text(t(locale, "palette_search_scope"))
                      .text_size(10.5)
                      .text_color(theme.foreground);
                    ui.text("·")
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                    ui.text(query.clone())
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                    ui.spacer();
                    ui.text(format!("{} / {}", items.len(), all.len()))
                      .mono()
                      .text_size(10.0)
                      .text_color(theme.muted_foreground);
                  } else {
                    ui.text(t(locale, "palette_directory"))
                      .text_size(10.5)
                      .text_color(theme.foreground);
                    ui.text("·")
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                    ui.text(t(locale, "palette_directory_hint"))
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                  }
                });
              ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                .children(|_| {});

              ui.scroll().w_fill().h(list_height).gap(0.0).children(|ui| {
                if rows.is_empty() {
                  ui.column().w_fill().p(10.0).gap(4.0).children(|ui| {
                    ui.text(format!("{}: {}", t(locale, "palette_no_match"), query))
                      .text_size(13.0)
                      .text_color(theme.foreground);
                    ui.text(t(locale, "palette_empty_hint"))
                      .text_size(11.5)
                      .text_color(theme.muted_foreground);
                  });
                } else {
                  for row in &rows {
                    match row {
                      PaletteRow::Group {
                        index,
                        label,
                        count,
                      } => {
                        ui.row()
                          .w_fill()
                          .h(28.0)
                          .px(10.0)
                          .gap(6.0)
                          .items_center()
                          .children(|ui| {
                            if let Some(index) = index {
                              ui.container(Style::row().w(20.0)).children(|ui| {
                                ui.text(*index)
                                  .mono()
                                  .text_size(9.5)
                                  .text_color(theme.muted_foreground.alpha(0.55));
                              });
                            }
                            ui.text(*label)
                              .text_size(11.0)
                              .text_color(theme.muted_foreground);
                            ui.spacer();
                            ui.text(count.to_string())
                              .mono()
                              .text_size(10.0)
                              .text_color(theme.muted_foreground);
                          });
                      }
                      PaletteRow::Item(spec) => {
                        let is_active = item_idx == selected;
                        let runnable = crate::flow::canvas::command_runnable(spec);
                        let mut label = spec.name.clone();
                        if spec.is_plugin() {
                          label = format!("{} ({})", label, t(locale, "palette_plugin_tag"));
                        } else if !runnable {
                          label = format!("{} ({})", label, t(locale, "palette_native_tag"));
                        }
                        let desc =
                          truncate_chars(&one_line(spec.description_for(locale == Locale::Zh)), 52);
                        let ((), row_resp) = ui
                          .container(
                            Style::row()
                              .w_fill()
                              .h(34.0)
                              .px(8.0)
                              .gap(8.0)
                              .items_center()
                              .rounded(6.0)
                              .bg(if is_active {
                                theme.accent.alpha(0.10)
                              } else {
                                theme.surface.alpha(0.0)
                              }),
                          )
                          .children_with_response(|ui| {
                            ui.container(Style::row().w(2.0).h(16.0).rounded(1.0).bg(
                              if is_active {
                                theme.accent
                              } else {
                                theme.surface.alpha(0.0)
                              },
                            ))
                            .children(|_| {});
                            ui.container(Style::row().w(148.0)).children(|ui| {
                              ui.text(label.clone()).mono().text_size(12.5).text_color(
                                if runnable {
                                  theme.foreground
                                } else {
                                  theme.muted_foreground
                                },
                              );
                            });
                            ui.text(desc.clone())
                              .text_size(11.5)
                              .text_color(theme.muted_foreground);
                          });
                        if row_resp.clicked() && runnable {
                          clicked_id = Some(spec.id.clone());
                        }
                        item_idx += 1;
                      }
                    }
                  }
                }
              });
              ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                .children(|_| {});
              ui.row()
                .w_fill()
                .h(34.0)
                .px(12.0)
                .gap(6.0)
                .items_center()
                .children(|ui| {
                  if !items.is_empty() {
                    palette_keycap(ui, "↑", theme);
                    palette_keycap(ui, "↓", theme);
                    ui.text(t(locale, "palette_navigate_hint"))
                      .text_size(11.0)
                      .text_color(theme.muted_foreground);
                    ui.container(Style::row().w(8.0)).children(|_| {});
                    palette_keycap(ui, "↵", theme);
                    ui.text(t(locale, "palette_select_hint"))
                      .text_size(11.0)
                      .text_color(theme.muted_foreground);
                    ui.container(Style::row().w(8.0)).children(|_| {});
                  }
                  palette_keycap(ui, "esc", theme);
                  ui.text(t(locale, "palette_close_hint"))
                    .text_size(11.0)
                    .text_color(theme.muted_foreground);
                });
            });
          });
      });
    if backdrop.clicked() {
      closed = true;
    }
  });
  if query_changed {
    flow.palette_selected = 0;
    return PaletteResult::None;
  }
  if let Some(id) = clicked_id {
    flow.palette_selected = selected;
    return PaletteResult::Pick(id);
  }
  if closed {
    flow.close_palette();
    return PaletteResult::Close;
  }
  flow.palette_selected = selected;
  match picked {
    Some(id) => PaletteResult::Pick(id),
    None => PaletteResult::None,
  }
}

/// React shell's EmptyState (design 032): copy + actions on the left, a small
/// real sample table on the right, centred in whatever canvas space is left.
fn render_empty_state(
  ui: &mut Ui<'_>,
  locale: Locale,
  theme: &Theme,
  fallback_delimiter: &str,
  sample_clicked: &mut bool,
  open_clicked: &mut bool,
) {
  const ROWS: [(&str, &str, &str, &str); 8] = [
    ("2026-07-01", "西南", "服饰", "14,447.65"),
    ("2026-07-01", "华东", "数码", "12,950.81"),
    ("2026-07-01", "西南", "数码", "13,200.21"),
    ("2026-07-02", "华南", "食品", "13,774.78"),
    ("2026-07-02", "东北", "家电", "12,199.54"),
    ("2026-07-02", "华东", "服饰", "11,191.66"),
    ("2026-07-02", "华南", "服饰", "14,091.62"),
    ("2026-07-03", "华南", "家电", "—"),
  ];
  ui.row()
    .w_fill()
    .fill()
    .justify_center()
    .items_center()
    .children(|ui| {
      ui.row().w(860.0).gap(36.0).items_center().children(|ui| {
        ui.column().w(360.0).gap(8.0).children(|ui| {
          ui.text(t(locale, "empty_formats"))
            .text_size(11.5)
            .text_color(theme.muted_foreground);
          ui.text(t(locale, "empty_title"))
            .text_size(25.0)
            .font_medium()
            .text_color(theme.foreground);
          ui.text(t(locale, "empty_subtitle"))
            .text_size(13.0)
            .text_color(theme.muted_foreground);
          ui.container(Style::row().h(10.0)).children(|_| {});
          ui.row().gap(10.0).items_center().children(|ui| {
            if ui.button(t(locale, "open_file")).primary().clicked() {
              *open_clicked = true;
            }
            if ui.button(t(locale, "open_sample")).outline().clicked() {
              *sample_clicked = true;
            }
          });
          ui.text(format!(
            "Ctrl O  {}   ·   Ctrl F  {}",
            t(locale, "open_file"),
            t(locale, "palette_title")
          ))
          .text_size(11.0)
          .text_color(theme.muted_foreground);
          ui.text(format!(
            "{} `{}` · config.db",
            t(locale, "settings_loaded"),
            fallback_delimiter
          ))
          .text_size(11.0)
          .text_color(theme.muted_foreground.alpha(0.8));
        });

        ui.container(
          Style::column()
            .w(430.0)
            .h(268.0)
            .rounded(14.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(18.0, 2.0, theme.foreground.alpha(0.08)),
        )
        .overflow_hidden()
        .children(|ui| {
          let head = Style::row()
            .w_fill()
            .h(32.0)
            .px(12.0)
            .gap(10.0)
            .items_center()
            .bg(theme.surface);
          ui.container(head).children(|ui| {
            ui.text("#")
              .text_size(11.0)
              .text_color(theme.muted_foreground);
            ui.container(Style::row().w(84.0)).children(|ui| {
              ui.text("日期")
                .text_size(11.0)
                .text_color(theme.muted_foreground);
            });
            ui.container(Style::row().w(44.0)).children(|ui| {
              ui.text("地区")
                .text_size(11.0)
                .text_color(theme.muted_foreground);
            });
            ui.container(Style::row().w(44.0)).children(|ui| {
              ui.text("品类")
                .text_size(11.0)
                .text_color(theme.muted_foreground);
            });
            ui.spacer();
            ui.text("金额")
              .text_size(11.0)
              .text_color(theme.muted_foreground);
          });
          ui.container(Style::row().w_fill().h(1.0).bg(theme.border))
            .children(|_| {});
          for (index, (date, region, category, amount)) in ROWS.iter().enumerate() {
            let flagged = index == ROWS.len() - 1;
            let row_bg = if flagged {
              theme.warning.alpha(0.10)
            } else {
              theme.surface.alpha(0.0)
            };
            ui.container(
              Style::row()
                .w_fill()
                .h(29.0)
                .px(12.0)
                .gap(10.0)
                .items_center()
                .bg(row_bg),
            )
            .children(|ui| {
              ui.text(format!("{}", index + 1))
                .text_size(11.0)
                .mono()
                .text_color(theme.muted_foreground);
              ui.container(Style::row().w(84.0)).children(|ui| {
                ui.text(*date)
                  .text_size(12.0)
                  .mono()
                  .text_color(theme.foreground);
              });
              ui.container(Style::row().w(44.0)).children(|ui| {
                ui.text(*region)
                  .text_size(12.0)
                  .text_color(theme.foreground);
              });
              ui.container(Style::row().w(44.0)).children(|ui| {
                ui.text(*category)
                  .text_size(12.0)
                  .text_color(theme.foreground);
              });
              ui.spacer();
              ui.text(*amount)
                .text_size(12.0)
                .mono()
                .text_color(if flagged {
                  theme.warning
                } else {
                  theme.foreground
                });
            });
          }
        });
      });
    });
}

pub struct NativeApp {
  appearance: Appearance,
  appearance_dirty: bool,
  language: Language,
  tasks: TaskEngine,
  xan: Option<bool>,
  fallback_delimiter: String,
  force_delimiter: bool,
  wb: Workbench,
  tools: ToolsState,
  settings: SettingsState,
  shortcuts: ShortcutMap,
  expression: ExpressionEditorState,
  duckdb_sql: DuckdbSqlEditorState,
  pending_update_toast: Option<(String, String, bool)>,
  export_dialog_tab: Option<String>,
  auto_export_tab: Option<String>,
}

impl NativeApp {
  pub fn new() -> Self {
    let config = easycsv_core::config::load_config().unwrap_or_default();
    let fallback_delimiter = config.default_delimiter.unwrap_or_else(|| ",".to_string());
    let force_delimiter = config.auto_detect_delimiter == Some(false);
    let no_headers = config.no_headers.unwrap_or(false);
    let max_concurrent = config
      .max_concurrent_runs
      .unwrap_or(crate::workbench::DEFAULT_MAX_CONCURRENT as u32) as usize;
    let mut wb = Workbench::new(max_concurrent);
    wb.set_no_headers(no_headers);
    let last_convert = easycsv_core::config::get_convert_last_record()
      .and_then(|json| LastConvertRecord::from_json(&json));
    let shortcuts = ShortcutMap::from_json(config.shortcuts.as_deref());
    let mut tasks = TaskEngine::new();
    tasks.check_xan();
    tasks.load_history();
    tasks.schedule_daily_update_check(env!("CARGO_PKG_VERSION").to_string());

    let language = Language::System;
    let locale = language.resolve();
    wb.tabs[0].status = format!("{} `{}`", t(locale, "settings_loaded"), fallback_delimiter);
    NativeApp {
      appearance: Appearance::System,
      appearance_dirty: true,
      language,
      tasks,
      xan: None,
      fallback_delimiter,
      force_delimiter,
      wb,
      tools: ToolsState::new(last_convert),
      settings: SettingsState::default(),
      shortcuts,
      expression: ExpressionEditorState::default(),
      duckdb_sql: DuckdbSqlEditorState::default(),
      pending_update_toast: None,
      export_dialog_tab: None,
      auto_export_tab: None,
    }
  }

  fn apply_settings_runtime(&mut self, config: &AppConfig) {
    self.fallback_delimiter = config
      .default_delimiter
      .clone()
      .unwrap_or_else(|| ",".to_string());
    self.force_delimiter = config.auto_detect_delimiter == Some(false);
    self.wb.set_no_headers(config.no_headers.unwrap_or(false));
    self.wb.max_concurrent = config
      .max_concurrent_runs
      .unwrap_or(crate::workbench::DEFAULT_MAX_CONCURRENT as u32)
      .clamp(1, crate::workbench::MAX_CONCURRENT_LIMIT as u32)
      as usize;
  }

  fn drain_events(&mut self) {
    let locale = self.language.resolve();
    let events = self.tasks.drain();
    for event in events {
      match event {
        AppEvent::CsvLoaded {
          tab_id,
          path,
          result,
        } => {
          self
            .wb
            .handle_csv_loaded(&self.tasks, &tab_id, path, result, locale);
        }
        AppEvent::XanChecked(installed) => {
          self.xan = Some(installed);
        }
        AppEvent::PipelineFinished {
          run_id,
          result,
          elapsed_ms,
        } => {
          self
            .wb
            .handle_pipeline_finished(&mut self.tasks, locale, run_id, result, elapsed_ms);
        }
        AppEvent::CsvExported {
          tab_id,
          path,
          result,
        } => {
          self
            .wb
            .handle_exported(&self.tasks, locale, &tab_id, path, result);
        }
        AppEvent::SampleReady(result) => {
          self.wb.handle_sample_ready(
            &mut self.tasks,
            result,
            self.fallback_delimiter.clone(),
            self.force_delimiter,
            locale,
          );
        }
        AppEvent::HistoryLoaded(result) => match result {
          Ok(json) => {
            if let Err(error) = self.wb.set_history_from_json(&json) {
              let idx = self.wb.active;
              self.wb.log(
                &self.tasks,
                idx,
                LogLevel::Warn,
                format!("history: {}", one_line(&error)),
                None,
              );
            }
          }
          Err(error) => {
            let idx = self.wb.active;
            self.wb.log(
              &self.tasks,
              idx,
              LogLevel::Warn,
              format!("history: {}", one_line(&error)),
              None,
            );
          }
        },
        AppEvent::HistoryCleared(result) => {
          if result.is_ok() {
            self.wb.clear_history_local();
          } else if let Err(error) = result {
            let idx = self.wb.active;
            self.wb.log(
              &self.tasks,
              idx,
              LogLevel::Warn,
              format!("history clear: {}", one_line(&error)),
              None,
            );
          }
        }
        AppEvent::ProfileLoaded { tab_id, result } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            tab.profile_loading = false;
            tab.profile = Some(result);
          }
        }
        AppEvent::VersionsLoaded { tab_id, result } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            tab.versions_loading = false;
            tab.versions_loaded = true;
            match result {
              Ok(json) => match parse_versions(&json) {
                Ok(entries) => tab.versions = entries,
                Err(error) => {
                  tab.versions.clear();
                  tab.versions_message = Some(one_line(&error));
                }
              },
              Err(error) => {
                tab.versions.clear();
                tab.versions_message = Some(one_line(&error));
              }
            }
          }
        }
        AppEvent::VersionsSaved { tab_id, result } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            if let Err(error) = result {
              tab.versions_message = Some(one_line(&error));
            }
          }
        }
        AppEvent::ConvertScanned(result) => {
          self.tools.convert.apply_scan_result(result);
        }
        AppEvent::ConvertProgress(event) => {
          self.tools.convert.apply_progress(event);
        }
        AppEvent::ConvertFinished { run_id, result } => {
          if let Some(json) = self.tools.convert.apply_finished(&run_id, result) {
            self.tasks.save_convert_last_record(json);
          }
        }
        AppEvent::SimpleToolFinished { tool_id, result } => {
          self.tools.simple.apply_finished(&tool_id, result);
        }
        AppEvent::TemplatesLoaded(result) => {
          self.tools.templates.apply_loaded(result);
        }
        AppEvent::DuckdbTablesLoaded(result) => {
          self.tools.duckdb.apply_tables(result);
        }
        AppEvent::DuckdbPreviewLoaded(result) => {
          self.tools.duckdb.apply_preview(result);
        }
        AppEvent::SettingsLoaded(result) => {
          self.settings.apply_loaded(result);
        }
        AppEvent::SettingsSaved { config, result } => {
          if result.is_err() {
            self.pending_update_toast = Some((
              t(locale, "settings_save_failed").to_string(),
              result.as_ref().err().cloned().unwrap_or_default(),
              false,
            ));
          }
          let ok = result.is_ok();
          if ok {
            self.shortcuts = ShortcutMap::from_json(config.shortcuts.as_deref());
            self.apply_settings_runtime(&config);
          }
          self.settings.apply_saved(result, config);
        }
        AppEvent::UpdateChecked { manual, result } => {
          let info_for_toast: Option<UpdateInfo> = match &result {
            Ok(info) if info.available => Some(info.clone()),
            _ => None,
          };
          let error_for_toast = result.as_ref().err().cloned();
          self.settings.apply_update(manual, result);
          if !manual {
            if let Some(info) = info_for_toast {
              self.pending_update_toast = Some((
                format!("{} v{}", t(locale, "toast_update_available"), info.version),
                t(locale, "toast_update_available_desc").to_string(),
                true,
              ));
            }
            // Silent failures never interrupt the user (design 092).
            let _ = error_for_toast;
          }
        }
      }
    }
  }

  fn show_export_dialog(&mut self, ui: &mut Ui<'_>, tab_id: &str, locale: Locale) {
    let Some(idx) = self.wb.tab_index(tab_id) else {
      return;
    };
    let Some(path) = self.wb.tabs[idx]
      .file
      .as_ref()
      .map(|file| file.path.clone())
    else {
      return;
    };
    let mut dialog = FileDialog::save_file()
      .title(t(locale, "export_csv"))
      .file_name(task::default_export_name(&path));
    if let Some(directory) = task::parent_dir(&path) {
      dialog = dialog.directory(directory);
    }
    self.export_dialog_tab = Some(tab_id.to_string());
    ui.show_file_dialog("export-csv", dialog);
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

fn display_delimiter(delimiter: &str) -> String {
  match delimiter {
    "\t" => "\\t".to_string(),
    other => other.to_string(),
  }
}

impl App for NativeApp {
  fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
    match tag {
      SQL_PAINT_TAG => {
        if let Some(paint) = &self.duckdb_sql.paint {
          paint_sql_overlay(frame, rect, paint);
        }
      }
      EXPR_PAINT_TAG => {
        if let Some(paint) = &self.expression.paint {
          paint_expression_overlay(frame, rect, paint);
        }
      }
      _ => {}
    }
  }

  fn ui(&mut self, ui: &mut Ui<'_>) {
    self.drain_events();
    let locale = self.language.resolve();
    let window_width = ui.window_size().0;

    let mut shortcut_hits: Vec<ShortcutAction> = Vec::new();
    if self.settings.recording.is_none() && !ui.is_dialog_open(SETTINGS_DIALOG_KEY) {
      for action in ShortcutAction::ALL {
        if let Some(shortcut) = combo_to_shortcut(self.shortcuts.get(action)) {
          if ui.shortcut_pressed(shortcut) {
            shortcut_hits.push(action);
          }
        }
      }
    }

    if self.appearance_dirty {
      ui.set_appearance(self.appearance);
      self.appearance_dirty = false;
    }

    // File dialog outcomes from the previous frame (CPUI dialogs are non-blocking).
    if let Some(outcome) = ui.file_dialog_outcome("open-csv") {
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          if let Some(path) = paths.first() {
            let idx = self.wb.ensure_open_target();
            self.wb.begin_open(
              &mut self.tasks,
              idx,
              path.display().to_string(),
              self.fallback_delimiter.clone(),
              self.force_delimiter,
              locale,
            );
          }
        }
        FileDialogOutcome::Cancelled => {
          self.wb.active_tab_mut().status = t(locale, "cancelled").to_string();
        }
        FileDialogOutcome::Unavailable => {
          self.wb.active_tab_mut().status = t(locale, "dialog_unavailable").to_string();
        }
        _ => {}
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("export-csv") {
      let target = self
        .export_dialog_tab
        .take()
        .unwrap_or_else(|| self.wb.active_id());
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          if let Some(path) = paths.first() {
            if let Some(idx) = self.wb.tab_index(&target) {
              let content = self.wb.tabs[idx]
                .result
                .as_ref()
                .map(|result| result.execution.output.clone());
              if let Some(content) = content {
                let path = path.display().to_string();
                self.wb.tabs[idx].exporting = true;
                self.wb.tabs[idx].status = format!("{} {path}", t(locale, "exporting"));
                self.wb.log(
                  &self.tasks,
                  idx,
                  LogLevel::Info,
                  format!("{} {path}", t(locale, "exporting")),
                  None,
                );
                self.tasks.export_csv(target, path, content);
              } else {
                self.wb.tabs[idx].status = t(locale, "no_steps").to_string();
              }
            }
          }
        }
        FileDialogOutcome::Cancelled => {
          if let Some(idx) = self.wb.tab_index(&target) {
            self.wb.tabs[idx].status = t(locale, "cancelled").to_string();
          }
        }
        FileDialogOutcome::Unavailable => {
          if let Some(idx) = self.wb.tab_index(&target) {
            self.wb.tabs[idx].status = t(locale, "dialog_unavailable").to_string();
          }
        }
        _ => {}
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("convert-add-files") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if !paths.is_empty() {
          self
            .tools
            .convert
            .add_roots(paths.iter().map(|path| path.display().to_string()));
          if let Some((roots, recursive)) = self.tools.convert.prepare_scan() {
            self.tasks.scan_convert_sources(roots, recursive);
          }
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("convert-add-folder") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if !paths.is_empty() {
          self
            .tools
            .convert
            .add_roots(paths.iter().map(|path| path.display().to_string()));
          if let Some((roots, recursive)) = self.tools.convert.prepare_scan() {
            self.tasks.scan_convert_sources(roots, recursive);
          }
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("convert-out-dir") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          self.tools.convert.out_custom = true;
          self.tools.convert.out_dir = path.display().to_string();
        }
      }
    }
    for (key, target) in [
      (PICK_A_KEY, PickTarget::InputA),
      (PICK_B_KEY, PickTarget::InputB),
      (PICK_ROOTS_FILES_KEY, PickTarget::RootsFiles),
      (PICK_ROOTS_FOLDER_KEY, PickTarget::RootsFolder),
      (PICK_OUT_FILE_KEY, PickTarget::OutPath),
      (PICK_OUT_DIR_KEY, PickTarget::OutDir),
    ] {
      if let Some(outcome) = ui.file_dialog_outcome(key) {
        if let FileDialogOutcome::Chosen(paths) = outcome {
          let paths: Vec<String> = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect();
          self.tools.simple.apply_pick(target, &paths);
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome(DUCKDB_PICK_FILE_KEY) {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          let path = path.display().to_string();
          self.tools.duckdb.path = path.clone();
          self.tools.duckdb.loading_tables = true;
          self.tools.duckdb.tables_error = None;
          self.tasks.list_duckdb_tables(path);
        }
      }
    }

    let active_idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
    self.wb.active = active_idx;
    let active_running = self.wb.tabs[active_idx].run.is_some();
    let active_error = self.wb.tabs[active_idx].error.clone();
    let active_loading =
      self.wb.tabs[active_idx].status_loading && self.wb.tabs[active_idx].file.is_none();
    let has_file = self.wb.tabs[active_idx].file.is_some();
    let active_status = self.wb.tabs[active_idx].status.clone();
    let simple_mode = self.wb.simple_mode;

    let mut open_clicked = shortcut_hits.contains(&ShortcutAction::OpenFile);
    let mut sample_clicked = false;
    let mut appearance_changed = false;
    let mut language_changed = false;
    let mut switch_tab: Option<usize> = None;
    let mut close_tab: Option<usize> = None;
    let mut new_tab_clicked = shortcut_hits.contains(&ShortcutAction::OpenNewTab);
    let mut toggle_simple_to: Option<bool> = None;
    let mut add_step_palette = false;
    let mut tool_pan_clicked = false;
    let mut tool_marquee_clicked = false;
    let mut flow_changed = false;
    let mut run_requested =
      shortcut_hits.contains(&ShortcutAction::Execute) && has_file && !active_running;
    let mut run_clicked = false;
    let mut cancel_clicked = false;
    let mut export_clicked_tab: Option<String> = None;
    let mut simple_actions = SimpleActions::default();
    let mut clear_history = false;
    let mut view_toggle: Option<ViewPanel> = None;
    let mut view_actions = ViewDockActions::default();
    let mut open_convert_menu = false;
    let mut open_convert_excel = false;
    let mut open_simple_tool: Option<SimpleTool> = None;
    let mut open_templates = shortcut_hits.contains(&ShortcutAction::OpenTemplates);
    let mut open_duckdb = false;
    let mut open_settings = false;
    let mut undo_clicked = false;
    let mut redo_clicked = false;
    let mut check_update_clicked = false;
    let mut toggle_logs_clicked = false;
    let mut toggle_results_clicked = false;
    let mut toggle_panel_clicked = false;

    for action in &shortcut_hits {
      match action {
        ShortcutAction::ToggleLogs => {
          if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Logs {
            self.wb.dock_open = false;
          } else {
            self.wb.tabs[active_idx].dock_tab = DockTab::Logs;
            self.wb.dock_open = true;
          }
        }
        ShortcutAction::ToggleResults => {
          if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Result {
            self.wb.dock_open = false;
          } else {
            self.wb.tabs[active_idx].dock_tab = DockTab::Result;
            self.wb.dock_open = true;
          }
        }
        _ => {}
      }
    }

    if has_file && !simple_mode {
      let shortcuts = ui.input().shortcuts.clone();
      for (index, panel) in ViewPanel::ALL.iter().enumerate() {
        let key = ['1', '2', '3', '4'][index];
        if shortcuts.contains(&Shortcut::new(key).alt()) {
          view_toggle = Some(*panel);
        }
      }
    }

    ui.stack().fill().children(|ui| {
      ui.column().fill().children(|ui| {
        // ---- title bar / menu bar (React shell parity, borderless window chrome) ----
        let theme = ui.theme();
        let chrome_bg = crate::theme::chrome(&theme);
        let hairline = crate::theme::chrome_border(&theme);
        let focused = ui.window_focused();
        let maximized = ui.window_maximized();
        let palette_enabled = has_file && !simple_mode;
        let logs_open = self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Logs;
        let results_open =
          self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Result;
        let palette_open_now = self.wb.tabs[active_idx].flow.palette_open;
        let show_search = !simple_mode && window_width >= 960.0;
        let can_undo = self.wb.tabs[active_idx].flow.can_undo();
        let can_redo = self.wb.tabs[active_idx].flow.can_redo();

        ui.container(
          Style::row()
            .w_fill()
            .h(36.0)
            .items_center()
            .pl(12.0)
            .gap(4.0)
            .bg(chrome_bg),
        )
        .drag_window()
        .children(|ui| {
          // Left group: brand (click = Simple/Advanced toggle) + menus + Run.
          // Both side groups fill equally, so the search field in the middle
          // stays exactly centred at every window width.
          ui.container(Style::row().w_fill().items_center().gap(4.0))
            .children(|ui| {
              let ((), brand_resp) = ui
                .container(Style::row().h(26.0).px(8.0).items_center().rounded(6.0))
                .hover(|s| s.bg(theme.accent.alpha(0.10)))
                .children_with_response(|ui| {
                  ui.text("Easy Csv")
                    .font_medium()
                    .text_size(13.0)
                    .text_color(if focused {
                      theme.accent
                    } else {
                      theme.accent.alpha(0.72)
                    });
                });
              if brand_resp.clicked() {
                toggle_simple_to = Some(!simple_mode);
              }
              ui.tooltip(&brand_resp, t(locale, "header_toggle_mode"));

              // File
              let file_btn = ui.button(t(locale, "menu_file")).ghost().small().response();
              ui.dropdown_menu(&file_btn).children(|ui| {
                if ui
                  .menu_item(t(locale, "open_file"))
                  .shortcut(Shortcut::command('o'))
                  .clicked()
                {
                  open_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "menu_new_tab"))
                  .shortcut(Shortcut::command('n'))
                  .clicked()
                {
                  new_tab_clicked = true;
                }
                ui.menu_separator();
                if ui
                  .menu_item(t(locale, "tool_templates"))
                  .shortcut(Shortcut::command('t'))
                  .clicked()
                {
                  open_templates = true;
                }
              });

              // Edit
              let edit_btn = ui.button(t(locale, "menu_edit")).ghost().small().response();
              ui.dropdown_menu(&edit_btn).children(|ui| {
                if ui
                  .menu_item(t(locale, "menu_undo"))
                  .shortcut(Shortcut::command('z'))
                  .disabled(!can_undo)
                  .clicked()
                {
                  undo_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "menu_redo"))
                  .shortcut(Shortcut::command('y'))
                  .disabled(!can_redo)
                  .clicked()
                {
                  redo_clicked = true;
                }
              });

              // View
              let view_btn = ui.button(t(locale, "menu_view")).ghost().small().response();
              ui.dropdown_menu(&view_btn).children(|ui| {
                if palette_enabled {
                  for (index, panel) in ViewPanel::ALL.iter().enumerate() {
                    let active = self.wb.view_panel == Some(*panel);
                    if ui
                      .menu_item(t(locale, panel.title_key()))
                      .shortcut(Shortcut::new(['1', '2', '3', '4'][index]).alt())
                      .checked(active)
                      .clicked()
                    {
                      view_toggle = Some(*panel);
                    }
                  }
                  ui.menu_separator();
                }
                if ui
                  .menu_item(t(locale, "menu_dock_logs"))
                  .shortcut(Shortcut::new('r').alt())
                  .checked(logs_open)
                  .clicked()
                {
                  toggle_logs_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "menu_dock_results"))
                  .checked(results_open)
                  .clicked()
                {
                  toggle_results_clicked = true;
                }
                ui.menu_separator();
                ui.submenu(t(locale, "appearance")).children(|ui| {
                  for option in APPEARANCES {
                    let active = self.appearance == option.0;
                    if ui.menu_item(option.1).checked(active).clicked() {
                      self.appearance = option.0;
                      appearance_changed = true;
                    }
                  }
                });
                ui.submenu(t(locale, "language")).children(|ui| {
                  for option in Language::OPTIONS {
                    let active = self.language == option.0;
                    if ui.menu_item(option.1).checked(active).clicked() {
                      self.language = option.0;
                      language_changed = true;
                    }
                  }
                });
              });

              // Tools
              let tools_btn = ui
                .button(t(locale, "menu_tools"))
                .ghost()
                .small()
                .response();
              ui.dropdown_menu(&tools_btn).children(|ui| {
                for tool in [
                  SimpleTool::CsvDiff,
                  SimpleTool::Encoding,
                  SimpleTool::Separate,
                  SimpleTool::Clean,
                  SimpleTool::SplitLines,
                  SimpleTool::GroupEnum,
                ] {
                  let mut label = t(locale, tool.title_key()).to_string();
                  if self.tools.simple.active == Some(tool) && self.tools.simple.running {
                    if let Some(started) = self.tools.simple.started_at {
                      label = format!("{label}  ● {:.1}s", started.elapsed().as_secs_f32());
                    }
                  }
                  if ui.menu_item(label).clicked() {
                    open_simple_tool = Some(tool);
                  }
                }
                ui.menu_separator();
                let convert_label = if self.tools.convert.running {
                  format!(
                    "{}  ● {:.1}s",
                    t(locale, "tool_convert_format"),
                    self
                      .tools
                      .convert
                      .started_at
                      .map(|started| started.elapsed().as_secs_f32())
                      .unwrap_or(0.0)
                  )
                } else {
                  t(locale, "tool_convert_format").to_string()
                };
                if ui.menu_item(convert_label).clicked() {
                  open_convert_menu = true;
                }
                if ui.menu_item(t(locale, "tool_convert_excel")).clicked() {
                  open_convert_excel = true;
                }
                let mut merge_label = t(locale, "tool_merge_excel").to_string();
                if self.tools.simple.active == Some(SimpleTool::MergeExcel)
                  && self.tools.simple.running
                {
                  if let Some(started) = self.tools.simple.started_at {
                    merge_label =
                      format!("{merge_label}  ● {:.1}s", started.elapsed().as_secs_f32());
                  }
                }
                if ui.menu_item(merge_label).clicked() {
                  open_simple_tool = Some(SimpleTool::MergeExcel);
                }
                ui.menu_separator();
                if ui.menu_item(t(locale, "tool_templates")).clicked() {
                  open_templates = true;
                }
                if ui.menu_item(t(locale, "tool_duckdb_tables")).clicked() {
                  open_duckdb = true;
                }
              });

              // Help
              let help_btn = ui.button(t(locale, "menu_help")).ghost().small().response();
              ui.dropdown_menu(&help_btn).children(|ui| {
                if ui.menu_item(t(locale, "menu_load_demo")).clicked() {
                  sample_clicked = true;
                }
                if ui.menu_item(t(locale, "menu_update_check")).clicked() {
                  check_update_clicked = true;
                }
              });

              // Execute (React shell's 运行 entry)
              if ui
                .button(t(locale, "run"))
                .ghost()
                .small()
                .disabled(!has_file || active_running)
                .clicked()
              {
                run_clicked = true;
              }
            });

          // Centre: the command field, horizontally centred in the title bar.
          if show_search {
            let border = if palette_open_now {
              theme.accent.alpha(0.45)
            } else {
              theme.foreground.alpha(0.12)
            };
            let mut field_resp: Option<Response> = None;
            ui.container(
              Style::row()
                .w(320.0)
                .h(26.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .rounded(7.0)
                .bg(theme.background)
                .border(1.0, border),
            )
            .children(|ui| {
              ui.text("›").mono().text_size(13.0).text_color(theme.accent);
              let resp = ui
                .text_input(&mut self.wb.tabs[active_idx].flow.palette_query)
                .placeholder(t(locale, "palette_placeholder"))
                .unframed()
                .mono()
                .w_fill()
                .response();
              field_resp = Some(resp);
            });
            if let Some(resp) = field_resp {
              if palette_open_now {
                ui.focus(&resp);
              }
              if palette_enabled {
                let changed = resp.changed();
                if changed || resp.clicked() {
                  let flow = &mut self.wb.tabs[active_idx].flow;
                  if !flow.palette_open {
                    flow.palette_open = true;
                  }
                  if changed {
                    flow.palette_selected = 0;
                  }
                }
              }
            }
          }

          // Right icon group
          ui.container(Style::row().w_fill().items_center().justify_end().gap(4.0))
            .children(|ui| {
              if !show_search && palette_enabled {
                if ui
                  .button(t(locale, "header_command_tooltip"))
                  .icon(IconName::Search)
                  .ghost()
                  .small()
                  .icon_only()
                  .tooltip(t(locale, "header_command_tooltip"))
                  .clicked()
                {
                  add_step_palette = true;
                }
              }
              if ui
                .button(t(locale, "header_logs"))
                .icon(IconName::FileText)
                .ghost()
                .small()
                .icon_only()
                .tooltip(t(locale, "menu_dock_logs"))
                .clicked()
              {
                toggle_logs_clicked = true;
              }
              if ui
                .button(t(locale, "header_panel"))
                .icon(IconName::PanelRight)
                .ghost()
                .small()
                .icon_only()
                .tooltip(t(locale, "header_panel"))
                .disabled(!palette_enabled)
                .clicked()
              {
                toggle_panel_clicked = true;
              }
              if ui
                .button(t(locale, "menu_settings"))
                .icon(IconName::Settings)
                .ghost()
                .small()
                .icon_only()
                .tooltip(t(locale, "menu_settings"))
                .clicked()
              {
                open_settings = true;
              }

              ui.container(Style::row().w(1.0).h(18.0).bg(hairline))
                .children(|_| {});

              ui.container(Style::row().w(46.0).h(36.0).items_center().justify_center())
                .children(|ui| {
                  if ui
                    .button(t(locale, "header_minimize"))
                    .icon(IconName::Minus)
                    .ghost()
                    .small()
                    .icon_only()
                    .tooltip(t(locale, "header_minimize"))
                    .clicked()
                  {
                    ui.minimize_window();
                  }
                });
              ui.container(Style::row().w(46.0).h(36.0).items_center().justify_center())
                .children(|ui| {
                  let label = if maximized {
                    t(locale, "header_restore")
                  } else {
                    t(locale, "header_maximize")
                  };
                  if ui
                    .button(label)
                    .icon(if maximized {
                      IconName::WindowRestore
                    } else {
                      IconName::WindowMaximize
                    })
                    .ghost()
                    .small()
                    .icon_only()
                    .maximize_button()
                    .tooltip(label)
                    .clicked()
                  {
                    ui.set_window_maximized(!maximized);
                  }
                });
              if ui
                .add(TitleCloseButton)
                .tooltip(t(locale, "header_close"))
                .clicked()
              {
                ui.request_close();
              }
            });
        });

        ui.container(Style::row().w_fill().h(1.0).bg(hairline))
          .children(|_| {});

        // ---- tab strip ----
        ui.container(
          Style::row()
            .w_fill()
            .h(32.0)
            .px(10.0)
            .gap(2.0)
            .items_center(),
        )
        .children(|ui| {
          for idx in 0..self.wb.tabs.len() {
            let tab = &self.wb.tabs[idx];
            let mut label = tab.display_title(locale);
            if let Some(run) = &tab.run {
              let suffix = match run.phase {
                RunPhase::Queued => format!(" · {}", t(locale, "run_queued")),
                RunPhase::Running => format!(" · {}", t(locale, "running")),
              };
              label.push_str(&suffix);
            }
            let active = idx == active_idx;
            let ((), tab_resp) = ui
              .container(
                Style::row()
                  .h(24.0)
                  .px(9.0)
                  .gap(4.0)
                  .items_center()
                  .rounded(4.0)
                  .bg(if active {
                    theme.surface.mix(theme.accent, 0.10)
                  } else {
                    theme.background.alpha(0.0)
                  }),
              )
              .children_with_response(|ui| {
                ui.text(label).text_size(11.5).text_color(if active {
                  theme.accent
                } else {
                  theme.muted_foreground
                });
              });
            if tab_resp.clicked() {
              switch_tab = Some(idx);
            }
            if self.wb.tabs.len() > 1
              && ui
                .button("×")
                .small()
                .ghost()
                .tooltip(t(locale, "header_close"))
                .clicked()
            {
              close_tab = Some(idx);
            }
          }
          if ui
            .button(format!("+ {}", t(locale, "tab_new")))
            .small()
            .ghost()
            .clicked()
          {
            new_tab_clicked = true;
          }
          if has_file && !simple_mode {
            ui.spacer();
            for panel in ViewPanel::ALL {
              let active = self.wb.view_panel == Some(panel);
              let clicked = if active {
                ui.button(t(locale, panel.short_key()))
                  .small()
                  .primary()
                  .clicked()
              } else {
                ui.button(t(locale, panel.short_key()))
                  .small()
                  .ghost()
                  .clicked()
              };
              if clicked {
                view_toggle = Some(panel);
              }
            }
          }
        });
        if let Some(panel) = view_toggle {
          self.wb.toggle_view_panel(panel);
        }

        // ---- main workspace ----
        ui.row().w_fill().fill().gap(8).children(|ui| {
          ui.column().fill().p(12).gap(8).children(|ui| {
            if let Some(error) = &active_error {
              ui.card().children(|ui| {
                ui.heading(format_args!("{}:", t(locale, "open_failed")));
                ui.text(error).muted();
              });
            } else if active_loading {
              ui.row().gap(8).items_center().children(|ui| {
                let _ = ui.spinner();
                ui.text(t(locale, "loading")).muted();
              });
            } else if has_file {
              if simple_mode {
                flow_changed = render_simple(
                  ui,
                  &mut self.wb,
                  active_idx,
                  locale,
                  active_running,
                  &mut simple_actions,
                );
              } else {
                // toolbar
                let tab = &self.wb.tabs[active_idx];
                let running_phase = tab.run.as_ref().map(|run| run.phase);
                let cancelling = tab.run.as_ref().is_some_and(|run| run.cancelling);
                let result_available = tab.result.as_ref().is_some_and(|result| {
                  result.execution.success && !result.execution.output.is_empty()
                });
                let exporting = tab.exporting;
                let show_result = tab.show_result;
                let has_result = tab.result.is_some();
                let tool = tab.flow.tool;

                ui.row().w_fill().gap(8).items_center().children(|ui| {
                  if ui
                    .button(t(locale, "add_step"))
                    .small()
                    .outline()
                    .disabled(active_running)
                    .clicked()
                  {
                    add_step_palette = true;
                  }
                  if tool == Tool::Pan {
                    if ui.button(t(locale, "tool_pan")).small().primary().clicked() {
                      tool_pan_clicked = true;
                    }
                  } else if ui.button(t(locale, "tool_pan")).small().outline().clicked() {
                    tool_pan_clicked = true;
                  }
                  if tool == Tool::Marquee {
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
                  let run_label = match running_phase {
                    Some(RunPhase::Queued) => format!("{}…", t(locale, "run_queued")),
                    Some(RunPhase::Running) => t(locale, "running").to_string(),
                    None => t(locale, "run").to_string(),
                  };
                  if ui
                    .button(run_label)
                    .primary()
                    .loading(active_running)
                    .disabled(active_running)
                    .clicked()
                  {
                    run_clicked = true;
                  }
                  if active_running {
                    if let Some(run) = &self.wb.tabs[active_idx].run {
                      if run.phase == RunPhase::Running {
                        let elapsed = run.started_at.elapsed().as_secs_f32();
                        let _ = ui.spinner();
                        ui.text(format!("{} {:.1}s", t(locale, "running"), elapsed))
                          .text_sm()
                          .muted();
                      }
                    }
                    if ui
                      .button(t(locale, "cancel"))
                      .danger()
                      .disabled(cancelling)
                      .clicked()
                    {
                      cancel_clicked = true;
                    }
                  }
                  if result_available {
                    if ui
                      .button(t(locale, "export_csv"))
                      .outline()
                      .loading(exporting)
                      .clicked()
                    {
                      export_clicked_tab = Some(self.wb.tabs[active_idx].id.clone());
                    }
                  }
                  if has_result {
                    if show_result {
                      if ui
                        .button(t(locale, "view_source"))
                        .small()
                        .outline()
                        .clicked()
                      {
                        self.wb.tabs[active_idx].show_result = false;
                        self.wb.tabs[active_idx].dock_tab = DockTab::Result;
                        self.wb.dock_open = true;
                      }
                    } else if ui
                      .button(t(locale, "view_result"))
                      .small()
                      .outline()
                      .clicked()
                    {
                      self.wb.tabs[active_idx].show_result = true;
                      self.wb.tabs[active_idx].dock_tab = DockTab::Result;
                      self.wb.dock_open = true;
                    }
                  }
                });

                // canvas
                let flow_info = {
                  let tab = &self.wb.tabs[active_idx];
                  tab.file.as_ref().map(|file| FlowFileInfo {
                    name: tab.title.clone(),
                    rows: file.data.rows.len(),
                    cols: file.data.columns,
                    delimiter: display_delimiter(&file.data.delimiter),
                  })
                };
                let canvas_border = ui.theme().border;
                ui.stack()
                  .w_fill()
                  .fill()
                  .rounded(12.0)
                  .border(1.0, canvas_border)
                  .children(|ui| {
                    flow_changed = self.wb.tabs[active_idx].flow.ui(
                      ui,
                      locale,
                      flow_info.as_ref(),
                      active_running,
                      self.wb.view_text_focused,
                    );
                    if self.wb.tabs[active_idx].flow.take_run_request() {
                      run_requested = true;
                    }
                  });

                // bottom dock: logs / result / runs
                let dock_actions =
                  render_bottom_dock(ui, &mut self.wb, active_idx, locale, active_running);
                if dock_actions.clear_history {
                  clear_history = true;
                }
              }
            } else {
              render_empty_state(
                ui,
                locale,
                &theme,
                self.fallback_delimiter.as_str(),
                &mut sample_clicked,
                &mut open_clicked,
              );
            }
          });
          if has_file && !simple_mode && self.wb.view_panel.is_some() {
            view_actions = render_view_dock(ui, &mut self.wb, active_idx, locale, active_running);
          } else {
            self.wb.view_text_focused = false;
          }
        });

        // ---- status bar ----
        ui.row()
          .w_fill()
          .p(10)
          .gap(12)
          .items_center()
          .children(|ui| {
            ui.text(&active_status).text_sm().muted();
            ui.spacer();
            let xan_text = match self.xan {
              Some(true) => t(locale, "xan_ready"),
              Some(false) => t(locale, "xan_missing"),
              None => t(locale, "xan_checking"),
            };
            ui.text(xan_text).text_sm().muted();
          });
      });

      // Command palette overlay (Ctrl+F / menu-bar field), anchored under the
      // title bar and centred like the React shell's CommandPalette.
      let palette_result =
        if self.wb.tabs[active_idx].flow.palette_open && !ui.is_dialog_open(SETTINGS_DIALOG_KEY) {
          let theme = ui.theme();
          render_command_palette(
            ui,
            locale,
            &theme,
            &mut self.wb.tabs[active_idx].flow,
            self.wb.simple_mode || window_width < 960.0,
          )
        } else {
          PaletteResult::None
        };
      match palette_result {
        PaletteResult::Pick(id) => {
          self.wb.tabs[active_idx].flow.pick_palette_command(&id);
          self.wb.tabs[active_idx].flow.take_changed();
          self.wb.invalidate_result(active_idx);
          ui.request_repaint();
        }
        PaletteResult::Close => {
          ui.request_repaint();
        }
        PaletteResult::None => {}
      }
    });

    let flow_expr_request = self
      .wb
      .tabs
      .get_mut(active_idx)
      .and_then(|tab| tab.flow.expression_edit_request.take());
    if let Some(node_id) = flow_expr_request.or(simple_actions.open_expression) {
      let tab = &self.wb.tabs[active_idx];
      let node = tab
        .flow
        .nodes
        .iter()
        .find(|node| node.id == node_id && node.kind == crate::flow::model::NodeKind::Filter);
      if let Some(node) = node {
        let columns = tab
          .file
          .as_ref()
          .map(|file| file.data.headers.clone())
          .unwrap_or_default();
        self.expression.open(
          ExpressionTarget {
            tab_id: tab.id.clone(),
            node_id,
          },
          node.expression.clone(),
          columns,
        );
        ui.open_dialog(EXPRESSION_DIALOG_KEY);
      }
    }

    let sql_request = self
      .wb
      .tabs
      .get_mut(active_idx)
      .and_then(|tab| tab.flow.duckdb_edit_request.take());
    if let Some((node_id, param_name)) = sql_request {
      let tab = &self.wb.tabs[active_idx];
      let value = tab
        .flow
        .nodes
        .iter()
        .find(|node| node.id == node_id && node.kind == crate::flow::model::NodeKind::Command)
        .and_then(|node| node.params.get(&param_name).cloned())
        .unwrap_or_default();
      let columns = tab
        .file
        .as_ref()
        .map(|file| file.data.headers.clone())
        .unwrap_or_default();
      self.duckdb_sql.open(
        DuckdbSqlTarget {
          tab_id: tab.id.clone(),
          node_id,
          param_name,
        },
        value,
        columns,
        None,
      );
      ui.open_dialog(DUCKDB_SQL_DIALOG_KEY);
    }

    if open_convert_excel {
      self.tools.convert.apply_last_if_needed();
      self.tools.convert.target = "xlsx".to_string();
      self.tools.convert.target_chosen = true;
      if let Some(path) = self
        .wb
        .tabs
        .get(self.wb.active)
        .and_then(|tab| tab.file.as_ref().map(|file| file.path.clone()))
      {
        self.tools.convert.add_roots([path]);
      }
      if let Some((roots, recursive)) = self.tools.convert.prepare_scan() {
        self.tasks.scan_convert_sources(roots, recursive);
      }
      ui.open_dialog(CONVERT_DIALOG_KEY);
    }
    if open_convert_menu {
      self.tools.convert.apply_last_if_needed();
      ui.open_dialog(CONVERT_DIALOG_KEY);
    }

    let convert_actions = render_convert_dialog(ui, &mut self.tools.convert, locale);
    if let Some((roots, recursive)) = convert_actions.scan {
      self.tasks.scan_convert_sources(roots, recursive);
    }
    if let Some((run_id, request)) = convert_actions.start {
      self.tasks.convert_files(run_id, request);
    }
    if let Some(run_id) = convert_actions.cancel {
      self.tasks.cancel_convert(&run_id);
    }
    if !convert_actions.reveal.is_empty() {
      self.tasks.reveal_paths(convert_actions.reveal);
    }
    if convert_actions.clear_last {
      self.tasks.clear_convert_last_record();
    }
    if let Some(tool) = open_simple_tool {
      self.tools.simple.open(tool);
      ui.open_dialog(tool.dialog_key());
    }
    if let Some((tool_id, job)) = render_simple_dialog(ui, &mut self.tools.simple, locale) {
      self.tasks.run_simple_tool(tool_id, locale, job);
    }

    if open_templates {
      ui.open_dialog(TEMPLATES_DIALOG_KEY);
    }
    if open_duckdb {
      ui.open_dialog(DUCKDB_DIALOG_KEY);
    }
    if open_settings {
      self.settings.open();
      ui.open_dialog(SETTINGS_DIALOG_KEY);
    }
    let template_actions =
      render_templates_dialog(ui, &mut self.tools.templates, locale, active_running);
    for action in template_actions {
      match action {
        TemplateAction::Load => self.tasks.load_templates(),
        TemplateAction::SaveCurrent { name, description } => {
          if name.is_empty() {
            self.tools.templates.message = Some(t(locale, "templates_name_required").to_string());
          } else {
            let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
            let steps = self.wb.tabs[idx].flow.step_commands().len();
            if steps == 0 {
              self.tools.templates.message = Some(t(locale, "templates_no_steps").to_string());
            } else {
              let now = crate::workbench::now_local_string();
              let entry = TemplateEntry {
                id: format!(
                  "tpl-{}-{}",
                  now.replace([' ', ':'], "-"),
                  self.tools.templates.templates.len() + 1
                ),
                name,
                description,
                created: now.clone(),
                updated: now,
                graph: self.wb.tabs[idx].flow.graph_json(),
              };
              self.tools.templates.name.clear();
              self.tools.templates.description.clear();
              self.tools.templates.loading = true;
              self.tools.templates.message = None;
              self.tasks.save_template(entry.to_json().to_string());
            }
          }
        }
        TemplateAction::Delete(id) => {
          self.tools.templates.loading = true;
          self.tasks.delete_template(id);
        }
        TemplateAction::Apply(graph) => {
          let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
          if !active_running {
            match self.wb.tabs[idx].flow.load_graph_json(&graph) {
              Ok(()) => {
                self.wb.tabs[idx].result = None;
                self.wb.tabs[idx].run_error = None;
                self.wb.tabs[idx].show_result = false;
                self.wb.invalidate_result(idx);
                self.tools.templates.message = Some(t(locale, "templates_applied").to_string());
              }
              Err(error) => {
                self.tools.templates.message = Some(format!(
                  "{}: {}",
                  t(locale, "templates_apply_failed"),
                  one_line(&error)
                ));
              }
            }
          }
        }
      }
    }
    let duckdb_actions = render_duckdb_dialog(ui, &mut self.tools.duckdb, locale);
    if let Some(path) = duckdb_actions.load_tables {
      self.tasks.list_duckdb_tables(path);
    }
    if let Some((path, table)) = duckdb_actions.load_preview {
      self.tasks.read_duckdb_preview(path, table);
    }
    let settings_actions = render_settings_dialog(ui, &mut self.settings, locale, false);
    for action in settings_actions {
      match action {
        SettingsAction::Load => self.tasks.load_settings(),
        SettingsAction::Save(config) => {
          self.apply_settings_runtime(&config);
          self.tasks.save_settings(config);
        }
        SettingsAction::CheckUpdate(source) => {
          self
            .tasks
            .check_update_now(source, env!("CARGO_PKG_VERSION").to_string());
        }
        SettingsAction::OpenUrl(url) => {
          if let Err(error) = easycsv_core::update::open_release_url(&url) {
            self.settings.error = Some(format!(
              "{}: {}",
              t(locale, "settings_open_failed"),
              one_line(&error)
            ));
          }
        }
      }
    }
    if let Some(action) = render_expression_dialog(ui, &mut self.expression, locale) {
      match action {
        ExpressionDialogAction::Apply { target, value } => {
          if let Some(idx) = self.wb.tabs.iter().position(|tab| tab.id == target.tab_id) {
            if self.wb.tabs[idx].run.is_none() {
              self.wb.tabs[idx]
                .flow
                .set_filter_expression(target.node_id, value);
              self.wb.invalidate_result(idx);
            }
          }
          self.expression.close();
          ui.close_dialog(EXPRESSION_DIALOG_KEY);
        }
        ExpressionDialogAction::Cancel => {
          self.expression.close();
          ui.close_dialog(EXPRESSION_DIALOG_KEY);
        }
      }
    }
    if let Some(action) = render_duckdb_sql_dialog(ui, &mut self.duckdb_sql, locale) {
      match action {
        DuckdbSqlAction::Apply { target, value } => {
          if let Some(idx) = self.wb.tabs.iter().position(|tab| tab.id == target.tab_id) {
            if self.wb.tabs[idx].run.is_none() {
              self.wb.tabs[idx]
                .flow
                .set_command_param(target.node_id, &target.param_name, value);
              self.wb.invalidate_result(idx);
            }
          }
          self.duckdb_sql.close();
          ui.close_dialog(DUCKDB_SQL_DIALOG_KEY);
        }
        DuckdbSqlAction::Cancel => {
          self.duckdb_sql.close();
          ui.close_dialog(DUCKDB_SQL_DIALOG_KEY);
        }
      }
    }
    if let Some((title, description, persistent)) = self.pending_update_toast.take() {
      let toast = ui.toast(title).description(description).primary();
      if persistent {
        toast.persistent();
      } else {
        toast.duration(std::time::Duration::from_secs(6));
      }
    }

    // ---- post-frame actions ----
    if let Some(idx) = switch_tab {
      if idx < self.wb.tabs.len() {
        self.wb.active = idx;
      }
    }
    if undo_clicked {
      let flow = &mut self.wb.tabs[active_idx].flow;
      flow.undo();
      self.wb.invalidate_result(active_idx);
    }
    if redo_clicked {
      let flow = &mut self.wb.tabs[active_idx].flow;
      flow.redo();
      self.wb.invalidate_result(active_idx);
    }
    if toggle_logs_clicked {
      if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Logs {
        self.wb.dock_open = false;
      } else {
        self.wb.tabs[active_idx].dock_tab = DockTab::Logs;
        self.wb.dock_open = true;
      }
    }
    if toggle_results_clicked {
      if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Result {
        self.wb.dock_open = false;
      } else {
        self.wb.tabs[active_idx].dock_tab = DockTab::Result;
        self.wb.dock_open = true;
      }
    }
    if toggle_panel_clicked {
      match self.wb.view_panel {
        Some(ViewPanel::Profile) => self.wb.view_panel = None,
        _ => self.wb.toggle_view_panel(ViewPanel::Profile),
      }
    }
    if check_update_clicked {
      self
        .tasks
        .check_update_now("github".to_string(), env!("CARGO_PKG_VERSION").to_string());
    }
    if new_tab_clicked {
      let idx = self.wb.push_empty_tab();
      self.wb.active = idx;
    }
    if let Some(idx) = close_tab {
      self.wb.close_tab(&mut self.tasks, idx);
      self.wb.pump_queue(&mut self.tasks, locale);
    }
    if let Some(simple) = toggle_simple_to {
      self.wb.simple_mode = simple;
      if simple {
        let idx = self.wb.active;
        self.wb.tabs[idx].flow.ensure_simple_chain();
      }
    }
    if sample_clicked {
      self.tasks.ensure_sample_data();
    }
    if add_step_palette {
      self.wb.tabs[self.wb.active].flow.open_palette();
      ui.request_repaint();
    }
    if tool_pan_clicked {
      self.wb.tabs[self.wb.active].flow.tool = Tool::Pan;
    }
    if tool_marquee_clicked {
      self.wb.tabs[self.wb.active].flow.tool = Tool::Marquee;
    }
    if flow_changed {
      self.wb.invalidate_result(active_idx);
    }
    if simple_actions.run_export && !active_running {
      let idx = self.wb.active;
      let tab_id = self.wb.tabs[idx].id.clone();
      if self.wb.start_run(&mut self.tasks, idx, locale, self.xan) {
        self.auto_export_tab = Some(tab_id);
      }
    }
    if cancel_clicked {
      let idx = self.wb.active;
      self.wb.cancel_run(&mut self.tasks, idx, locale);
    }
    if (run_clicked || run_requested) && !active_running {
      let idx = self.wb.active;
      self.wb.start_run(&mut self.tasks, idx, locale, self.xan);
    }
    if let Some(tab_id) = export_clicked_tab {
      self.show_export_dialog(ui, &tab_id, locale);
    }
    if open_clicked {
      ui.show_file_dialog(
        "open-csv",
        FileDialog::open_file()
          .filter("CSV", &["csv", "tsv", "txt"])
          .title(t(locale, "open_file")),
      );
    }
    if clear_history {
      self.tasks.clear_history();
    }
    if let Some((tab_id, path, delimiter)) = view_actions.load_profile {
      self.tasks.load_profile(tab_id, path, delimiter);
    }
    if let Some((tab_id, pipeline_id)) = view_actions.load_versions {
      self.tasks.load_versions(tab_id, pipeline_id);
    }
    if let Some((tab_id, pipeline_id, versions)) = view_actions.save_versions {
      self.tasks.save_versions(tab_id, pipeline_id, versions);
    }
    if view_actions.graph_changed {
      self.wb.invalidate_result(active_idx);
    }
    if self.wb.view_panel.is_some() {
      self.wb.view_text_focused = view_actions.text_focused;
    }
    if appearance_changed {
      self.appearance_dirty = true;
    }
    if language_changed {
      self.wb.active_tab_mut().status = format!(
        "{} `{}`",
        t(self.language.resolve(), "settings_loaded"),
        self.fallback_delimiter
      );
    }

    // Simple-mode "Run & export": once the run succeeds, open the save dialog.
    let mut auto_export_ready: Option<String> = None;
    if let Some(tab_id) = self.auto_export_tab.clone() {
      if let Some(idx) = self.wb.tab_index(&tab_id) {
        let tab = &self.wb.tabs[idx];
        if tab.run.is_none() {
          if tab
            .result
            .as_ref()
            .is_some_and(|result| result.execution.success && !result.execution.output.is_empty())
            && !tab.exporting
          {
            auto_export_ready = Some(tab_id);
          } else {
            self.auto_export_tab = None;
          }
        }
      } else {
        self.auto_export_tab = None;
      }
    }
    if let Some(tab_id) = auto_export_ready {
      self.auto_export_tab = None;
      self.show_export_dialog(ui, &tab_id, locale);
    }

    // Keep polling while background tasks or any tab run is active.
    let any_busy = self.wb.tabs.iter().any(|tab| tab.run.is_some());
    if self.tasks.pending() > 0 || any_busy {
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
