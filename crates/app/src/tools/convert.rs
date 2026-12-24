//! Unified format conversion tool (design 093): pick files/folders, choose a
//! target format, convert through core `convert_files` (xan from/to) with
//! per-file progress, cancellation, overwrite handling, and last-run record.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Instant;

use cpui::{FileDialog, Ui};
use easycsv_core::convert::{
  ConvertProgressEvent, ConvertRequest, ConvertScanResult, ConvertSourceFile, ConvertSummary,
  ConvertToOptions,
};

use crate::i18n::{Locale, t};
use crate::workbench::now_local_string;

pub const CONVERT_DIALOG_KEY: &str = "convert-format";

/// Main target list (design 093): xlsx/csv/json/jsonl/md/html/txt/latex/npy.
pub const TARGET_FORMATS: [(&str, &str); 9] = [
  ("xlsx", "convert_fmt_xlsx"),
  ("csv", "convert_fmt_csv"),
  ("json", "convert_fmt_json"),
  ("jsonl", "convert_fmt_jsonl"),
  ("md", "convert_fmt_md"),
  ("html", "convert_fmt_html"),
  ("txt", "convert_fmt_txt"),
  ("latex", "convert_fmt_latex"),
  ("npy", "convert_fmt_npy"),
];

pub fn is_target_format(value: &str) -> bool {
  TARGET_FORMATS.iter().any(|(id, _)| *id == value)
}

/// Smart default: all-CSV sources → Excel, otherwise → CSV (design 093).
pub fn default_target(files: &[ConvertSourceFile]) -> String {
  let supported: Vec<&ConvertSourceFile> = files.iter().filter(|file| file.supported).collect();
  if !supported.is_empty()
    && supported
      .iter()
      .all(|file| file.format.as_deref() == Some("csv"))
  {
    "xlsx".to_string()
  } else {
    "csv".to_string()
  }
}

#[derive(Clone, Debug)]
pub struct LastConvertRecord {
  pub target_format: String,
  pub out_dir_input: String,
  pub success: usize,
  pub failed: usize,
  pub skipped: usize,
  pub cancelled: bool,
  pub total: usize,
  pub elapsed_ms: u64,
  pub finished_at: String,
  pub output_paths: Vec<String>,
}

impl LastConvertRecord {
  pub fn from_json(raw: &str) -> Option<Self> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let target_format = value.get("targetFormat")?.as_str()?.to_string();
    let string_list = |key: &str| -> Vec<String> {
      value
        .get(key)
        .and_then(|list| list.as_array())
        .map(|list| {
          list
            .iter()
            .filter_map(|item| item.as_str().map(|text| text.to_string()))
            .collect()
        })
        .unwrap_or_default()
    };
    let number = |key: &str| value.get(key).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    Some(LastConvertRecord {
      target_format,
      out_dir_input: value
        .get("outDirInput")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string(),
      success: number("success"),
      failed: number("failed"),
      skipped: number("skipped"),
      cancelled: value
        .get("cancelled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false),
      total: number("total"),
      elapsed_ms: value.get("elapsedMs").and_then(|v| v.as_u64()).unwrap_or(0),
      finished_at: value
        .get("finishedAt")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string(),
      output_paths: string_list("outputPaths"),
    })
  }

  pub fn to_json(&self) -> String {
    serde_json::json!({
      "targetFormat": self.target_format,
      "outDirInput": self.out_dir_input,
      "success": self.success,
      "failed": self.failed,
      "skipped": self.skipped,
      "cancelled": self.cancelled,
      "total": self.total,
      "elapsedMs": self.elapsed_ms,
      "finishedAt": self.finished_at,
      "outputPaths": self.output_paths,
    })
    .to_string()
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileConvertState {
  Waiting,
  Started,
  Done,
  Failed,
  Skipped,
  Cancelled,
}

impl FileConvertState {
  fn from_status(status: &str) -> Option<Self> {
    match status {
      "started" => Some(FileConvertState::Started),
      "done" => Some(FileConvertState::Done),
      "failed" => Some(FileConvertState::Failed),
      "skipped" => Some(FileConvertState::Skipped),
      "cancelled" => Some(FileConvertState::Cancelled),
      _ => None,
    }
  }

  fn label_key(self) -> &'static str {
    match self {
      FileConvertState::Waiting => "convert_waiting",
      FileConvertState::Started => "convert_started",
      FileConvertState::Done => "convert_done",
      FileConvertState::Failed => "convert_failed",
      FileConvertState::Skipped => "convert_skipped",
      FileConvertState::Cancelled => "convert_cancelled",
    }
  }
}

#[derive(Clone, Debug, Default)]
pub struct FileConvertStatus {
  pub state: Option<FileConvertState>,
  pub output_path: Option<String>,
  pub error: Option<String>,
}

#[derive(Default)]
pub struct ConvertActions {
  /// `(roots, recursive)`
  pub scan: Option<(Vec<String>, bool)>,
  /// `(run_id, request)`
  pub start: Option<(String, ConvertRequest)>,
  pub cancel: Option<String>,
  pub reveal: Vec<String>,
  pub clear_last: bool,
}

pub struct ConvertToolState {
  pub roots: Vec<String>,
  pub excluded: HashSet<String>,
  pub files: Vec<ConvertSourceFile>,
  pub warnings: Vec<String>,
  pub scanning: bool,
  pub scan_error: Option<String>,
  pub recursive: bool,
  pub target: String,
  pub target_chosen: bool,
  pub out_custom: bool,
  pub out_dir: String,
  pub running: bool,
  pub cancelling: bool,
  pub run_id: Option<String>,
  pub run_paths: Vec<String>,
  pub statuses: HashMap<String, FileConvertStatus>,
  pub progress: Option<ConvertProgressEvent>,
  pub started_at: Option<Instant>,
  pub summary: Option<ConvertSummary>,
  pub error: Option<String>,
  pub last: Option<LastConvertRecord>,
  pub last_applied: bool,
  pub scroll_to_result: bool,
  run_seq: u64,
}

impl ConvertToolState {
  pub fn new(last: Option<LastConvertRecord>) -> Self {
    ConvertToolState {
      roots: Vec::new(),
      excluded: HashSet::new(),
      files: Vec::new(),
      warnings: Vec::new(),
      scanning: false,
      scan_error: None,
      recursive: false,
      target: "csv".to_string(),
      target_chosen: false,
      out_custom: false,
      out_dir: String::new(),
      running: false,
      cancelling: false,
      run_id: None,
      run_paths: Vec::new(),
      statuses: HashMap::new(),
      progress: None,
      started_at: None,
      summary: None,
      error: None,
      last,
      last_applied: false,
      scroll_to_result: false,
      run_seq: 0,
    }
  }

  /// Replay the remembered target/out-dir once when the dialog is first opened.
  pub fn apply_last_if_needed(&mut self) {
    if self.last_applied {
      return;
    }
    self.last_applied = true;
    if let Some(last) = &self.last {
      if is_target_format(&last.target_format) {
        self.target = last.target_format.clone();
        self.target_chosen = true;
      }
      if !last.out_dir_input.trim().is_empty() {
        self.out_custom = true;
        self.out_dir = last.out_dir_input.clone();
      }
    }
  }

  pub fn add_roots(&mut self, paths: impl IntoIterator<Item = String>) {
    for path in paths {
      if !path.is_empty() && !self.roots.contains(&path) {
        self.roots.push(path);
      }
    }
  }

  pub fn clear_sources(&mut self) {
    self.roots.clear();
    self.excluded.clear();
    self.files.clear();
    self.warnings.clear();
    self.scan_error = None;
    self.scanning = false;
    self.summary = None;
    self.statuses.clear();
    self.run_paths.clear();
    self.progress = None;
    self.error = None;
  }

  /// Returns `(roots, recursive)` when a scan should be launched.
  pub fn prepare_scan(&mut self) -> Option<(Vec<String>, bool)> {
    self.scan_error = None;
    self.summary = None;
    self.statuses.clear();
    self.run_paths.clear();
    self.progress = None;
    self.error = None;
    if self.roots.is_empty() {
      self.files.clear();
      self.warnings.clear();
      self.scanning = false;
      return None;
    }
    self.scanning = true;
    Some((self.roots.clone(), self.recursive))
  }

  pub fn apply_scan_result(&mut self, result: Result<ConvertScanResult, String>) {
    self.scanning = false;
    if self.roots.is_empty() {
      self.files.clear();
      self.warnings.clear();
      return;
    }
    match result {
      Ok(scan) => {
        self.warnings = scan.warnings;
        self.scan_error = None;
        self.files = scan
          .files
          .into_iter()
          .filter(|file| !self.excluded.contains(&file.path))
          .collect();
        if !self.target_chosen {
          self.target = default_target(&self.files);
        }
      }
      Err(error) => {
        self.files.clear();
        self.warnings.clear();
        self.scan_error = Some(error);
      }
    }
  }

  pub fn supported_count(&self) -> usize {
    self.files.iter().filter(|file| file.supported).count()
  }

  pub fn cancel_requested(&mut self) -> Option<String> {
    if self.running && !self.cancelling {
      self.cancelling = true;
      self.run_id.clone()
    } else {
      None
    }
  }

  /// Validate and snapshot a conversion request, moving the tool into the
  /// running state. Errors are returned for inline display.
  pub fn perform_start(&mut self, locale: Locale) -> Result<(String, ConvertRequest), String> {
    if self.running || self.scanning {
      return Err(String::new());
    }
    if self.scan_error.is_some() {
      return Err(String::new());
    }
    let files: Vec<String> = self
      .files
      .iter()
      .filter(|file| file.supported)
      .map(|file| file.path.clone())
      .collect();
    if files.is_empty() {
      return Err(t(locale, "convert_error_no_files").to_string());
    }
    if !is_target_format(&self.target) {
      return Err(t(locale, "convert_error_bad_target").to_string());
    }
    if self.out_custom && self.out_dir.trim().is_empty() {
      return Err(t(locale, "convert_error_no_out_dir").to_string());
    }
    self.run_seq += 1;
    let run_id = format!("convert-{}", self.run_seq);
    self.running = true;
    self.cancelling = false;
    self.error = None;
    self.summary = None;
    self.progress = None;
    self.started_at = Some(Instant::now());
    self.statuses.clear();
    self.run_paths = files.clone();
    for path in &files {
      self
        .statuses
        .insert(path.clone(), FileConvertStatus::default());
    }
    self.run_id = Some(run_id.clone());
    let request = ConvertRequest {
      files,
      source_format: None,
      target_format: self.target.clone(),
      out_dir: if self.out_custom {
        Some(self.out_dir.trim().to_string())
      } else {
        None
      },
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    Ok((run_id, request))
  }

  pub fn apply_progress(&mut self, event: ConvertProgressEvent) {
    if self.run_id.as_deref() != Some(event.run_id.as_str()) {
      return;
    }
    let entry = self.statuses.entry(event.path.clone()).or_default();
    if let Some(state) = FileConvertState::from_status(&event.status) {
      entry.state = Some(state);
    }
    if event.output_path.is_some() {
      entry.output_path = event.output_path.clone();
    }
    if let Some(error) = &event.error {
      entry.error = Some(error.clone());
    }
    self.progress = Some(event);
  }

  /// Apply the finished summary; returns the serialized last record to persist
  /// when the batch completed (successfully or partially).
  pub fn apply_finished(
    &mut self,
    run_id: &str,
    result: Result<ConvertSummary, String>,
  ) -> Option<String> {
    if self.run_id.as_deref() != Some(run_id) {
      return None;
    }
    self.running = false;
    self.cancelling = false;
    self.started_at = None;
    match result {
      Ok(summary) => {
        for entry in &summary.results {
          let status = self.statuses.entry(entry.path.clone()).or_default();
          if let Some(state) = FileConvertState::from_status(&entry.status) {
            status.state = Some(state);
          }
          if entry.output_path.is_some() {
            status.output_path = entry.output_path.clone();
          }
          if let Some(error) = &entry.error {
            status.error = Some(error.clone());
          }
        }
        if summary.cancelled {
          for path in &self.run_paths {
            let status = self.statuses.entry(path.clone()).or_default();
            if matches!(
              status.state,
              None | Some(FileConvertState::Waiting) | Some(FileConvertState::Started)
            ) {
              status.state = Some(FileConvertState::Cancelled);
            }
          }
        }
        let output_paths: Vec<String> = summary
          .results
          .iter()
          .filter(|entry| entry.status == "done")
          .filter_map(|entry| entry.output_path.clone())
          .collect();
        let record = LastConvertRecord {
          target_format: self.target.clone(),
          out_dir_input: if self.out_custom {
            self.out_dir.trim().to_string()
          } else {
            String::new()
          },
          success: summary.success,
          failed: summary.failed,
          skipped: summary.skipped,
          cancelled: summary.cancelled,
          total: summary.total,
          elapsed_ms: summary.elapsed_ms,
          finished_at: now_local_string(),
          output_paths,
        };
        let json = record.to_json();
        self.last = Some(record);
        self.last_applied = true;
        self.scroll_to_result = true;
        self.summary = Some(summary);
        Some(json)
      }
      Err(error) => {
        self.error = Some(error);
        for path in &self.run_paths {
          let status = self.statuses.entry(path.clone()).or_default();
          if matches!(
            status.state,
            None | Some(FileConvertState::Waiting) | Some(FileConvertState::Started)
          ) {
            status.state = Some(FileConvertState::Failed);
          }
        }
        None
      }
    }
  }

  /// Clear the visible result and remembered last record.
  pub fn clear_record(&mut self) {
    self.summary = None;
    self.statuses.clear();
    self.run_paths.clear();
    self.progress = None;
    self.error = None;
    self.last = None;
  }

  /// Unique output directories/files to reveal for the most recent run.
  pub fn reveal_targets(&self) -> Vec<String> {
    if let Some(summary) = &self.summary {
      let done: Vec<String> = summary
        .results
        .iter()
        .filter(|entry| entry.status == "done")
        .filter_map(|entry| entry.output_path.clone())
        .collect();
      if !done.is_empty() {
        return done;
      }
      if self.out_custom && !self.out_dir.trim().is_empty() {
        return vec![self.out_dir.trim().to_string()];
      }
      let mut dirs: Vec<String> = Vec::new();
      for path in &self.run_paths {
        if let Some(parent) = Path::new(path).parent() {
          let dir = parent.display().to_string();
          if !dirs.contains(&dir) {
            dirs.push(dir);
          }
        }
      }
      return dirs;
    }
    if let Some(last) = &self.last {
      if !last.output_paths.is_empty() {
        return last.output_paths.clone();
      }
      if !last.out_dir_input.trim().is_empty() {
        return vec![last.out_dir_input.trim().to_string()];
      }
    }
    Vec::new()
  }
}

fn file_name(path: &str) -> String {
  Path::new(path)
    .file_name()
    .and_then(|name| name.to_str())
    .unwrap_or(path)
    .to_string()
}

fn format_badge(format: Option<&str>, supported: bool, locale: Locale) -> String {
  if !supported {
    return t(locale, "convert_unsupported").to_string();
  }
  format
    .unwrap_or("?")
    .trim_start_matches('.')
    .to_ascii_uppercase()
}

/// Render the modal conversion dialog; the caller opens it with
/// `ui.open_dialog(CONVERT_DIALOG_KEY)` and drains the returned actions.
pub fn render_convert_dialog(
  ui: &mut Ui<'_>,
  tool: &mut ConvertToolState,
  locale: Locale,
) -> ConvertActions {
  let mut actions = ConvertActions::default();
  if !ui.is_dialog_open(CONVERT_DIALOG_KEY) {
    return actions;
  }
  let theme = ui.theme();
  let mut remove_index: Option<usize> = None;
  let mut rescan = false;
  let mut clear_sources = false;
  let mut start_clicked = false;
  let mut close_clicked = false;
  let mut cancel_clicked = false;
  let mut clear_record = false;
  let mut reveal_clicked = false;
  let mut pick_out_dir = false;
  let mut add_files = false;
  let mut add_folder = false;
  let mut switch_custom = false;
  let mut switch_same = false;
  let mut choose_target: Option<String> = None;

  ui.dialog(CONVERT_DIALOG_KEY)
    .title(t(locale, "convert_title"))
    .children(|ui| {
      ui.column().w(480.0).gap(10).children(|ui| {
        ui.text(t(locale, "convert_subtitle"))
          .text_sm()
          .text_color(theme.muted_foreground);

        let (_, scroll_area) = ui
          .scroll()
          .w_fill()
          .h(440.0)
          .gap(10)
          .children_with_response(|ui| {
            // ---- 1. sources ----
            ui.text(t(locale, "convert_sources"))
              .font_medium()
              .text_color(theme.foreground);
            ui.row().w_fill().gap(6).items_center().children(|ui| {
              if ui
                .button(t(locale, "convert_add_files"))
                .small()
                .outline()
                .disabled(tool.running)
                .clicked()
              {
                add_files = true;
              }
              if ui
                .button(t(locale, "convert_add_folder"))
                .small()
                .outline()
                .disabled(tool.running)
                .clicked()
              {
                add_folder = true;
              }
              if ui
                .checkbox(&mut tool.recursive, t(locale, "convert_recursive"))
                .disabled(tool.running)
                .changed()
              {
                rescan = true;
              }
              ui.spacer();
              if !tool.roots.is_empty() && !tool.running {
                if ui
                  .button(t(locale, "convert_clear"))
                  .small()
                  .outline()
                  .clicked()
                {
                  clear_sources = true;
                }
              }
            });
            if tool.scanning {
              ui.row().gap(8).items_center().children(|ui| {
                let _ = ui.spinner();
                ui.text(t(locale, "convert_scanning")).text_sm().muted();
              });
            }
            if let Some(error) = &tool.scan_error {
              ui.text(format!("{}: {}", t(locale, "convert_scan_failed"), error))
                .text_sm()
                .text_color(theme.danger);
            }
            for warning in tool.warnings.iter().take(2) {
              ui.text(warning.clone()).text_sm().muted();
            }
            ui.text(format_args!(
              "{} {} · {} {}",
              tool.files.len(),
              t(locale, "convert_files_unit"),
              t(locale, "convert_supported"),
              tool.supported_count()
            ))
            .text_sm()
            .muted();
            ui.scroll()
              .w_fill()
              .h(108.0)
              .p(6)
              .gap(4)
              .rounded(8)
              .border(1.0, theme.border)
              .children(|ui| {
                if tool.files.is_empty() && !tool.scanning {
                  ui.text(t(locale, "convert_no_files")).text_sm().muted();
                }
                for (index, file) in tool.files.iter().enumerate() {
                  ui.row().w_fill().gap(6).items_center().children(|ui| {
                    ui.text(file.name.clone())
                      .text_sm()
                      .text_color(if file.supported {
                        theme.foreground
                      } else {
                        theme.muted_foreground
                      });
                    ui.spacer();
                    let badge = format_badge(file.format.as_deref(), file.supported, locale);
                    ui.badge(badge);
                    if !tool.running {
                      if ui
                        .button("×")
                        .small()
                        .outline()
                        .disabled(tool.running)
                        .clicked()
                      {
                        remove_index = Some(index);
                      }
                    }
                  });
                }
              });

            // ---- 2. target ----
            ui.text(t(locale, "convert_target"))
              .font_medium()
              .text_color(theme.foreground);
            for chunk in TARGET_FORMATS.chunks(4) {
              ui.row().w_fill().gap(6).children(|ui| {
                for (id, key) in chunk {
                  let active = tool.target == *id;
                  let clicked = if active {
                    ui.button(t(locale, key))
                      .small()
                      .primary()
                      .disabled(tool.running)
                      .clicked()
                  } else {
                    ui.button(t(locale, key))
                      .small()
                      .outline()
                      .disabled(tool.running)
                      .clicked()
                  };
                  if clicked {
                    choose_target = Some((*id).to_string());
                  }
                }
              });
            }

            // ---- 3. output ----
            ui.text(t(locale, "convert_output"))
              .font_medium()
              .text_color(theme.foreground);
            ui.row().w_fill().gap(6).items_center().children(|ui| {
              if !tool.out_custom {
                if ui
                  .button(t(locale, "convert_out_same"))
                  .small()
                  .primary()
                  .disabled(tool.running)
                  .clicked()
                {
                  switch_same = true;
                }
              } else if ui
                .button(t(locale, "convert_out_same"))
                .small()
                .outline()
                .disabled(tool.running)
                .clicked()
              {
                switch_same = true;
              }
              if tool.out_custom {
                if ui
                  .button(t(locale, "convert_out_custom"))
                  .small()
                  .primary()
                  .disabled(tool.running)
                  .clicked()
                {
                  switch_custom = true;
                }
              } else if ui
                .button(t(locale, "convert_out_custom"))
                .small()
                .outline()
                .disabled(tool.running)
                .clicked()
              {
                switch_custom = true;
              }
            });
            ui.row().w_fill().gap(6).items_center().children(|ui| {
              let resp = ui
                .text_input(&mut tool.out_dir)
                .placeholder(t(locale, "convert_out_placeholder"))
                .w_fill()
                .disabled(!tool.out_custom || tool.running)
                .response();
              if ui
                .button(t(locale, "convert_out_pick"))
                .small()
                .outline()
                .disabled(!tool.out_custom || tool.running)
                .clicked()
              {
                pick_out_dir = true;
              }
              let _ = resp;
            });
            ui.text(t(locale, "convert_overwrite_hint"))
              .text_sm()
              .text_color(theme.danger);

            // ---- progress / result ----
            if tool.running {
              let elapsed = tool
                .started_at
                .map(|started| started.elapsed().as_secs_f32())
                .unwrap_or(0.0);
              let progress_text = match &tool.progress {
                Some(event) if event.status == "started" => format!(
                  "{} {}/{} · {} {} · {:.1}s",
                  t(locale, "convert_running"),
                  event.index,
                  event.total,
                  t(locale, "convert_current"),
                  event.name,
                  elapsed
                ),
                Some(event) => format!(
                  "{} {}/{} · {:.1}s",
                  t(locale, "convert_running"),
                  event.index,
                  event.total,
                  elapsed
                ),
                None => format!("{} · {:.1}s", t(locale, "convert_running"), elapsed),
              };
              ui.row().w_fill().gap(8).items_center().children(|ui| {
                let _ = ui.spinner();
                ui.text(progress_text).text_sm().muted();
                if tool.cancelling {
                  ui.spacer();
                  ui.text(t(locale, "convert_cancel_requested"))
                    .text_sm()
                    .text_color(theme.danger);
                }
              });
            }
            if let Some(error) = &tool.error {
              ui.text(format!("{}: {}", t(locale, "convert_failed_prefix"), error))
                .text_sm()
                .text_color(theme.danger);
            }
            if let Some(summary) = &tool.summary {
              ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text(format!(
                  "{} · {} {} · {} {} · {} {} · {:.1}s",
                  if summary.cancelled {
                    t(locale, "convert_cancelled")
                  } else {
                    t(locale, "convert_finished")
                  },
                  t(locale, "convert_success"),
                  summary.success,
                  t(locale, "convert_failed"),
                  summary.failed,
                  t(locale, "convert_skipped"),
                  summary.skipped,
                  summary.elapsed_ms as f32 / 1000.0,
                ))
                .font_medium()
                .text_color(theme.foreground);
              });
              if !tool.reveal_targets().is_empty()
                && ui
                  .button(t(locale, "convert_open_output"))
                  .small()
                  .outline()
                  .clicked()
              {
                reveal_clicked = true;
              }
              if ui
                .button(t(locale, "convert_clear_record"))
                .small()
                .outline()
                .clicked()
              {
                clear_record = true;
              }
            } else if let (Some(last), false) = (&tool.last, tool.running) {
              let target_label = TARGET_FORMATS
                .iter()
                .find(|(id, _)| *id == last.target_format)
                .map(|(_, key)| t(locale, key))
                .unwrap_or("");
              ui.text(format_args!(
                "{}: {} {} → {} · {} {} · {} {} · {} {} · {:.1}s · {}",
                t(locale, "convert_last"),
                last.total,
                t(locale, "convert_files_unit"),
                target_label,
                t(locale, "convert_success"),
                last.success,
                t(locale, "convert_failed"),
                last.failed,
                t(locale, "convert_skipped"),
                last.skipped,
                last.elapsed_ms as f32 / 1000.0,
                last.finished_at
              ))
              .text_sm()
              .muted();
              ui.row().w_fill().gap(6).items_center().children(|ui| {
                if !tool.reveal_targets().is_empty()
                  && ui
                    .button(t(locale, "convert_open_output"))
                    .small()
                    .outline()
                    .clicked()
                {
                  reveal_clicked = true;
                }
                if ui
                  .button(t(locale, "convert_clear_record"))
                  .small()
                  .outline()
                  .clicked()
                {
                  clear_record = true;
                }
              });
            }
            if !tool.run_paths.is_empty() && (tool.running || tool.summary.is_some()) {
              ui.scroll()
                .w_fill()
                .h(96.0)
                .p(6)
                .gap(3)
                .rounded(8)
                .border(1.0, theme.border)
                .children(|ui| {
                  for path in &tool.run_paths {
                    let status = tool.statuses.get(path).cloned().unwrap_or_default();
                    let state = status.state.unwrap_or(FileConvertState::Waiting);
                    ui.row().w_fill().gap(6).items_center().children(|ui| {
                      ui.text(file_name(path))
                        .text_sm()
                        .text_color(theme.foreground);
                      if state == FileConvertState::Done {
                        if let Some(output) = &status.output_path {
                          ui.text(format!("→ {}", file_name(output)))
                            .text_sm()
                            .muted();
                        }
                      } else if let Some(error) = &status.error {
                        ui.text(one_line(error)).text_sm().text_color(theme.danger);
                      }
                      ui.spacer();
                      ui.text(t(locale, state.label_key()))
                        .text_sm()
                        .text_color(match state {
                          FileConvertState::Failed => theme.danger,
                          FileConvertState::Done => theme.foreground,
                          _ => theme.muted_foreground,
                        });
                    });
                  }
                });
            }
          });
        if std::mem::take(&mut tool.scroll_to_result) {
          ui.scroll_to_end(&scroll_area);
        }

        // ---- footer actions ----
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          if tool.running {
            ui.text(format_args!(
              "{} {} → {}",
              t(locale, "convert_will_convert"),
              tool.run_paths.len(),
              TARGET_FORMATS
                .iter()
                .find(|(id, _)| *id == tool.target)
                .map(|(_, key)| t(locale, key))
                .unwrap_or("")
            ))
            .text_sm()
            .muted();
            ui.spacer();
            if ui
              .button(t(locale, "convert_cancel"))
              .danger()
              .disabled(tool.cancelling)
              .clicked()
            {
              cancel_clicked = true;
            }
          } else {
            ui.text(format_args!(
              "{} {} {} → {}",
              t(locale, "convert_will_convert"),
              tool.supported_count(),
              t(locale, "convert_files_unit"),
              TARGET_FORMATS
                .iter()
                .find(|(id, _)| *id == tool.target)
                .map(|(_, key)| t(locale, key))
                .unwrap_or("")
            ))
            .text_sm()
            .muted();
            ui.spacer();
            if ui
              .button(t(locale, "convert_close"))
              .small()
              .outline()
              .clicked()
            {
              close_clicked = true;
            }
            let can_start = !tool.scanning
              && !tool.scan_error.is_some()
              && tool.supported_count() > 0
              && !(tool.out_custom && tool.out_dir.trim().is_empty());
            if ui
              .button(t(locale, "convert_start"))
              .primary()
              .disabled(!can_start)
              .clicked()
            {
              start_clicked = true;
            }
          }
        });
      });
    });

  if add_files {
    let dialog = FileDialog::open_files()
      .title(t(locale, "convert_add_files"))
      .filter(
        "CSV / Tabular",
        &[
          "csv", "tsv", "xlsx", "xls", "xlsb", "ods", "json", "jsonl", "ndjson", "md", "markdown",
          "html", "htm", "txt", "tex", "latex", "npy", "toml", "tar", "raw",
        ],
      );
    ui.show_file_dialog("convert-add-files", dialog);
  }
  if add_folder {
    let dialog = FileDialog::open_folder().title(t(locale, "convert_add_folder"));
    ui.show_file_dialog("convert-add-folder", dialog);
  }
  if pick_out_dir {
    let mut dialog = FileDialog::open_folder().title(t(locale, "convert_out_pick"));
    if let Some(directory) = crate::task::parent_dir(tool.out_dir.trim()) {
      dialog = dialog.directory(directory);
    }
    ui.show_file_dialog("convert-out-dir", dialog);
  }
  if let Some(index) = remove_index {
    if index < tool.files.len() {
      let removed = tool.files.remove(index);
      tool.excluded.insert(removed.path);
    }
  }
  if clear_sources {
    tool.clear_sources();
  }
  if rescan && !tool.running {
    if let Some(scan) = tool.prepare_scan() {
      actions.scan = Some(scan);
    }
  }
  if let Some(target) = choose_target {
    tool.target = target;
    tool.target_chosen = true;
  }
  if switch_custom {
    tool.out_custom = true;
  }
  if switch_same {
    tool.out_custom = false;
  }
  if start_clicked {
    match tool.perform_start(locale) {
      Ok((run_id, request)) => actions.start = Some((run_id, request)),
      Err(message) => {
        if !message.is_empty() {
          tool.error = Some(message);
        }
      }
    }
  }
  if cancel_clicked {
    if let Some(run_id) = tool.cancel_requested() {
      actions.cancel = Some(run_id);
    }
  }
  if reveal_clicked {
    actions.reveal = tool.reveal_targets();
  }
  if clear_record {
    tool.clear_record();
    actions.clear_last = true;
  }
  if close_clicked {
    ui.close_dialog(CONVERT_DIALOG_KEY);
  }
  if ui.dialog_dismissed(CONVERT_DIALOG_KEY) {
    // Closing the dialog does not cancel the running batch (design 077): the
    // menu keeps showing its timer and reopening restores progress/result.
  }
  actions
}

fn one_line(text: &str) -> String {
  crate::workbench::one_line(text)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn source(path: &str, format: Option<&str>, supported: bool) -> ConvertSourceFile {
    ConvertSourceFile {
      path: path.to_string(),
      name: file_name(path),
      format: format.map(|value| value.to_string()),
      supported,
    }
  }

  #[test]
  fn default_target_is_excel_for_all_csv_sources_else_csv() {
    let csv_files = vec![
      source("a.csv", Some("csv"), true),
      source("b.csv", Some("csv"), true),
    ];
    assert_eq!(default_target(&csv_files), "xlsx");
    let mixed = vec![
      source("a.csv", Some("csv"), true),
      source("b.json", Some("json"), true),
    ];
    assert_eq!(default_target(&mixed), "csv");
    assert_eq!(default_target(&[]), "csv");
    let only_unsupported = vec![source("c.xyz", None, false)];
    assert_eq!(default_target(&only_unsupported), "csv");
  }

  #[test]
  fn last_convert_record_round_trips_and_tolerates_bad_json() {
    let record = LastConvertRecord {
      target_format: "xlsx".into(),
      out_dir_input: "D:/out".into(),
      success: 2,
      failed: 1,
      skipped: 0,
      cancelled: false,
      total: 3,
      elapsed_ms: 420,
      finished_at: "2026-12-24 12:00:00".into(),
      output_paths: vec!["D:/out/a.xlsx".into()],
    };
    let parsed = LastConvertRecord::from_json(&record.to_json()).expect("valid record");
    assert_eq!(parsed.target_format, "xlsx");
    assert_eq!(parsed.success, 2);
    assert_eq!(parsed.elapsed_ms, 420);
    assert_eq!(parsed.output_paths, vec!["D:/out/a.xlsx".to_string()]);
    assert!(LastConvertRecord::from_json("not json").is_none());
    assert!(LastConvertRecord::from_json("{}").is_none());
  }

  #[test]
  fn progress_and_cancelled_summary_update_file_statuses() {
    let mut tool = ConvertToolState::new(None);
    tool.add_roots(["a.csv".to_string(), "b.csv".to_string()]);
    tool.apply_scan_result(Ok(ConvertScanResult {
      files: vec![
        source("a.csv", Some("csv"), true),
        source("b.csv", Some("csv"), true),
      ],
      warnings: vec![],
    }));
    assert_eq!(tool.target, "xlsx");
    let (run_id, request) = tool.perform_start(Locale::En).expect("starts");
    assert_eq!(request.target_format, "xlsx");
    assert_eq!(tool.cancel_requested().as_deref(), Some(run_id.as_str()));
    assert!(tool.cancelling);
    assert!(tool.cancel_requested().is_none());
    tool.apply_progress(ConvertProgressEvent {
      run_id: run_id.clone(),
      index: 1,
      total: 2,
      path: "a.csv".into(),
      name: "a.csv".into(),
      status: "done".into(),
      output_path: Some("a.xlsx".into()),
      error: None,
      elapsed_ms: Some(10),
    });
    assert_eq!(
      tool.statuses.get("a.csv").and_then(|status| status.state),
      Some(FileConvertState::Done)
    );
    let json = tool
      .apply_finished(
        &run_id,
        Ok(ConvertSummary {
          results: vec![easycsv_core::convert::ConvertFileResult {
            path: "a.csv".into(),
            name: "a.csv".into(),
            status: "done".into(),
            output_path: Some("a.xlsx".into()),
            error: None,
            elapsed_ms: 10,
          }],
          success: 1,
          failed: 0,
          skipped: 0,
          cancelled: true,
          total: 2,
          elapsed_ms: 25,
        }),
      )
      .expect("record to save");
    assert!(json.contains("\"cancelled\":true"));
    assert_eq!(
      tool.statuses.get("b.csv").and_then(|status| status.state),
      Some(FileConvertState::Cancelled)
    );
    assert!(!tool.running);
    assert_eq!(
      tool.last.as_ref().unwrap().output_paths,
      vec!["a.xlsx".to_string()]
    );
  }
}
