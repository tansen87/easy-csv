//! Wide v0.8.10-style file-tool sheets and their table/stat result pages.
//!
//! CPUI's stock `dialog` is capped near 480px. These tools follow Tauri's
//! `max-w-4xl` (896px; format conversion and CatCsv are 720/896-wide) centred
//! sheets with `rounded-lg border border-border/50` section cards, a scroll
//! body, a muted footer strip, and a tool-specific result card.

use std::time::Instant;

use cpui::{FileDialog, IconName, Style, Theme, Ui};
use easycsv_core::csv::{
  CleanCharsResult, CsvDiffEntry, CsvDiffResult, CsvEncodingResult, GroupEnumerateResult,
  SeparateResult, SplitLinesResult,
};
use easycsv_core::excel_merge::ExcelMergeResult;

use crate::i18n::{Locale, t, tr};
use crate::task::SimpleToolJob;

use super::modal::{
  format_bytes, format_count, format_elapsed, stat_cells, tool_modal, tool_section,
};
use super::simple::{
  PICK_A_KEY, PICK_B_KEY, PICK_OUT_DIR_KEY, PICK_OUT_FILE_KEY, PICK_ROOTS_FILES_KEY,
  PICK_ROOTS_FOLDER_KEY, PickTarget, SimpleTool, SimpleToolOutcome, SimpleToolsState,
};

const WIDE_W: f32 = 896.0;
const COMPACT_W: f32 = 720.0;

fn field_label(ui: &mut Ui<'_>, locale: Locale, zh: &'static str, en: &'static str) {
  ui.text(tr(locale, zh, en)).text_sm().muted();
}

fn text_field(
  ui: &mut Ui<'_>,
  locale: Locale,
  zh: &'static str,
  en: &'static str,
  value: &mut String,
  disabled: bool,
) {
  field_label(ui, locale, zh, en);
  ui.text_input(value).w_fill().disabled(disabled).response();
}

fn pick_field(
  ui: &mut Ui<'_>,
  locale: Locale,
  label_key: &str,
  value: &mut String,
  target: PickTarget,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  field_label(ui, locale, t(locale, label_key), t(locale, "tool_pick_out_file_title"));
  ui.row().w_fill().gap(6).items_center().children(|ui| {
    ui.text_input(value)
      .placeholder(t(locale, "tool_pick_placeholder"))
      .w_fill()
      .disabled(disabled)
      .response();
    if ui
      .button(t(locale, "tool_pick"))
      .small()
      .outline()
      .disabled(disabled)
      .clicked()
    {
      *pick = Some(target);
    }
  });
}

fn select_field(
  ui: &mut Ui<'_>,
  locale: Locale,
  zh: &'static str,
  en: &'static str,
  value: &mut String,
  options: &[(String, String)],
  disabled: bool,
) -> bool {
  field_label(ui, locale, zh, en);
  ui.select(value, options)
    .w_fill()
    .disabled(disabled)
    .changed()
}

fn encoding_options() -> Vec<(String, String)> {
  ["utf-8", "gbk", "gb18030", "utf-16le", "utf-16be", "latin1"]
    .iter()
    .map(|value| (value.to_string(), value.to_string()))
    .collect()
}

fn dialog_width(tool: SimpleTool) -> f32 {
  match tool {
    SimpleTool::CatCsv => COMPACT_W,
    _ => WIDE_W,
  }
}

fn zh(locale: Locale) -> bool {
  locale == Locale::Zh
}

/// Render the active simple-tool sheet; returns `(tool_id, job)` when the user
/// starts a run.
pub fn render_simple_dialog(
  ui: &mut Ui<'_>,
  state: &mut SimpleToolsState,
  locale: Locale,
) -> Option<(String, SimpleToolJob)> {
  let tool = state.active?;
  let key = tool.dialog_key();
  if !ui.is_dialog_open(&key) {
    return None;
  }
  let theme = ui.theme().clone();
  let mut pick: Option<PickTarget> = None;
  let mut close_clicked = false;
  let mut run_clicked = false;
  let mut clear_roots = false;
  let mut remove_root: Option<usize> = None;
  let mut clear_result = false;
  let mut open_path: Option<String> = None;
  let footer_note = footer_note(tool, state, locale);
  let scroll_to_end = std::mem::take(&mut state.scroll_to_result);
  let is_csv_diff_done = tool == SimpleTool::CsvDiff
    && matches!(state.result.as_ref(), Some(Ok(SimpleToolOutcome::CsvDiff(_))));
  let running = state.running;
  let title = t(locale, tool.title_key()).to_string();
  let width = dialog_width(tool);

  let closed = tool_modal(
    ui,
    &key,
    locale,
    &title,
    width,
    0.85,
    720.0,
    !running,
    scroll_to_end,
    |ui| {
      if tool != SimpleTool::CsvDiff || !is_csv_diff_done {
        ui.text(t(locale, tool.subtitle_key()))
          .text_size(11.5)
          .text_color(theme.muted_foreground);
      }
      let disabled = running;
      match tool {
        SimpleTool::MergeExcel => {
          render_merge_form(ui, &theme, state, locale, &mut pick, &mut clear_roots, &mut remove_root, disabled);
        }
        SimpleTool::Separate => {
          render_separate_form(ui, &theme, state, locale, &mut pick, disabled);
        }
        SimpleTool::SplitLines => {
          render_split_form(ui, &theme, state, locale, &mut pick, disabled);
        }
        SimpleTool::Encoding => {
          render_encoding_form(ui, &theme, state, locale, &mut pick, disabled);
        }
        SimpleTool::CsvDiff => {
          if !is_csv_diff_done {
            render_diff_form(ui, &theme, state, locale, &mut pick, disabled);
          }
        }
        SimpleTool::Clean => {
          render_clean_form(ui, &theme, state, locale, &mut pick, disabled);
        }
        SimpleTool::GroupEnum => {
          render_group_form(ui, &theme, state, locale, &mut pick, disabled);
        }
        SimpleTool::BatchSearch => {
          render_batch_form(ui, &theme, state, locale, &mut pick, disabled);
        }
        SimpleTool::CatCsv => {
          render_cat_form(ui, &theme, state, locale, &mut pick, &mut clear_roots, &mut remove_root, disabled);
        }
      }

      if running {
        let elapsed = state
          .started_at
          .map(|started| started.elapsed().as_secs_f32())
          .unwrap_or(0.0);
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          let _ = ui.spinner();
          ui.text(format!("{} · {:.1}s", t(locale, "tool_running"), elapsed))
            .text_sm()
            .muted();
        });
      }
      if let Some(error) = &state.error {
        ui.container(
          Style::row()
            .w_fill()
            .p(10.0)
            .rounded(6.0)
            .bg(theme.danger.alpha(0.10)),
        )
        .children(|ui| {
          ui.text(error.clone()).text_sm().text_color(theme.danger);
        });
      }

      if tool == SimpleTool::CsvDiff && is_csv_diff_done {
        if let Some(Ok(SimpleToolOutcome::CsvDiff(result))) = &state.result {
          render_diff_result(ui, &theme, state, locale, result, &mut clear_result);
        }
      } else {
        render_result_card(
          ui,
          &theme,
          state,
          tool,
          locale,
          &mut clear_result,
          &mut open_path,
        );
      }
    },
    |ui| {
      ui.row().w_fill().gap(8).items_center().children(|ui| {
        if !footer_note.is_empty() {
          ui.text(footer_note.clone())
            .text_size(11.0)
            .text_color(theme.muted_foreground);
        }
        ui.spacer();
        if ui
          .button(t(locale, "convert_close"))
          .small()
          .outline()
          .disabled(running)
          .clicked()
        {
          close_clicked = true;
        }
        if !is_csv_diff_done
          && ui
            .button(t(locale, "tool_run"))
            .primary()
            .loading(running)
            .disabled(running)
            .clicked()
        {
          run_clicked = true;
        }
      });
    },
  );

  if clear_result {
    state.result = None;
    state.error = None;
  }
  if clear_roots {
    state.roots.clear();
  }
  if let Some(index) = remove_root {
    if index < state.roots.len() {
      state.roots.remove(index);
    }
  }
  if let Some(path) = open_path {
    state.open_request = Some(path);
  }
  if closed {
    return None;
  }
  if let Some(target) = pick {
    match target {
      PickTarget::InputA | PickTarget::InputB => {
        ui.show_file_dialog(
          if target == PickTarget::InputA {
            PICK_A_KEY
          } else {
            PICK_B_KEY
          },
          FileDialog::open_file()
            .title(t(locale, tool.title_key()))
            .filter(
              "CSV / Excel / Data",
              &["csv", "tsv", "txt", "xlsx", "xls", "xlsm", "xlsb", "ods"],
            ),
        );
      }
      PickTarget::RootsFiles => {
        let is_cat = tool == SimpleTool::CatCsv;
        ui.show_file_dialog(
          PICK_ROOTS_FILES_KEY,
          FileDialog::open_files()
            .title(t(locale, if is_cat { "tool_cat_csv" } else { "tool_merge_sources" }))
            .filter(
              if is_cat { "CSV" } else { "Excel" },
              if is_cat {
                &["csv"][..]
              } else {
                &["xlsx", "xls", "xlsm", "xlsb", "ods"][..]
              },
            ),
        );
      }
      PickTarget::RootsFolder | PickTarget::OutDir => {
        ui.show_file_dialog(
          if target == PickTarget::OutDir {
            PICK_OUT_DIR_KEY
          } else {
            PICK_ROOTS_FOLDER_KEY
          },
          FileDialog::open_folder().title(t(locale, tool.title_key())),
        );
      }
      PickTarget::OutPath => {
        ui.show_file_dialog(
          PICK_OUT_FILE_KEY,
          FileDialog::save_file().title(t(locale, "tool_pick_out_file_title")),
        );
      }
    }
  }
  if close_clicked {
    ui.close_dialog(&key);
  }
  if run_clicked && !state.running {
    match state.build_job(locale) {
      Ok((tool_id, job)) => {
        state.running = true;
        state.started_at = Some(Instant::now());
        state.result = None;
        state.error = None;
        return Some((tool_id, job));
      }
      Err(message) => {
        if !message.is_empty() {
          state.error = Some(message);
        }
      }
    }
  }
  None
}

fn footer_note(tool: SimpleTool, state: &SimpleToolsState, locale: Locale) -> String {
  if state.running {
    return t(locale, "tool_running").to_string();
  }
  match tool {
    SimpleTool::MergeExcel => {
      if state.roots.is_empty() {
        tr(locale, "请先添加要合并的 Excel 工作簿", "Add Excel workbooks to merge").to_string()
      } else {
        format!(
          "{} · {}",
          state.roots.len(),
          tr(locale, "个来源", "sources")
        )
      }
    }
    SimpleTool::Encoding => format!(
      "{} → {}",
      if state.source_encoding.is_empty() { "utf-8" } else { &state.source_encoding },
      if state.target_encoding.is_empty() { "gbk" } else { &state.target_encoding }
    ),
    SimpleTool::SplitLines => format!(
      "{} {}",
      state.lines_per_file,
      tr(locale, "行 / 文件", "rows / file")
    ),
    SimpleTool::Separate => {
      let delimiter = if state.delimiter.is_empty() { "," } else { &state.delimiter };
      format!("{}: {}", tr(locale, "分隔符", "Delimiter"), delimiter)
    }
    SimpleTool::CsvDiff => tr(
      locale,
      "按关键列对齐比较两个 CSV",
      "Compare two CSV files by key columns",
    )
    .to_string(),
    SimpleTool::Clean => tr(
      locale,
      "按规则清理特殊字符并保存为新文件",
      "Clean special characters into a new file",
    )
    .to_string(),
    SimpleTool::GroupEnum => format!(
      "{} → {}",
      state.group_column.trim(),
      state.index_column.trim()
    ),
    SimpleTool::BatchSearch => format!(
      "{}: {}",
      tr(locale, "按列值批量导出", "Export by column value"),
      state.batch_column.trim()
    ),
    SimpleTool::CatCsv => format!(
      "{} · {}",
      state.roots.len(),
      tr(locale, "个来源", "sources")
    ),
  }
}

fn add_root_bar(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  clear_roots: &mut bool,
  remove_root: &mut Option<usize>,
  disabled: bool,
  is_cat: bool,
  list_height: f32,
) {
  ui.row().w_fill().gap(6).items_center().children(|ui| {
    if ui
      .button(t(locale, "convert_add_files"))
      .small()
      .outline()
      .disabled(disabled)
      .clicked()
    {
      *pick = Some(PickTarget::RootsFiles);
    }
    if ui
      .button(t(locale, "convert_add_folder"))
      .small()
      .outline()
      .disabled(disabled)
      .clicked()
    {
      *pick = Some(PickTarget::RootsFolder);
    }
    if ui
      .checkbox(&mut state.recursive, t(locale, "convert_recursive"))
      .disabled(disabled)
      .changed()
    {
      // Recursive only affects the next scan; the list stays as picked.
    }
    ui.spacer();
    if !state.roots.is_empty()
      && !disabled
      && ui
        .button(t(locale, "convert_clear"))
        .small()
        .outline()
        .clicked()
    {
      *clear_roots = true;
    }
  });
  if state.roots.is_empty() {
    ui.container(
      Style::row()
        .w_fill()
        .h(list_height.min(56.0))
        .items_center()
        .justify_center()
        .rounded(6.0)
        .border(1.0, theme.border.alpha(0.5))
        .bg(theme.background.alpha(0.5)),
    )
    .children(|ui| {
      ui.text(t(locale, "merge_no_sources"))
        .text_size(11.5)
        .text_color(theme.muted_foreground);
    });
  } else {
    ui.scroll()
      .w_fill()
      .h(list_height)
      .p(4.0)
      .gap(2.0)
      .rounded(6.0)
      .border(1.0, theme.border.alpha(0.5))
      .bg(theme.background.alpha(0.5))
      .children(|ui| {
        for (index, root) in state.roots.iter().enumerate() {
          ui.row().w_fill().gap(6).items_center().children(|ui| {
            ui.text(root.clone()).text_sm();
            ui.spacer();
            if !disabled && ui.button("×").small().outline().clicked() {
              *remove_root = Some(index);
            }
          });
        }
      });
  }
  let count_text = if is_cat {
    format!(
      "{} {}",
      state.roots.len(),
      tr(locale, "个已选来源", "sources selected")
    )
  } else {
    format!(
      "{} {}",
      state.roots.len(),
      tr(locale, "个文件 / 文件夹", "files / folders")
    )
  };
  ui.text(count_text)
    .text_size(11.0)
    .text_color(theme.muted_foreground);
}

fn output_path_row(
  ui: &mut Ui<'_>,
  state: &SimpleToolsState,
  out: &mut String,
  pick: &mut Option<PickTarget>,
  target: PickTarget,
  locale: Locale,
  disabled: bool,
) {
  ui.row().w_fill().gap(6).items_center().children(|ui| {
    ui.text_input(out)
      .placeholder(state.suggested_output())
      .w_fill()
      .disabled(disabled)
      .response();
    if ui
      .button(t(locale, "tool_pick"))
      .small()
      .outline()
      .disabled(disabled)
      .clicked()
    {
      *pick = Some(target);
    }
  });
}

fn render_merge_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  clear_roots: &mut bool,
  remove_root: &mut Option<usize>,
  disabled: bool,
) {
  tool_section(
    ui,
    theme,
    Some(1),
    tr(locale, "工作簿", "Workbooks"),
    |ui| {
      add_root_bar(ui, theme, state, locale, pick, clear_roots, remove_root, disabled, false, 112.0);
    },
  );
  tool_section(
    ui,
    theme,
    Some(2),
    tr(locale, "工作表与对齐", "Sheets & alignment"),
    |ui| {
      let shape_options = vec![
        ("single".to_string(), t(locale, "merge_shape_single").to_string()),
        ("by_sheet".to_string(), t(locale, "merge_shape_by_sheet").to_string()),
        ("multi_sheet".to_string(), t(locale, "merge_shape_multi_sheet").to_string()),
      ];
      select_field(ui, locale, "输出形态", "Output shape", &mut state.output_shape, &shape_options, disabled);
      let sheet_options = vec![
        ("first".to_string(), t(locale, "merge_sheet_first").to_string()),
        ("all".to_string(), t(locale, "merge_sheet_all").to_string()),
        ("name".to_string(), t(locale, "merge_sheet_name").to_string()),
      ];
      select_field(ui, locale, "工作表范围", "Sheet mode", &mut state.sheet_mode, &sheet_options, disabled);
      if state.sheet_mode == "name" {
        text_field(ui, locale, "Sheet 名称", "Sheet name", &mut state.sheet_name, disabled);
      }
      if state.output_shape == "by_sheet" {
        text_field(ui, locale, "输出 Sheet 名称", "Output sheet names", &mut state.sheet_filter, disabled);
      }
      let align_options = vec![
        ("union".to_string(), t(locale, "merge_align_union").to_string()),
        ("strict".to_string(), t(locale, "merge_align_strict").to_string()),
      ];
      select_field(ui, locale, "列对齐方式", "Column alignment", &mut state.align, &align_options, disabled);
    },
  );
  tool_section(
    ui,
    theme,
    Some(3),
    tr(locale, "输出", "Output"),
    |ui| {
      if state.output_shape != "multi_sheet" {
        let format_options = vec![
          ("xlsx".to_string(), "XLSX".to_string()),
          ("csv".to_string(), "CSV".to_string()),
        ];
        select_field(ui, locale, "输出格式", "Output format", &mut state.output_format, &format_options, disabled);
      }
      field_label(
        ui,
        locale,
        if state.output_shape == "by_sheet" { "输出目录" } else { "输出文件" },
        if state.output_shape == "by_sheet" { "Output folder" } else { "Output file" },
      );
      let mut out = state.out_path.clone();
      output_path_row(
        ui,
        state,
        &mut out,
        pick,
        if state.output_shape == "by_sheet" { PickTarget::OutDir } else { PickTarget::OutPath },
        locale,
        disabled,
      );
      state.out_path = out;
    },
  );
}

fn render_separate_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "输入文件", "Input file"), |ui| {
    let mut file = state.input_a.clone();
    pick_field(ui, locale, "tool_input_file", &mut file, PickTarget::InputA, pick, disabled);
    state.input_a = file;
  });
  tool_section(ui, theme, Some(2), tr(locale, "分列规则", "Split rules"), |ui| {
    text_field(ui, locale, "分隔符", "Delimiter", &mut state.delimiter, disabled);
    text_field(ui, locale, "预期列数", "Expected columns", &mut state.expected_columns, disabled);
    text_field(ui, locale, "跳过行数", "Skip rows", &mut state.skiprows, disabled);
    ui.checkbox(&mut state.no_headers, t(locale, "tool_no_headers")).disabled(disabled).changed();
  });
  tool_section(ui, theme, Some(3), tr(locale, "输出位置", "Output"), |ui| {
    pick_field(ui, locale, "tool_out_dir_optional", &mut state.out_path, PickTarget::OutDir, pick, disabled);
  });
}

fn render_split_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "输入文件", "Input file"), |ui| {
    let mut file = state.input_a.clone();
    pick_field(ui, locale, "tool_input_file", &mut file, PickTarget::InputA, pick, disabled);
    state.input_a = file;
  });
  tool_section(ui, theme, Some(2), tr(locale, "拆分规则", "Split rules"), |ui| {
    text_field(ui, locale, "每个文件的行数", "Rows per file", &mut state.lines_per_file, disabled);
    ui.checkbox(&mut state.no_headers, t(locale, "tool_no_headers")).disabled(disabled).changed();
  });
  tool_section(ui, theme, Some(3), tr(locale, "输出位置", "Output"), |ui| {
    pick_field(ui, locale, "tool_out_dir_optional", &mut state.out_path, PickTarget::OutDir, pick, disabled);
  });
}

fn render_encoding_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "输入文件", "Input file"), |ui| {
    let mut file = state.input_a.clone();
    pick_field(ui, locale, "tool_input_file", &mut file, PickTarget::InputA, pick, disabled);
    state.input_a = file;
  });
  tool_section(ui, theme, Some(2), tr(locale, "编码", "Encoding"), |ui| {
    let options = encoding_options();
    select_field(ui, locale, "源编码", "Source encoding", &mut state.source_encoding, &options, disabled);
    select_field(ui, locale, "目标编码", "Target encoding", &mut state.target_encoding, &options, disabled);
  });
  tool_section(ui, theme, Some(3), tr(locale, "输出文件", "Output file"), |ui| {
    let mut out = state.out_path.clone();
    field_label(ui, locale, "输出文件", "Output file");
    output_path_row(ui, state, &mut out, pick, PickTarget::OutPath, locale, disabled);
    state.out_path = out;
  });
}

fn render_diff_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "选择要对比的两个文件", "Files to compare"), |ui| {
    let mut a = state.input_a.clone();
    let mut b = state.input_b.clone();
    pick_field(ui, locale, "tool_file_a", &mut a, PickTarget::InputA, pick, disabled);
    pick_field(ui, locale, "tool_file_b", &mut b, PickTarget::InputB, pick, disabled);
    state.input_a = a;
    state.input_b = b;
  });
  tool_section(ui, theme, Some(2), tr(locale, "对比规则", "Comparison"), |ui| {
    text_field(ui, locale, "分隔符", "Delimiter", &mut state.delimiter, disabled);
    text_field(ui, locale, "关键列索引", "Key column indexes", &mut state.key_columns, disabled);
  });
}

fn render_clean_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "输入与输出", "Input & output"), |ui| {
    let mut file = state.input_a.clone();
    pick_field(ui, locale, "tool_input_file", &mut file, PickTarget::InputA, pick, disabled);
    state.input_a = file;
    let mut out = state.out_path.clone();
    field_label(ui, locale, "输出文件", "Output file");
    output_path_row(ui, state, &mut out, pick, PickTarget::OutPath, locale, disabled);
    state.out_path = out;
  });
  tool_section(ui, theme, Some(2), tr(locale, "清洗规则", "Clean rules"), |ui| {
    ui.row().w_fill().gap(12.0).children(|ui| {
      ui.column().w_fill().gap(6.0).children(|ui| {
        ui.checkbox(&mut state.remove_cr, t(locale, "clean_remove_cr")).disabled(disabled).changed();
        ui.checkbox(&mut state.merge_blank_lines, t(locale, "clean_merge_blank_lines")).disabled(disabled).changed();
        ui.checkbox(&mut state.tab_to_space, t(locale, "clean_tab_to_space")).disabled(disabled).changed();
      });
      ui.column().w_fill().gap(6.0).children(|ui| {
        ui.checkbox(&mut state.remove_quotes, t(locale, "clean_remove_quotes")).disabled(disabled).changed();
        ui.checkbox(&mut state.merge_quoted_newlines, t(locale, "clean_merge_quoted_newlines")).disabled(disabled).changed();
        ui.checkbox(&mut false, tr(locale, "保留原文件不变", "Keep source file untouched")).disabled(true).changed();
      });
    });
    text_field(ui, locale, "自定义字符", "Custom characters", &mut state.custom_chars, disabled);
  });
}

fn render_group_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "输入文件", "Input file"), |ui| {
    let mut file = state.input_a.clone();
    pick_field(ui, locale, "tool_input_file", &mut file, PickTarget::InputA, pick, disabled);
    state.input_a = file;
  });
  tool_section(ui, theme, Some(2), tr(locale, "分组与序号", "Grouping & index"), |ui| {
    text_field(ui, locale, "分组列", "Group column", &mut state.group_column, disabled);
    text_field(ui, locale, "序号列名", "Index column", &mut state.index_column, disabled);
    text_field(ui, locale, "分隔符", "Delimiter", &mut state.delimiter, disabled);
    text_field(ui, locale, "跳过行数", "Skip rows", &mut state.skiprows, disabled);
    ui.checkbox(&mut state.sorted, t(locale, "group_sorted")).disabled(disabled).changed();
  });
  tool_section(ui, theme, Some(3), tr(locale, "输出位置", "Output"), |ui| {
    pick_field(ui, locale, "tool_out_dir_optional", &mut state.out_path, PickTarget::OutDir, pick, disabled);
  });
}

fn render_batch_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "输入文件", "Input file"), |ui| {
    let mut file = state.input_a.clone();
    pick_field(ui, locale, "tool_input_file", &mut file, PickTarget::InputA, pick, disabled);
    state.input_a = file;
    text_field(ui, locale, "分隔符", "Delimiter", &mut state.delimiter, disabled);
  });
  tool_section(ui, theme, Some(2), tr(locale, "筛选条件", "Filter"), |ui| {
    text_field(ui, locale, "筛选列", "Column", &mut state.batch_column, disabled);
    let is_zh = zh(locale);
    let type_options = vec![
      ("text".to_string(), if is_zh { "文本匹配".into() } else { "Text match".to_string() }),
      ("number".to_string(), if is_zh { "数值比较".into() } else { "Number compare".to_string() }),
    ];
    select_field(ui, locale, "筛选类型", "Match type", &mut state.batch_filter_type, &type_options, disabled);
    if state.batch_filter_type == "number" {
      let options = vec![
        ("equals".to_string(), "=".to_string()),
        ("not_equals".to_string(), "≠".to_string()),
        ("greater_than".to_string(), ">".to_string()),
        ("greater_or_equal".to_string(), "≥".to_string()),
        ("less_than".to_string(), "<".to_string()),
        ("less_or_equal".to_string(), "≤".to_string()),
      ];
      select_field(ui, locale, "比较符号", "Operator", &mut state.batch_number_operator, &options, disabled);
    } else {
      let options: Vec<(String, String)> = [
        ("equals", "等于", "Equals"),
        ("not_equals", "不等于", "Not equals"),
        ("contains", "包含", "Contains"),
        ("not_contains", "不包含", "Not contains"),
        ("starts_with", "以…开头", "Starts with"),
        ("not_starts_with", "不以…开头", "Not starts with"),
        ("ends_with", "以…结尾", "Ends with"),
        ("not_ends_with", "不以…结尾", "Not ends with"),
        ("regex", "正则", "Regex"),
        ("is_null", "为空", "Is empty"),
        ("is_not_null", "不为空", "Is not empty"),
      ]
      .into_iter()
      .map(|(id, zh_label, en_label)| (id.to_string(), if is_zh { zh_label } else { en_label }.to_string()))
      .collect();
      select_field(ui, locale, "文本匹配方式", "Text operator", &mut state.batch_text_operator, &options, disabled);
      ui.checkbox(
        &mut state.batch_case_insensitive,
        if is_zh { "忽略大小写" } else { "Case insensitive" },
      )
      .disabled(disabled)
      .changed();
    }
    let value_options = vec![
      ("manual".to_string(), if is_zh { "手动输入".into() } else { "Manual values".to_string() }),
      ("column".to_string(), if is_zh { "从列提取唯一值".into() } else { "From column".to_string() }),
    ];
    select_field(ui, locale, "筛选值来源", "Value source", &mut state.batch_value_mode, &value_options, disabled);
    if state.batch_value_mode == "column" {
      text_field(ui, locale, "提取列", "Extract column", &mut state.batch_extract_column, disabled);
    } else if state.batch_text_operator != "is_null" && state.batch_text_operator != "is_not_null" {
      field_label(ui, locale, "筛选值", "Values");
      ui.text_input(&mut state.batch_manual_values)
        .placeholder(t(locale, "batch_values_placeholder"))
        .multiline(4)
        .w_fill()
        .disabled(disabled)
        .response();
    }
  });
  tool_section(ui, theme, Some(3), tr(locale, "输出目录", "Output folder"), |ui| {
    let mut out = state.out_path.clone();
    output_path_row(ui, state, &mut out, pick, PickTarget::OutDir, locale, disabled);
    state.out_path = out;
  });
}

fn render_cat_form(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &mut SimpleToolsState,
  locale: Locale,
  pick: &mut Option<PickTarget>,
  clear_roots: &mut bool,
  remove_root: &mut Option<usize>,
  disabled: bool,
) {
  tool_section(ui, theme, Some(1), tr(locale, "来源 CSV", "Source CSV files"), |ui| {
    add_root_bar(ui, theme, state, locale, pick, clear_roots, remove_root, disabled, true, 128.0);
  });
  tool_section(ui, theme, Some(2), tr(locale, "输出", "Output"), |ui| {
    let mut out = state.out_path.clone();
    field_label(ui, locale, "输出文件", "Output file");
    output_path_row(ui, state, &mut out, pick, PickTarget::OutPath, locale, disabled);
    state.out_path = out;
    ui.checkbox(&mut state.cat_union, t(locale, "tool_cat_union")).disabled(disabled).changed();
  });
}

/// Shared result card chrome: success title + elapsed, then body.
fn result_card(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  elapsed_ms: u64,
  body: impl FnOnce(&mut Ui<'_>),
) {
  tool_section(ui, theme, None, "", |ui| {
    ui.row().w_fill().gap(8.0).items_center().children(|ui| {
      ui.container(
        Style::row()
          .w(8.0)
          .h(8.0)
          .rounded(4.0)
          .bg(theme.success),
      )
      .children(|_| {});
      ui.text(tr(locale, "运行完成", "Completed"))
        .font_medium()
        .text_size(12.5)
        .text_color(theme.success);
      ui.text(format!(
        "· {} {}",
        t(locale, "tool_result_elapsed"),
        format_elapsed(elapsed_ms)
      ))
      .text_size(11.5)
      .text_color(theme.muted_foreground);
    });
    body(ui);
  });
}

fn path_line(ui: &mut Ui<'_>, theme: &Theme, path: &str) {
  ui.container(Style::column().w_fill())
    .children(|ui| {
      ui.text(path.to_string())
        .w_fill()
        .text_size(11.5)
        .text_color(theme.muted_foreground);
    });
}

fn result_actions(
  ui: &mut Ui<'_>,
  _theme: &Theme,
  locale: Locale,
  open_target: Option<&str>,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  ui.row().w_fill().gap(8.0).items_center().children(|ui| {
    ui.spacer();
    if let Some(path) = open_target {
      if ui
        .button(tr(locale, "打开位置", "Open location"))
        .small()
        .outline()
        .disabled(path.trim().is_empty())
        .clicked()
      {
        *open_path = Some(path.to_string());
      }
    }
    if ui
      .button(tr(locale, "清除结果", "Clear result"))
      .small()
      .outline()
      .clicked()
    {
      *clear_result = true;
    }
  });
}

fn pending_result(ui: &mut Ui<'_>, theme: &Theme, locale: Locale) {
  tool_section(ui, theme, None, "", |ui| {
    ui.text(tr(
      locale,
      "运行后在此显示详细结果。",
      "Detailed results appear here after running.",
    ))
    .text_size(11.5)
    .text_color(theme.muted_foreground);
  });
}

fn render_result_card(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &SimpleToolsState,
  tool: SimpleTool,
  locale: Locale,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  let Some(result) = &state.result else {
    pending_result(ui, theme, locale);
    return;
  };
  let outcome = match result {
    Ok(outcome) => outcome,
    Err(error) => {
      tool_section(ui, theme, None, "", |ui| {
        ui.text(format!("{}: {}", t(locale, "tool_failed"), error))
          .text_size(11.5)
          .text_color(theme.danger);
      });
      return;
    }
  };
  match outcome {
    SimpleToolOutcome::Merge(result) => render_merge_result(ui, theme, locale, result, clear_result, open_path),
    SimpleToolOutcome::Separate(result) => render_separate_result(
      ui,
      theme,
      locale,
      result,
      &state.delimiter,
      clear_result,
      open_path,
    ),
    SimpleToolOutcome::SplitLines(result) => render_split_result(ui, theme, locale, result, clear_result, open_path),
    SimpleToolOutcome::Encoding(result) => render_encoding_result(ui, theme, state, locale, result, clear_result, open_path),
    SimpleToolOutcome::CsvDiff(result) => {
      let _ = tool;
      render_diff_result_summary(ui, theme, locale, result, clear_result);
    }
    SimpleToolOutcome::Clean(result) => render_clean_result(ui, theme, locale, result, clear_result, open_path),
    SimpleToolOutcome::GroupEnum(result) => render_group_result(ui, theme, locale, result, clear_result, open_path),
    SimpleToolOutcome::Text(text) => {
      tool_section(ui, theme, None, "", |ui| {
        for line in text.lines() {
          ui.text(line.to_string())
            .text_size(12.0)
            .text_color(theme.foreground);
        }
        ui.row().w_fill().items_center().children(|ui| {
          ui.spacer();
          if ui
            .button(tr(locale, "清除结果", "Clear result"))
            .small()
            .outline()
            .clicked()
          {
            *clear_result = true;
          }
        });
      });
    }
  }
}

fn render_merge_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &ExcelMergeResult,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  result_card(ui, theme, locale, result.elapsed_ms, |ui| {
    stat_cells(
      ui,
      theme,
      &[
        (
          tr(locale, "来源文件", "Source files").to_string(),
          format_count(result.source_file_count),
        ),
        (
          t(locale, "tool_result_sheets").to_string(),
          format_count(result.sheet_count),
        ),
        (
          t(locale, "tool_result_rows").to_string(),
          format_count(result.total_rows),
        ),
        (
          tr(locale, "输出格式", "Output format").to_string(),
          result.output_format.to_uppercase(),
        ),
      ],
    );
    // Header columns as a one-line strip (columns are a table header summary).
    ui.container(
      Style::row()
        .w_fill()
        .gap(6.0)
        .items_center(),
    )
    .children(|ui| {
      ui.text(tr(locale, "表头列", "Columns"))
        .text_size(11.0)
        .text_color(theme.muted_foreground);
      ui.text(if result.header.is_empty() { "—".to_string() } else { result.header.join(", ") })
        .text_size(11.5)
        .text_color(theme.foreground);
    });
    if result.outputs.len() > 1 {
      let names: Vec<String> = result
        .outputs
        .iter()
        .take(5)
        .filter_map(|output| {
          std::path::Path::new(&output.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
        })
        .collect();
      let extra = result.outputs.len().saturating_sub(5);
      let mut list = names.join(", ");
      if extra > 0 {
        list.push_str(&format!(" … (+{extra})"));
      }
      ui.text(format!("{}: {list}", tr(locale, "输出文件", "Output files")))
        .w_fill()
        .text_size(11.5)
        .text_color(theme.muted_foreground);
    }
    path_line(ui, theme, &result.output_path);
    if !result.skipped.is_empty()
      || !result.warnings.is_empty()
      || result.union_summary.is_some()
      || !result.name_mappings.is_empty()
    {
      ui.container(
        Style::column()
          .w_fill()
          .p(8.0)
          .gap(3.0)
          .rounded(6.0)
          .bg(theme.warning.alpha(0.10)),
      )
      .children(|ui| {
        for entry in result.skipped.iter().take(6) {
          ui.text(format!("{}: {entry}", t(locale, "tool_result_skipped")))
            .text_size(11.5)
            .text_color(theme.warning);
        }
        for entry in result.warnings.iter().take(6) {
          ui.text(format!("{}: {entry}", t(locale, "tool_result_warnings")))
            .text_size(11.5)
            .text_color(theme.warning);
        }
        for (original, final_name) in result.name_mappings.iter().take(6) {
          ui.text(format!(
            "{}: {original} → {final_name}",
            tr(locale, "列已重命名", "Column renamed")
          ))
          .text_size(11.5)
          .text_color(theme.warning);
        }
        if let Some(union) = &result.union_summary {
          for coverage in union.not_in_all_parts.iter().take(8) {
            ui.text(format!(
              "{}: {} ({}/{})",
              tr(locale, "未在所有来源出现", "Column missing in some sources"),
              coverage.column,
              coverage.present_in,
              coverage.total
            ))
            .text_size(11.5)
            .text_color(theme.warning);
          }
          for (a, b) in union.near_duplicate_columns.iter().take(6) {
            ui.text(format!(
              "{}: {a} / {b}",
              tr(locale, "近似重复列", "Near-duplicate columns")
            ))
            .text_size(11.5)
            .text_color(theme.warning);
          }
        }
      });
    }
    result_actions(ui, theme, locale, Some(&result.output_path), clear_result, open_path);
  });
}

fn render_separate_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &SeparateResult,
  delimiter: &str,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  let delimiter_label = if delimiter.is_empty() {
    ","
  } else if delimiter == "\\t" || delimiter == "\t" {
    "Tab"
  } else {
    delimiter
  };
  result_card(ui, theme, locale, result.elapsed_ms, |ui| {
    stat_cells(
      ui,
      theme,
      &[
        (t(locale, "tool_result_good").to_string(), format_count(result.good_rows)),
        (t(locale, "tool_result_bad").to_string(), format_count(result.bad_rows)),
        (
          tr(locale, "预期列数", "Expected columns").to_string(),
          format_count(result.expected_columns),
        ),
        (
          tr(locale, "分隔符", "Delimiter").to_string(),
          delimiter_label.to_string(),
        ),
      ],
    );
    // Two-row table: which output file holds good / bad rows.
    ui.container(
      Style::column()
        .w_fill()
        .rounded(6.0)
        .border(1.0, theme.border.alpha(0.5)),
    )
    .children(|ui| {
      for (label, path) in [
        (t(locale, "tool_result_good"), &result.good_path),
        (t(locale, "tool_result_bad"), &result.bad_path),
      ] {
        ui.row().w_fill().gap(8.0).p(7.0).items_center().children(|ui| {
          ui.container(Style::row().w(64.0)).children(|ui| {
            ui.text(label.to_string())
              .text_size(11.0)
              .font_medium()
              .text_color(theme.foreground);
          });
          ui.container(Style::row().w_fill()).children(|ui| {
            ui.text(path.clone()).text_size(11.5).text_color(theme.muted_foreground);
          });
        });
      }
    });
    result_actions(ui, theme, locale, Some(&result.good_path), clear_result, open_path);
  });
}

fn render_split_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &SplitLinesResult,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  result_card(ui, theme, locale, result.elapsed_ms, |ui| {
    stat_cells(
      ui,
      theme,
      &[
        (t(locale, "tool_result_files").to_string(), format_count(result.file_count)),
        (t(locale, "tool_result_rows").to_string(), format_count(result.total_rows)),
        (
          tr(locale, "每个文件行数", "Rows / file").to_string(),
          format_count(result.lines_per_file),
        ),
        (
          tr(locale, "复制表头", "Header copied").to_string(),
          if result.header_written { "✓".to_string() } else { "—".to_string() },
        ),
      ],
    );
    ui.container(
      Style::column()
        .w_fill()
        .h(104.0)
        .p(8.0)
        .gap(3.0)
        .rounded(6.0)
        .border(1.0, theme.border.alpha(0.5)),
    )
    .children(|ui| {
      ui.scroll().w_fill().h_fill().gap(2.0).children(|ui| {
        ui.text(result.output_dir.clone())
          .text_size(11.5)
          .text_color(theme.muted_foreground);
        for path in result.output_paths.iter().take(5) {
          let name = std::path::Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.clone());
          ui.row().w_fill().gap(6.0).items_center().children(|ui| {
            ui.text("├").text_size(11.0).text_color(theme.muted_foreground.alpha(0.6));
            ui.text(name).text_size(11.5).text_color(theme.foreground);
          });
        }
      });
    });
    result_actions(ui, theme, locale, Some(&result.output_dir), clear_result, open_path);
  });
}

fn render_encoding_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &SimpleToolsState,
  locale: Locale,
  result: &CsvEncodingResult,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  result_card(ui, theme, locale, result.elapsed_ms, |ui| {
    ui.row().w_fill().gap(8.0).items_center().children(|ui| {
      for (index, value) in [state.source_encoding.as_str(), state.target_encoding.as_str()].iter().enumerate() {
        if index == 1 {
          ui.text("→").text_size(12.0).text_color(theme.muted_foreground);
        }
        ui.container(
          Style::row()
            .h(24.0)
            .px(8.0)
            .items_center()
            .rounded(5.0)
            .border(1.0, theme.border.alpha(0.6)),
        )
        .children(|ui| {
          ui.text(if value.is_empty() { "—" } else { value }.to_string())
            .mono()
            .text_size(11.5)
            .text_color(theme.foreground);
        });
      }
    });
    stat_cells(
      ui,
      theme,
      &[
        (t(locale, "tool_result_bytes").to_string(), format!("{} → {}", format_bytes(result.bytes_read), format_bytes(result.bytes_written))),
        (t(locale, "tool_result_elapsed").to_string(), format_elapsed(result.elapsed_ms)),
        (t(locale, "tool_result_output").to_string(), format!("{}", std::path::Path::new(&result.output_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())),
      ],
    );
    path_line(ui, theme, &result.output_path);
    result_actions(ui, theme, locale, Some(&result.output_path), clear_result, open_path);
  });
}

fn diff_mark(status: &str) -> (&'static str, &'static str, &'static str) {
  match status {
    "added" => ("+", "新增", "Added"),
    "removed" => ("−", "缺失", "Removed"),
    "modified" => ("~", "修改", "Modified"),
    _ => ("=", "相同", "Equal"),
  }
}

fn render_diff_legend(ui: &mut Ui<'_>, theme: &Theme, locale: Locale, result: &CsvDiffResult) {
  ui.row().w_fill().gap(14.0).items_center().children(|ui| {
    for (status, count) in [
      ("added", result.added_count),
      ("removed", result.removed_count),
      ("modified", result.modified_count),
      ("equal", result.equal_count),
    ] {
      let (mark, zh_label, en_label) = diff_mark(status);
      let color = match status {
        "added" => theme.success,
        "removed" => theme.danger,
        "modified" => theme.warning,
        _ => theme.muted_foreground,
      };
      ui.row().gap(4.0).items_center().children(|ui| {
        ui.text(mark).mono().text_size(11.0).text_color(color);
        ui.text(tr(locale, zh_label, en_label))
          .text_size(11.0)
          .text_color(theme.muted_foreground);
        ui.text(format_count(count))
          .mono()
          .tabular_nums(true)
          .text_size(11.5)
          .text_color(theme.foreground);
      });
    }
  });
}

fn diff_headers(result: &CsvDiffResult) -> Vec<String> {
  if result.headers_left.is_empty() {
    result.headers_right.clone()
  } else {
    result.headers_left.clone()
  }
}

fn render_diff_result_summary(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &CsvDiffResult,
  clear_result: &mut bool,
) {
  tool_section(ui, theme, None, "", |ui| {
    render_diff_legend(ui, theme, locale, result);
    render_diff_table(ui, theme, locale, result, 280.0);
    ui.row().w_fill().items_center().children(|ui| {
      ui.spacer();
      if ui
        .button(tr(locale, "清除结果", "Clear result"))
        .small()
        .outline()
        .clicked()
      {
        *clear_result = true;
      }
    });
  });
}

fn render_diff_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  state: &SimpleToolsState,
  locale: Locale,
  result: &CsvDiffResult,
  clear_result: &mut bool,
) {
  tool_section(ui, theme, None, "", |ui| {
    let file_a = std::path::Path::new(state.input_a.trim())
      .file_name()
      .map(|name| name.to_string_lossy().to_string())
      .filter(|name| !name.is_empty())
      .unwrap_or_else(|| "A".to_string());
    let file_b = std::path::Path::new(state.input_b.trim())
      .file_name()
      .map(|name| name.to_string_lossy().to_string())
      .filter(|name| !name.is_empty())
      .unwrap_or_else(|| "B".to_string());
    ui.row().w_fill().gap(8.0).items_center().children(|ui| {
      for (badge, name) in [("A", file_a), ("B", file_b)] {
        ui.container(
          Style::row()
            .h(26.0)
            .px(8.0)
            .gap(6.0)
            .items_center()
            .rounded(5.0)
            .border(1.0, theme.border.alpha(0.6)),
        )
        .children(|ui| {
          ui.text(badge)
            .mono()
            .text_size(10.0)
            .text_color(theme.muted_foreground);
          ui.text(name).font_medium().text_size(12.0).text_color(theme.foreground);
        });
        if badge == "A" {
          ui.text("↔").text_size(11.0).text_color(theme.muted_foreground);
        }
      }
      ui.spacer();
      if ui
        .button(tr(locale, "编辑对比设置", "Edit comparison"))
        .small()
        .outline()
        .clicked()
      {
        *clear_result = true;
      }
    });
    render_diff_legend(ui, theme, locale, result);
    if result.entries.is_empty() {
      ui.text(tr(locale, "没有差异记录", "No differences" ))
        .text_size(11.5)
        .text_color(theme.muted_foreground);
    } else {
      render_diff_table(ui, theme, locale, result, 380.0);
    }
  });
}

fn render_diff_table(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &CsvDiffResult,
  height: f32,
) {
  use cpui::Style;
  let headers = diff_headers(result);
  let columns = headers.len().max(1);
  // Gutter + equal-width columns. CPUI does not have colgroup; sizes derived
  // from the wide sheet width (896 - 32 padding - 24 card padding = 840).
  let gutter = 34.0;
  let cell_w = ((840.0 - gutter) / columns as f32).max(80.0);
  ui.container(
    Style::column()
      .w_fill()
      .h(height)
      .rounded(6.0)
      .border(1.0, theme.border.alpha(0.5)),
  )
  .children(|ui| {
    // Header row.
    ui.container(
      Style::row()
        .w_fill()
        .h(30.0)
        .items_center()
        .bg(theme.muted.alpha(0.35)),
    )
    .children(|ui| {
      ui.container(Style::row().w(gutter).px(6.0).justify_end()).children(|ui| {
        ui.text("#").mono().text_size(10.0).text_color(theme.muted_foreground);
      });
      for header in &headers {
        ui.container(Style::row().w(cell_w).px(8.0)).children(|ui| {
          ui.text(one_line(header))
            .text_size(11.0)
            .text_color(theme.muted_foreground);
        });
      }
    });
    ui.container(
      Style::row()
        .w_fill()
        .h(1.0)
        .bg(theme.border.alpha(0.45)),
    )
    .children(|_| {});
    ui.scroll().w_fill().fill().children(|ui| {
      for (index, entry) in result.entries.iter().take(400).enumerate() {
        render_diff_row(ui, theme, locale, entry, index, &headers, gutter, cell_w);
      }
    });
  });
}

fn render_diff_row(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  entry: &CsvDiffEntry,
  index: usize,
  headers: &[String],
  gutter: f32,
  cell_w: f32,
) {
  let status = entry.status.as_str();
  let is_equal = status == "equal";
  let dark: bool = crate::theme::is_dark(theme);
  let count = entry.count.max(1);
  if is_equal {
    ui.container(
      Style::row()
        .w_fill()
        .h(24.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .bg(if dark { theme.muted.alpha(0.22) } else { theme.muted.alpha(0.35) }),
    )
    .children(|ui| {
      ui.text("=").mono().text_size(10.5).text_color(theme.muted_foreground);
      ui.text(format!(
        "{} ({})",
        tr(locale, "相同行", "Equal rows"),
        format_count(count)
      ))
      .text_size(11.0)
      .text_color(theme.muted_foreground);
    });
    return;
  }
  let (mark, zh_label, en_label) = diff_mark(status);
  let mark_color = match status {
    "added" => theme.success,
    "removed" => theme.danger,
    _ => theme.warning,
  };
  let line_no = entry.left_line.or(entry.right_line).unwrap_or(index + 1);
  let is_added = status == "added";
  let cells = if is_added {
    entry.right_cells.as_deref().unwrap_or(&[])
  } else {
    entry.left_cells.as_deref().unwrap_or(&[])
  };
  ui.container(
    Style::row()
      .w_fill()
      .h(28.0)
      .items_center()
      .bg(if status == "modified" {
        theme.warning.alpha(0.06)
      } else {
        theme.foreground.alpha(0.0)
      }),
  )
  .children(|ui| {
    ui.container(Style::row().w(gutter).px(6.0).gap(3.0).items_center()).children(|ui| {
      ui.text(mark).mono().text_size(11.0).text_color(mark_color);
      ui.text(line_no.to_string())
        .mono()
        .tabular_nums(true)
        .text_size(9.5)
        .text_color(theme.muted_foreground.alpha(0.65));
    });
    for col in 0..headers.len().max(cells.len()) {
      let value = cells.get(col).cloned().unwrap_or_default();
      let changed = entry.changed_cols.contains(&col);
      ui.container(
        Style::row()
          .w(cell_w)
          .h(28.0)
          .px(8.0)
          .items_center()
          .bg(if changed {
            theme.warning.alpha(0.18)
          } else {
            theme.foreground.alpha(0.0)
          }),
      )
      .children(|ui| {
        ui.text(one_line(&value).chars().take(80).collect::<String>())
          .text_size(11.5)
          .text_color(if is_added {
            theme.foreground
          } else if changed || status == "removed" {
            theme.foreground
          } else {
            theme.muted_foreground
          });
      });
    }
    let _ = (zh_label, en_label);
  });
  ui.container(
    Style::row()
      .w_fill()
      .h(1.0)
      .bg(theme.border.alpha(0.25)),
  )
  .children(|_| {});
}

fn render_clean_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &CleanCharsResult,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  result_card(ui, theme, locale, result.elapsed_ms, |ui| {
    stat_cells(
      ui,
      theme,
      &[
        (t(locale, "tool_result_rows").to_string(), format_count(result.rows as usize)),
        (t(locale, "tool_result_removed_chars").to_string(), format_count(result.removed_chars as usize)),
        (t(locale, "tool_result_replaced_chars").to_string(), format_count(result.replaced_chars as usize)),
      ],
    );
    if result.unclosed_lines > 0 {
      ui.text(format!(
        "{}: {}",
        tr(locale, "未闭合引号行", "Unclosed quote lines"),
        result.unclosed_lines
      ))
      .text_size(11.5)
      .text_color(theme.warning);
    }
    path_line(ui, theme, &result.output_path);
    result_actions(ui, theme, locale, Some(&result.output_path), clear_result, open_path);
  });
}

fn render_group_result(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  result: &GroupEnumerateResult,
  clear_result: &mut bool,
  open_path: &mut Option<String>,
) {
  result_card(ui, theme, locale, result.elapsed_ms, |ui| {
    stat_cells(
      ui,
      theme,
      &[
        (t(locale, "tool_result_rows").to_string(), format_count(result.total_rows)),
        (t(locale, "tool_result_groups").to_string(), format_count(result.group_count)),
        (tr(locale, "序号列", "Index column").to_string(), result.index_column.clone()),
        (tr(locale, "分组列", "Group column").to_string(), result.group_by_column.clone()),
      ],
    );
    path_line(ui, theme, &result.output_path);
    result_actions(ui, theme, locale, Some(&result.output_path), clear_result, open_path);
  });
}

fn one_line(text: &str) -> String {
  text.lines()
    .map(str::trim)
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

#[allow(dead_code)]
fn alert_icon(ui: &mut Ui<'_>, color: cpui::Color) {
  ui.icon(IconName::Alert).size(13.0).text_color(color);
}