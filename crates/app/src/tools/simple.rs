//! M4 remaining file tools sharing one compact dialog form: Excel merge,
//! good/bad rows, split by lines, encoding, CSV diff, clean chars, group enum.
//! All work runs through core functions via `TaskEngine::run_simple_tool`.

use std::path::Path;
use std::time::Instant;

use cpui::Ui;
use easycsv_core::csv::{
  CleanCharsResult, CsvDiffResult, CsvEncodingResult, GroupEnumerateResult, SeparateResult,
  SplitLinesResult,
};
use easycsv_core::excel_merge::{ExcelMergeRequest, ExcelMergeResult};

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
  BatchSearch,
  CatCsv,
}

impl SimpleTool {
  #[allow(dead_code)]
  pub const ALL: [SimpleTool; 9] = [
    SimpleTool::MergeExcel,
    SimpleTool::Separate,
    SimpleTool::SplitLines,
    SimpleTool::Encoding,
    SimpleTool::CsvDiff,
    SimpleTool::Clean,
    SimpleTool::GroupEnum,
    SimpleTool::BatchSearch,
    SimpleTool::CatCsv,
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
      SimpleTool::BatchSearch => "batch-search",
      SimpleTool::CatCsv => "cat-csv",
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
      SimpleTool::BatchSearch => "tool_batch_search",
      SimpleTool::CatCsv => "tool_cat_csv",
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
      SimpleTool::BatchSearch => "tool_batch_search_sub",
      SimpleTool::CatCsv => "tool_cat_csv_sub",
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

/// Structured outcome of a simple file tool. The seven single-file tools keep
/// their typed core result so the sheet can render a tool-specific result
/// page (stats grid, path list, diff table) instead of a text blob.
pub enum SimpleToolOutcome {
  Merge(ExcelMergeResult),
  Separate(SeparateResult),
  SplitLines(SplitLinesResult),
  Encoding(CsvEncodingResult),
  CsvDiff(CsvDiffResult),
  Clean(CleanCharsResult),
  GroupEnum(GroupEnumerateResult),
  /// Batch filter / concatenate CSV (generic summary lines).
  Text(String),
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
  // Batch filter (批量筛选)
  pub batch_column: String,
  pub batch_filter_type: String,
  pub batch_text_operator: String,
  pub batch_number_operator: String,
  pub batch_value_mode: String,
  pub batch_manual_values: String,
  pub batch_extract_column: String,
  pub batch_case_insensitive: bool,
  // Concatenate CSV (合并 CSV)
  pub cat_union: bool,
  pub running: bool,
  pub started_at: Option<Instant>,
  pub result: Option<Result<SimpleToolOutcome, String>>,
  pub error: Option<String>,
  pub scroll_to_result: bool,
  /// Path the user asked to reveal from a result card (drained by the app).
  pub open_request: Option<String>,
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
      batch_column: String::new(),
      batch_filter_type: "text".to_string(),
      batch_text_operator: "equals".to_string(),
      batch_number_operator: "equals".to_string(),
      batch_value_mode: "manual".to_string(),
      batch_manual_values: String::new(),
      batch_extract_column: String::new(),
      batch_case_insensitive: false,
      cat_union: true,
      running: false,
      started_at: None,
      result: None,
      error: None,
      scroll_to_result: false,
      open_request: None,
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

  pub fn apply_finished(&mut self, tool_id: &str, result: Result<SimpleToolOutcome, String>) {
    if self.active.map(|tool| tool.id()) != Some(tool_id) {
      return;
    }
    self.running = false;
    self.started_at = None;
    self.scroll_to_result = true;
    self.result = Some(result);
  }

  pub fn take_open_request(&mut self) -> Option<String> {
    self.open_request.take()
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
      SimpleTool::BatchSearch => {
        let parent = Path::new(self.input_a.trim())
          .parent()
          .map(|parent| parent.display().to_string())
          .unwrap_or_default();
        if parent.is_empty() {
          ".".to_string()
        } else {
          parent
        }
      }
      SimpleTool::CatCsv => {
        let first = self
          .roots
          .iter()
          .find(|root| Path::new(root).extension().is_some())
          .cloned()
          .unwrap_or_else(|| self.roots.first().cloned().unwrap_or_default());
        if first.is_empty() {
          String::new()
        } else {
          let base = if Path::new(&first).is_dir() {
            Path::new(&first).join("merged")
          } else {
            Path::new(&first).to_path_buf()
          };
          default_sibling(&base.display().to_string(), "_cat", "csv")
        }
      }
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
      SimpleTool::BatchSearch => {
        if input_a.is_empty() {
          return Err(t(locale, "tool_error_need_file").to_string());
        }
        if self.batch_column.trim().is_empty() {
          return Err(t(locale, "batch_error_column").to_string());
        }
        if self.batch_value_mode == "manual" && self.batch_manual_values.trim().is_empty() {
          return Err(t(locale, "batch_error_values").to_string());
        }
        let config = crate::tools::batch_cat::BatchFilterConfig {
          input_file: input_a,
          output_dir: self.out_path.trim().to_string(),
          delimiter: if self.delimiter.trim().is_empty() {
            ",".to_string()
          } else {
            self.delimiter.trim().to_string()
          },
          column: self.batch_column.trim().to_string(),
          filter_type: self.batch_filter_type.clone(),
          text_operator: self.batch_text_operator.clone(),
          number_operator: self.batch_number_operator.clone(),
          value_mode: self.batch_value_mode.clone(),
          manual_values: self.batch_manual_values.clone(),
          extract_column: self.batch_extract_column.trim().to_string(),
          case_insensitive: self.batch_case_insensitive,
        };
        Ok((tool.id().to_string(), SimpleToolJob::BatchSearch(config)))
      }
      SimpleTool::CatCsv => {
        if self.roots.is_empty() {
          return Err(t(locale, "tool_error_need_sources").to_string());
        }
        let output = self.output_or_suggested();
        if output.trim().is_empty() {
          return Err(t(locale, "tool_error_need_output").to_string());
        }
        Ok((
          tool.id().to_string(),
          SimpleToolJob::CatCsv {
            roots: self.roots.clone(),
            recursive: self.recursive,
            output_path: output,
            union: self.cat_union,
          },
        ))
      }
    }
  }
}

/// Render the active simple-tool sheet; returns `(tool_id, job)` when the user
/// starts a run. The caller executes it via `TaskEngine::run_simple_tool`.
pub fn render_simple_dialog(
  ui: &mut Ui<'_>,
  state: &mut SimpleToolsState,
  locale: Locale,
) -> Option<(String, SimpleToolJob)> {
  super::simple_ui::render_simple_dialog(ui, state, locale)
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
