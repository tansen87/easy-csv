//! M4 remaining file tools sharing one compact dialog form: Excel merge,
//! good/bad rows, split by lines, encoding, CSV diff, clean chars, group enum.
//! All work runs through core functions via `TaskEngine::run_simple_tool`.

use std::path::Path;
use std::time::Instant;

use cpui::{FileDialog, Ui};
use easycsv_core::excel_merge::ExcelMergeRequest;

use crate::i18n::{Locale, t};
use crate::task::SimpleToolJob;

pub const PICK_A_KEY: &str = "tool-pick-a";
pub const PICK_B_KEY: &str = "tool-pick-b";
pub const PICK_ROOTS_FILES_KEY: &str = "tool-pick-roots-files";
pub const PICK_ROOTS_FOLDER_KEY: &str = "tool-pick-roots-folder";
pub const PICK_OUT_FILE_KEY: &str = "tool-pick-out-file";
pub const PICK_OUT_DIR_KEY: &str = "tool-pick-out-dir";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SimpleTool {
  MergeExcel,
  Separate,
  SplitLines,
  Encoding,
  CsvDiff,
  Clean,
  GroupEnum,
}

impl SimpleTool {
  #[allow(dead_code)]
  pub const ALL: [SimpleTool; 7] = [
    SimpleTool::MergeExcel,
    SimpleTool::Separate,
    SimpleTool::SplitLines,
    SimpleTool::Encoding,
    SimpleTool::CsvDiff,
    SimpleTool::Clean,
    SimpleTool::GroupEnum,
  ];

  pub fn id(self) -> &'static str {
    match self {
      SimpleTool::MergeExcel => "merge-excel",
      SimpleTool::Separate => "separate-rows",
      SimpleTool::SplitLines => "split-lines",
      SimpleTool::Encoding => "encoding",
      SimpleTool::CsvDiff => "csv-diff",
      SimpleTool::Clean => "clean-chars",
      SimpleTool::GroupEnum => "group-enum",
    }
  }

  pub fn title_key(self) -> &'static str {
    match self {
      SimpleTool::MergeExcel => "tool_merge_excel",
      SimpleTool::Separate => "tool_separate_rows",
      SimpleTool::SplitLines => "tool_split_lines",
      SimpleTool::Encoding => "tool_encoding",
      SimpleTool::CsvDiff => "tool_csv_diff",
      SimpleTool::Clean => "tool_clean_chars",
      SimpleTool::GroupEnum => "tool_group_enum",
    }
  }

  pub fn subtitle_key(self) -> &'static str {
    match self {
      SimpleTool::MergeExcel => "tool_merge_excel_sub",
      SimpleTool::Separate => "tool_separate_rows_sub",
      SimpleTool::SplitLines => "tool_split_lines_sub",
      SimpleTool::Encoding => "tool_encoding_sub",
      SimpleTool::CsvDiff => "tool_csv_diff_sub",
      SimpleTool::Clean => "tool_clean_chars_sub",
      SimpleTool::GroupEnum => "tool_group_enum_sub",
    }
  }

  pub fn dialog_key(self) -> String {
    format!("simple-tool-{}", self.id())
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickTarget {
  InputA,
  InputB,
  RootsFiles,
  RootsFolder,
  OutPath,
  OutDir,
}

pub struct SimpleToolsState {
  pub active: Option<SimpleTool>,
  pub input_a: String,
  pub input_b: String,
  pub roots: Vec<String>,
  pub recursive: bool,
  pub out_path: String,
  pub delimiter: String,
  pub skiprows: String,
  pub expected_columns: String,
  pub key_columns: String,
  pub lines_per_file: String,
  pub source_encoding: String,
  pub target_encoding: String,
  pub group_column: String,
  pub index_column: String,
  pub no_headers: bool,
  pub remove_cr: bool,
  pub merge_blank_lines: bool,
  pub tab_to_space: bool,
  pub remove_quotes: bool,
  pub merge_quoted_newlines: bool,
  pub custom_chars: String,
  pub sorted: bool,
  pub output_shape: String,
  pub sheet_mode: String,
  pub sheet_name: String,
  pub sheet_filter: String,
  pub align: String,
  pub output_format: String,
  pub running: bool,
  pub started_at: Option<Instant>,
  pub result: Option<Result<String, String>>,
  pub error: Option<String>,
  pub scroll_to_result: bool,
}

impl Default for SimpleToolsState {
  fn default() -> Self {
    SimpleToolsState {
      active: None,
      input_a: String::new(),
      input_b: String::new(),
      roots: Vec::new(),
      recursive: false,
      out_path: String::new(),
      delimiter: ",".to_string(),
      skiprows: "0".to_string(),
      expected_columns: String::new(),
      key_columns: String::new(),
      lines_per_file: "10000".to_string(),
      source_encoding: "utf-8".to_string(),
      target_encoding: "gbk".to_string(),
      group_column: String::new(),
      index_column: "index".to_string(),
      no_headers: false,
      remove_cr: true,
      merge_blank_lines: true,
      tab_to_space: true,
      remove_quotes: false,
      merge_quoted_newlines: true,
      custom_chars: String::new(),
      sorted: false,
      output_shape: "single".to_string(),
      sheet_mode: "first".to_string(),
      sheet_name: String::new(),
      sheet_filter: String::new(),
      align: "union".to_string(),
      output_format: "xlsx".to_string(),
      running: false,
      started_at: None,
      result: None,
      error: None,
      scroll_to_result: false,
    }
  }
}

fn default_sibling(input: &str, suffix: &str, ext: &str) -> String {
  let path = Path::new(input.trim());
  let parent = path.parent().unwrap_or_else(|| Path::new(""));
  let stem = path
    .file_stem()
    .and_then(|stem| stem.to_str())
    .filter(|stem| !stem.is_empty())
    .unwrap_or("output");
  parent
    .join(format!("{stem}{suffix}.{ext}"))
    .display()
    .to_string()
}

fn split_terms(raw: &str) -> Vec<String> {
  raw
    .split(|ch| ch == ',' || ch == '|' || ch == '，')
    .map(|part| part.trim())
    .filter(|part| !part.is_empty())
    .map(|part| part.to_string())
    .collect()
}

fn parse_usize(raw: &str, fallback: usize) -> Option<usize> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return Some(fallback);
  }
  trimmed.parse::<usize>().ok()
}

impl SimpleToolsState {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn open(&mut self, tool: SimpleTool) {
    if self.active != Some(tool) {
      *self = SimpleToolsState {
        active: Some(tool),
        ..Default::default()
      };
    }
  }

  pub fn apply_pick(&mut self, target: PickTarget, paths: &[String]) {
    if paths.is_empty() {
      return;
    }
    match target {
      PickTarget::InputA => self.input_a = paths[0].clone(),
      PickTarget::InputB => self.input_b = paths[0].clone(),
      PickTarget::RootsFolder => {
        if !self.roots.contains(&paths[0]) {
          self.roots.push(paths[0].clone());
        }
      }
      PickTarget::RootsFiles => {
        for path in paths {
          if !self.roots.contains(path) {
            self.roots.push(path.clone());
          }
        }
      }
      PickTarget::OutPath | PickTarget::OutDir => self.out_path = paths[0].clone(),
    }
    self.result = None;
    self.error = None;
  }

  pub fn apply_finished(&mut self, tool_id: &str, result: Result<String, String>) {
    if self.active.map(|tool| tool.id()) != Some(tool_id) {
      return;
    }
    self.running = false;
    self.started_at = None;
    self.scroll_to_result = true;
    self.result = Some(result);
  }

  /// Form value shown as placeholder for the output field.
  pub fn suggested_output(&self) -> String {
    let Some(tool) = self.active else {
      return String::new();
    };
    match tool {
      SimpleTool::MergeExcel => {
        if self.output_shape == "by_sheet" {
          self
            .roots
            .first()
            .map(|root| {
              let path = Path::new(root);
              if path.is_dir() {
                path.display().to_string()
              } else {
                path
                  .parent()
                  .unwrap_or_else(|| Path::new(""))
                  .display()
                  .to_string()
              }
            })
            .unwrap_or_default()
        } else {
          let base = self
            .roots
            .first()
            .map(|root| {
              let path = Path::new(root);
              if path.is_file() || path.extension().is_some() {
                path
                  .parent()
                  .unwrap_or_else(|| Path::new(""))
                  .display()
                  .to_string()
              } else {
                path.display().to_string()
              }
            })
            .unwrap_or_default();
          if base.is_empty() {
            format!("merged_output.{}", self.output_format)
          } else {
            let file_name = if self.output_shape == "multi_sheet" {
              "merged_multi.xlsx".to_string()
            } else {
              format!("merged_output.{}", self.output_format)
            };
            Path::new(&base).join(file_name).display().to_string()
          }
        }
      }
      SimpleTool::Encoding => default_sibling(
        &self.input_a,
        &format!("_{}", self.target_encoding.trim()),
        "csv",
      ),
      SimpleTool::Clean => default_sibling(&self.input_a, "_cleaned", "csv"),
      _ => String::new(),
    }
  }

  fn output_or_suggested(&self) -> String {
    let typed = self.out_path.trim();
    if typed.is_empty() {
      self.suggested_output()
    } else {
      typed.to_string()
    }
  }

  pub fn build_job(&mut self, locale: Locale) -> Result<(String, SimpleToolJob), String> {
    let Some(tool) = self.active else {
      return Err(String::new());
    };
    let input_a = self.input_a.trim().to_string();
    match tool {
      SimpleTool::MergeExcel => {
        if self.roots.is_empty() {
          return Err(t(locale, "tool_error_need_sources").to_string());
        }
        if self.sheet_mode == "name" && self.sheet_name.trim().is_empty() {
          return Err(t(locale, "tool_error_sheet_name").to_string());
        }
        let sheet_filter = split_terms(&self.sheet_filter);
        if self.output_shape == "by_sheet" && sheet_filter.is_empty() {
          return Err(t(locale, "tool_error_sheet_filter").to_string());
        }
        let shape = self.output_shape.clone();
        let effective_format = if shape == "multi_sheet" {
          "xlsx".to_string()
        } else {
          self.output_format.clone()
        };
        let out = if self.out_path.trim().is_empty() {
          self.suggested_output()
        } else {
          self.out_path.trim().to_string()
        };
        let request = ExcelMergeRequest {
          output_shape: shape.clone(),
          roots: self.roots.clone(),
          recursive: self.recursive,
          extensions: Vec::new(),
          sheet_mode: self.sheet_mode.clone(),
          sheet_name: if self.sheet_mode == "name" {
            Some(self.sheet_name.trim().to_string())
          } else {
            None
          },
          missing_sheet: None,
          align: self.align.clone(),
          source_column: Some("none".to_string()),
          source_column_name: None,
          output_path: if shape == "by_sheet" {
            String::new()
          } else {
            out.clone()
          },
          output_dir: if shape == "by_sheet" { Some(out) } else { None },
          sheet_names_filter: if shape == "by_sheet" {
            sheet_filter
          } else {
            Vec::new()
          },
          output_format: effective_format,
          out_delimiter: None,
          exclude: Vec::new(),
        };
        Ok((tool.id().to_string(), SimpleToolJob::MergeExcel(request)))
      }
      SimpleTool::Separate => {
        if input_a.is_empty() {
          return Err(t(locale, "tool_error_need_file").to_string());
        }
        let skiprows = parse_usize(&self.skiprows, 0)
          .ok_or_else(|| t(locale, "tool_error_number").to_string())?;
        let delimiter = if self.delimiter.trim().is_empty() {
          ",".to_string()
        } else {
          self.delimiter.trim().to_string()
        };
        let out_dir = if self.out_path.trim().is_empty() {
          None
        } else {
          Some(self.out_path.trim().to_string())
        };
        Ok((
          tool.id().to_string(),
          SimpleToolJob::Separate {
            path: input_a,
            delimiter,
            expected_columns: if self.expected_columns.trim().is_empty() {
              None
            } else {
              Some(self.expected_columns.trim().to_string())
            },
            skiprows,
            out_dir,
            no_headers: self.no_headers,
          },
        ))
      }
      SimpleTool::SplitLines => {
        if input_a.is_empty() {
          return Err(t(locale, "tool_error_need_file").to_string());
        }
        let lines_per_file = parse_usize(&self.lines_per_file, 0)
          .filter(|value| *value > 0)
          .ok_or_else(|| t(locale, "tool_error_lines").to_string())?;
        Ok((
          tool.id().to_string(),
          SimpleToolJob::SplitLines {
            path: input_a,
            lines_per_file,
            out_dir: if self.out_path.trim().is_empty() {
              None
            } else {
              Some(self.out_path.trim().to_string())
            },
            no_headers: self.no_headers,
          },
        ))
      }
      SimpleTool::Encoding => {
        if input_a.is_empty() {
          return Err(t(locale, "tool_error_need_file").to_string());
        }
        let out = self.output_or_suggested();
        if out.is_empty() {
          return Err(t(locale, "tool_error_need_output").to_string());
        }
        Ok((
          tool.id().to_string(),
          SimpleToolJob::Encoding {
            input_path: input_a,
            output_path: out,
            source_encoding: self.source_encoding.clone(),
            target_encoding: self.target_encoding.clone(),
          },
        ))
      }
      SimpleTool::CsvDiff => {
        let input_b = self.input_b.trim().to_string();
        if input_a.is_empty() || input_b.is_empty() {
          return Err(t(locale, "tool_error_need_two_files").to_string());
        }
        let delimiter = if self.delimiter.trim().is_empty() {
          ",".to_string()
        } else {
          self.delimiter.trim().to_string()
        };
        let key_columns = if self.key_columns.trim().is_empty() {
          None
        } else {
          let mut indices = Vec::new();
          for part in split_terms(&self.key_columns) {
            let index = part
              .parse::<usize>()
              .map_err(|_| t(locale, "tool_error_key_cols").to_string())?;
            indices.push(index);
          }
          Some(indices)
        };
        Ok((
          tool.id().to_string(),
          SimpleToolJob::CsvDiff {
            file_a: input_a,
            file_b: input_b,
            delimiter_a: delimiter.clone(),
            delimiter_b: delimiter,
            key_columns,
          },
        ))
      }
      SimpleTool::Clean => {
        if input_a.is_empty() {
          return Err(t(locale, "tool_error_need_file").to_string());
        }
        let out = self.output_or_suggested();
        if out.is_empty() {
          return Err(t(locale, "tool_error_need_output").to_string());
        }
        Ok((
          tool.id().to_string(),
          SimpleToolJob::Clean {
            path: input_a,
            out_path: out,
            remove_cr: self.remove_cr,
            merge_blank_lines: self.merge_blank_lines,
            tab_to_space: self.tab_to_space,
            remove_quotes: self.remove_quotes,
            custom_chars: if self.custom_chars.trim().is_empty() {
              None
            } else {
              Some(self.custom_chars.clone())
            },
            merge_quoted_newlines: self.merge_quoted_newlines,
          },
        ))
      }
      SimpleTool::GroupEnum => {
        if input_a.is_empty() {
          return Err(t(locale, "tool_error_need_file").to_string());
        }
        if self.group_column.trim().is_empty() {
          return Err(t(locale, "tool_error_group_column").to_string());
        }
        let skiprows = parse_usize(&self.skiprows, 0)
          .ok_or_else(|| t(locale, "tool_error_number").to_string())?;
        let index_column = if self.index_column.trim().is_empty() {
          "index".to_string()
        } else {
          self.index_column.trim().to_string()
        };
        Ok((
          tool.id().to_string(),
          SimpleToolJob::GroupEnum {
            path: input_a,
            group_by_column: self.group_column.trim().to_string(),
            index_column,
            sorted: self.sorted,
            skiprows,
            quoting: true,
            flexible: false,
            delimiter: if self.delimiter.trim().is_empty() {
              None
            } else {
              Some(self.delimiter.trim().to_string())
            },
            out_dir: if self.out_path.trim().is_empty() {
              None
            } else {
              Some(self.out_path.trim().to_string())
            },
          },
        ))
      }
    }
  }
}

fn field_label(ui: &mut Ui<'_>, locale: Locale, key: &str) {
  ui.text(t(locale, key)).text_sm().muted();
}

fn text_field(ui: &mut Ui<'_>, locale: Locale, key: &str, value: &mut String, disabled: bool) {
  field_label(ui, locale, key);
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
  field_label(ui, locale, label_key);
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
  key: &str,
  value: &mut String,
  options: &[(String, String)],
  disabled: bool,
) -> bool {
  field_label(ui, locale, key);
  ui.select(value, options)
    .w_fill()
    .disabled(disabled)
    .changed()
}

fn checkbox_field(
  ui: &mut Ui<'_>,
  value: &mut bool,
  label: impl Into<String>,
  disabled: bool,
) -> bool {
  let label: String = label.into();
  ui.checkbox(value, label).disabled(disabled).changed()
}

fn encoding_options(_locale: Locale) -> Vec<(String, String)> {
  ["utf-8", "gbk", "gb18030", "utf-16le", "utf-16be", "latin1"]
    .iter()
    .map(|value| (value.to_string(), value.to_string()))
    .collect()
}

/// Render the active simple-tool dialog; returns `(tool_id, job)` when the user
/// starts a run. The caller executes it via `TaskEngine::run_simple_tool`.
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
  let theme = ui.theme();
  let mut pick: Option<PickTarget> = None;
  let mut close_clicked = false;
  let mut run_clicked = false;
  let mut clear_roots = false;
  let mut remove_root: Option<usize> = None;

  ui.dialog(&key)
    .title(t(locale, tool.title_key()))
    .children(|ui| {
      ui.column().w(480.0).gap(8).children(|ui| {
        ui.text(t(locale, tool.subtitle_key()))
          .text_sm()
          .text_color(theme.muted_foreground);
        let (_, scroll_area) = ui
          .scroll()
          .w_fill()
          .h(410.0)
          .gap(8.0)
          .children_with_response(|ui| {
            let disabled = state.running;
            match tool {
              SimpleTool::MergeExcel => {
                field_label(ui, locale, "tool_merge_sources");
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                  if ui
                    .button(t(locale, "convert_add_files"))
                    .small()
                    .outline()
                    .disabled(disabled)
                    .clicked()
                  {
                    pick = Some(PickTarget::RootsFiles);
                  }
                  if ui
                    .button(t(locale, "convert_add_folder"))
                    .small()
                    .outline()
                    .disabled(disabled)
                    .clicked()
                  {
                    pick = Some(PickTarget::RootsFolder);
                  }
                  checkbox_field(
                    ui,
                    &mut state.recursive,
                    t(locale, "convert_recursive"),
                    disabled,
                  );
                  ui.spacer();
                  if !state.roots.is_empty()
                    && !disabled
                    && ui
                      .button(t(locale, "convert_clear"))
                      .small()
                      .outline()
                      .clicked()
                  {
                    clear_roots = true;
                  }
                });
                if state.roots.is_empty() {
                  ui.text(t(locale, "merge_no_sources")).text_sm().muted();
                } else {
                  ui.scroll()
                    .w_fill()
                    .h(72.0)
                    .p(4)
                    .gap(2)
                    .rounded(8)
                    .border(1.0, theme.border)
                    .children(|ui| {
                      for (index, root) in state.roots.iter().enumerate() {
                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                          ui.text(root.clone()).text_sm();
                          ui.spacer();
                          if !disabled && ui.button("×").small().outline().clicked() {
                            remove_root = Some(index);
                          }
                        });
                      }
                    });
                }
                let shape_options = vec![
                  (
                    "single".to_string(),
                    t(locale, "merge_shape_single").to_string(),
                  ),
                  (
                    "by_sheet".to_string(),
                    t(locale, "merge_shape_by_sheet").to_string(),
                  ),
                  (
                    "multi_sheet".to_string(),
                    t(locale, "merge_shape_multi_sheet").to_string(),
                  ),
                ];
                select_field(
                  ui,
                  locale,
                  "merge_output_shape",
                  &mut state.output_shape,
                  &shape_options,
                  disabled,
                );
                let sheet_options = vec![
                  (
                    "first".to_string(),
                    t(locale, "merge_sheet_first").to_string(),
                  ),
                  ("all".to_string(), t(locale, "merge_sheet_all").to_string()),
                  (
                    "name".to_string(),
                    t(locale, "merge_sheet_name").to_string(),
                  ),
                ];
                select_field(
                  ui,
                  locale,
                  "merge_sheet_mode",
                  &mut state.sheet_mode,
                  &sheet_options,
                  disabled,
                );
                if state.sheet_mode == "name" {
                  text_field(
                    ui,
                    locale,
                    "merge_sheet_name_label",
                    &mut state.sheet_name,
                    disabled,
                  );
                }
                if state.output_shape == "by_sheet" {
                  text_field(
                    ui,
                    locale,
                    "merge_sheet_filter",
                    &mut state.sheet_filter,
                    disabled,
                  );
                }
                let align_options = vec![
                  (
                    "union".to_string(),
                    t(locale, "merge_align_union").to_string(),
                  ),
                  (
                    "strict".to_string(),
                    t(locale, "merge_align_strict").to_string(),
                  ),
                ];
                select_field(
                  ui,
                  locale,
                  "merge_align",
                  &mut state.align,
                  &align_options,
                  disabled,
                );
                if state.output_shape != "multi_sheet" {
                  let format_options = vec![
                    ("xlsx".to_string(), "XLSX".to_string()),
                    ("csv".to_string(), "CSV".to_string()),
                  ];
                  select_field(
                    ui,
                    locale,
                    "merge_output_format",
                    &mut state.output_format,
                    &format_options,
                    disabled,
                  );
                }
                let mut out = state.out_path.clone();
                let out_label = if state.output_shape == "by_sheet" {
                  "merge_output_dir"
                } else {
                  "merge_output_path"
                };
                field_label(ui, locale, out_label);
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                  ui.text_input(&mut out)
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
                    pick = Some(if state.output_shape == "by_sheet" {
                      PickTarget::OutDir
                    } else {
                      PickTarget::OutPath
                    });
                  }
                });
                state.out_path = out;
              }
              SimpleTool::Separate => {
                let mut file = state.input_a.clone();
                pick_field(
                  ui,
                  locale,
                  "tool_input_file",
                  &mut file,
                  PickTarget::InputA,
                  &mut pick,
                  disabled,
                );
                state.input_a = file;
                text_field(ui, locale, "tool_delimiter", &mut state.delimiter, disabled);
                text_field(
                  ui,
                  locale,
                  "tool_expected_columns",
                  &mut state.expected_columns,
                  disabled,
                );
                text_field(ui, locale, "tool_skiprows", &mut state.skiprows, disabled);
                pick_field(
                  ui,
                  locale,
                  "tool_out_dir_optional",
                  &mut state.out_path,
                  PickTarget::OutDir,
                  &mut pick,
                  disabled,
                );
                checkbox_field(
                  ui,
                  &mut state.no_headers,
                  t(locale, "tool_no_headers"),
                  disabled,
                );
              }
              SimpleTool::SplitLines => {
                let mut file = state.input_a.clone();
                pick_field(
                  ui,
                  locale,
                  "tool_input_file",
                  &mut file,
                  PickTarget::InputA,
                  &mut pick,
                  disabled,
                );
                state.input_a = file;
                text_field(
                  ui,
                  locale,
                  "tool_lines_per_file",
                  &mut state.lines_per_file,
                  disabled,
                );
                pick_field(
                  ui,
                  locale,
                  "tool_out_dir_optional",
                  &mut state.out_path,
                  PickTarget::OutDir,
                  &mut pick,
                  disabled,
                );
                checkbox_field(
                  ui,
                  &mut state.no_headers,
                  t(locale, "tool_no_headers"),
                  disabled,
                );
              }
              SimpleTool::Encoding => {
                let mut file = state.input_a.clone();
                pick_field(
                  ui,
                  locale,
                  "tool_input_file",
                  &mut file,
                  PickTarget::InputA,
                  &mut pick,
                  disabled,
                );
                state.input_a = file;
                let options = encoding_options(locale);
                select_field(
                  ui,
                  locale,
                  "tool_source_encoding",
                  &mut state.source_encoding,
                  &options,
                  disabled,
                );
                select_field(
                  ui,
                  locale,
                  "tool_target_encoding",
                  &mut state.target_encoding,
                  &options,
                  disabled,
                );
                let mut out = state.out_path.clone();
                field_label(ui, locale, "tool_output_file");
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                  ui.text_input(&mut out)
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
                    pick = Some(PickTarget::OutPath);
                  }
                });
                state.out_path = out;
              }
              SimpleTool::CsvDiff => {
                let mut a = state.input_a.clone();
                let mut b = state.input_b.clone();
                pick_field(
                  ui,
                  locale,
                  "tool_file_a",
                  &mut a,
                  PickTarget::InputA,
                  &mut pick,
                  disabled,
                );
                pick_field(
                  ui,
                  locale,
                  "tool_file_b",
                  &mut b,
                  PickTarget::InputB,
                  &mut pick,
                  disabled,
                );
                state.input_a = a;
                state.input_b = b;
                text_field(ui, locale, "tool_delimiter", &mut state.delimiter, disabled);
                text_field(
                  ui,
                  locale,
                  "tool_key_columns",
                  &mut state.key_columns,
                  disabled,
                );
              }
              SimpleTool::Clean => {
                let mut file = state.input_a.clone();
                pick_field(
                  ui,
                  locale,
                  "tool_input_file",
                  &mut file,
                  PickTarget::InputA,
                  &mut pick,
                  disabled,
                );
                state.input_a = file;
                let mut out = state.out_path.clone();
                field_label(ui, locale, "tool_output_file");
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                  ui.text_input(&mut out)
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
                    pick = Some(PickTarget::OutPath);
                  }
                });
                state.out_path = out;
                checkbox_field(
                  ui,
                  &mut state.remove_cr,
                  t(locale, "clean_remove_cr"),
                  disabled,
                );
                checkbox_field(
                  ui,
                  &mut state.merge_blank_lines,
                  t(locale, "clean_merge_blank_lines"),
                  disabled,
                );
                checkbox_field(
                  ui,
                  &mut state.tab_to_space,
                  t(locale, "clean_tab_to_space"),
                  disabled,
                );
                checkbox_field(
                  ui,
                  &mut state.remove_quotes,
                  t(locale, "clean_remove_quotes"),
                  disabled,
                );
                checkbox_field(
                  ui,
                  &mut state.merge_quoted_newlines,
                  t(locale, "clean_merge_quoted_newlines"),
                  disabled,
                );
                text_field(
                  ui,
                  locale,
                  "clean_custom_chars",
                  &mut state.custom_chars,
                  disabled,
                );
              }
              SimpleTool::GroupEnum => {
                let mut file = state.input_a.clone();
                pick_field(
                  ui,
                  locale,
                  "tool_input_file",
                  &mut file,
                  PickTarget::InputA,
                  &mut pick,
                  disabled,
                );
                state.input_a = file;
                text_field(
                  ui,
                  locale,
                  "group_by_column",
                  &mut state.group_column,
                  disabled,
                );
                text_field(
                  ui,
                  locale,
                  "index_column",
                  &mut state.index_column,
                  disabled,
                );
                text_field(ui, locale, "tool_delimiter", &mut state.delimiter, disabled);
                text_field(ui, locale, "tool_skiprows", &mut state.skiprows, disabled);
                pick_field(
                  ui,
                  locale,
                  "tool_out_dir_optional",
                  &mut state.out_path,
                  PickTarget::OutDir,
                  &mut pick,
                  disabled,
                );
                checkbox_field(ui, &mut state.sorted, t(locale, "group_sorted"), disabled);
              }
            }

            if state.running {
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
              ui.text(error.clone()).text_sm().text_color(theme.danger);
            }
            if let Some(result) = &state.result {
              match result {
                Ok(text) => {
                  ui.column()
                    .w_fill()
                    .gap(3)
                    .p(8)
                    .rounded(8)
                    .border(1.0, theme.border)
                    .children(|ui| {
                      for line in text.lines() {
                        ui.text(line).text_sm().text_color(theme.foreground);
                      }
                    });
                }
                Err(error) => {
                  ui.text(format!("{}: {}", t(locale, "tool_failed"), error))
                    .text_sm()
                    .text_color(theme.danger);
                }
              }
            }
          });
        if std::mem::take(&mut state.scroll_to_result) {
          ui.scroll_to_end(&scroll_area);
        }
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          ui.spacer();
          if ui
            .button(t(locale, "convert_close"))
            .small()
            .outline()
            .disabled(state.running)
            .clicked()
          {
            close_clicked = true;
          }
          if ui
            .button(t(locale, "tool_run"))
            .primary()
            .loading(state.running)
            .disabled(state.running)
            .clicked()
          {
            run_clicked = true;
          }
        });
      });
    });

  if clear_roots {
    state.roots.clear();
  }
  if let Some(index) = remove_root {
    if index < state.roots.len() {
      state.roots.remove(index);
    }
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
        ui.show_file_dialog(
          PICK_ROOTS_FILES_KEY,
          FileDialog::open_files()
            .title(t(locale, "tool_merge_sources"))
            .filter("Excel", &["xlsx", "xls", "xlsm", "xlsb", "ods"]),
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
  if run_clicked {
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn simple_tools_reset_when_switching_and_validate_required_fields() {
    let mut state = SimpleToolsState::new();
    state.open(SimpleTool::SplitLines);
    state.input_a = "a.csv".into();
    assert!(state.build_job(Locale::En).is_ok());
    state.open(SimpleTool::CsvDiff);
    assert!(state.input_a.is_empty());
    assert!(state.build_job(Locale::En).is_err());
    state.input_a = "a.csv".into();
    state.input_b = "b.csv".into();
    state.key_columns = "0, 2".into();
    let (_, job) = state.build_job(Locale::En).expect("diff job");
    match job {
      SimpleToolJob::CsvDiff { key_columns, .. } => {
        assert_eq!(key_columns, Some(vec![0, 2]));
      }
      _ => panic!("expected diff job"),
    }
  }

  #[test]
  fn merge_requires_roots_and_sheet_filter_for_by_sheet() {
    let mut state = SimpleToolsState::new();
    state.open(SimpleTool::MergeExcel);
    assert!(state.build_job(Locale::En).is_err());
    state.roots.push("workbooks".into());
    state.output_shape = "by_sheet".into();
    assert!(state.build_job(Locale::En).is_err());
    state.sheet_filter = "Sheet1, Sheet2".into();
    state.out_path = "out".into();
    let (_, job) = state.build_job(Locale::En).expect("merge job");
    match job {
      SimpleToolJob::MergeExcel(request) => {
        assert_eq!(request.output_shape, "by_sheet");
        assert_eq!(request.output_path, "");
        assert_eq!(request.output_dir.as_deref(), Some("out"));
        assert_eq!(request.sheet_names_filter.len(), 2);
      }
      _ => panic!("expected merge job"),
    }
  }
}
