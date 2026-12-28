//! Background task runtime and event channel.
//!
//! Work runs on a tokio runtime off the UI thread and reports back through
//! `mpsc::Sender<AppEvent>`; the immediate-mode UI drains events at the start of
//! a frame and requests repaint while tasks are pending.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use easycsv_core::config::AppConfig;
use easycsv_core::convert::{
  ConvertProgressEvent, ConvertRequest, ConvertScanResult, ConvertSummary,
};
use easycsv_core::csv::{CsvData, ParsedTable};
use easycsv_core::events::{CoreEvent, EventSink};
use easycsv_core::excel_merge::ExcelMergeRequest;
use easycsv_core::pipeline::{CommandParameter, ExecutionResult, PipelineCommand};
use easycsv_core::tabular::{DuckdbTableInfo, TabularData};
use easycsv_core::update::UpdateInfo;

use crate::i18n::{Locale, t};
use tokio::runtime::Runtime;

pub struct PipelineOutcome {
  pub execution: ExecutionResult,
  pub table: Option<ParsedTable>,
  pub parse_error: Option<String>,
}

pub enum AppEvent {
  CsvLoaded {
    tab_id: String,
    path: String,
    result: Result<CsvData, String>,
  },
  XanChecked(bool),
  PipelineFinished {
    run_id: String,
    result: Result<PipelineOutcome, String>,
    elapsed_ms: u64,
  },
  CsvExported {
    tab_id: String,
    path: String,
    result: Result<(), String>,
  },
  SampleReady(Result<String, String>),
  HistoryLoaded(Result<String, String>),
  HistoryCleared(Result<(), String>),
  ProfileLoaded {
    tab_id: String,
    result: Result<Vec<Vec<String>>, String>,
  },
  VersionsLoaded {
    tab_id: String,
    result: Result<String, String>,
  },
  VersionsSaved {
    tab_id: String,
    result: Result<(), String>,
  },
  ConvertScanned(Result<ConvertScanResult, String>),
  ConvertProgress(ConvertProgressEvent),
  ConvertFinished {
    run_id: String,
    result: Result<ConvertSummary, String>,
  },
  SimpleToolFinished {
    tool_id: String,
    result: Result<String, String>,
  },
  TemplatesLoaded(Result<String, String>),
  DuckdbTablesLoaded(Result<Vec<DuckdbTableInfo>, String>),
  DuckdbPreviewLoaded(Result<TabularData, String>),
  SettingsLoaded(Result<AppConfig, String>),
  SettingsSaved {
    config: AppConfig,
    result: Result<(), String>,
  },
  UpdateChecked {
    manual: bool,
    result: Result<UpdateInfo, String>,
  },
  PluginCatalogLoaded(Result<easycsv_core::plugin_catalog::CatalogView, String>),
  PluginProgress(easycsv_core::plugin_install::PluginProgress),
  PluginInstallFinished {
    name: String,
    result: Result<easycsv_core::plugins::PluginStatus, String>,
  },
  PluginUninstalled {
    name: String,
    result: Result<(), String>,
  },
  AiKeyLoaded {
    provider: String,
    result: Result<String, String>,
  },
  AiStreamDelta {
    request_id: u64,
    delta: String,
  },
  AiChatFinished {
    request_id: u64,
    result: Result<easycsv_core::ai::AIResponse, String>,
  },
  AiSessionsLoaded(Result<String, String>),
  AiSessionLoaded {
    session_id: String,
    result: Result<String, String>,
  },
}

/// Single-shot file tool jobs (M4 remaining tools) executed off the UI thread.
pub enum SimpleToolJob {
  MergeExcel(ExcelMergeRequest),
  Separate {
    path: String,
    delimiter: String,
    expected_columns: Option<String>,
    skiprows: usize,
    out_dir: Option<String>,
    no_headers: bool,
  },
  SplitLines {
    path: String,
    lines_per_file: usize,
    out_dir: Option<String>,
    no_headers: bool,
  },
  Encoding {
    input_path: String,
    output_path: String,
    source_encoding: String,
    target_encoding: String,
  },
  CsvDiff {
    file_a: String,
    file_b: String,
    delimiter_a: String,
    delimiter_b: String,
    key_columns: Option<Vec<usize>>,
  },
  Clean {
    path: String,
    out_path: String,
    remove_cr: bool,
    merge_blank_lines: bool,
    tab_to_space: bool,
    remove_quotes: bool,
    custom_chars: Option<String>,
    merge_quoted_newlines: bool,
  },
  GroupEnum {
    path: String,
    group_by_column: String,
    index_column: String,
    sorted: bool,
    skiprows: usize,
    quoting: bool,
    flexible: bool,
    delimiter: Option<String>,
    out_dir: Option<String>,
  },
  BatchSearch(crate::tools::batch_cat::BatchFilterConfig),
  CatCsv {
    roots: Vec<String>,
    recursive: bool,
    output_path: String,
    union: bool,
  },
}

struct ConvertSink {
  tx: Sender<AppEvent>,
}

impl EventSink for ConvertSink {
  fn emit(&self, event: CoreEvent) {
    if let CoreEvent::ConvertProgress(value) = event {
      if let Ok(progress) = serde_json::from_value::<ConvertProgressEvent>(value) {
        let _ = self.tx.send(AppEvent::ConvertProgress(progress));
      }
    }
  }
}

/// Build the `xan filter <expression>` command list for the M1 vertical slice.
pub fn build_filter_commands(expressions: &[String]) -> Vec<PipelineCommand> {
  expressions
    .iter()
    .enumerate()
    .map(|(index, expression)| PipelineCommand {
      name: "filter".to_string(),
      id: Some(format!("filter-{}", index + 1)),
      parameters: vec![CommandParameter {
        name: "expression".to_string(),
        value: expression.trim().to_string(),
        is_positional: Some(true),
      }],
    })
    .collect()
}

/// Default export filename beside the source CSV: `<stem>_filtered.csv`.
pub fn default_export_name(input_path: &str) -> String {
  let stem = Path::new(input_path)
    .file_stem()
    .and_then(|value| value.to_str())
    .filter(|value| !value.is_empty())
    .unwrap_or("output");
  format!("{stem}_filtered.csv")
}

pub fn parent_dir(input_path: &str) -> Option<PathBuf> {
  Path::new(input_path)
    .parent()
    .map(|path| path.to_path_buf())
}

pub struct TaskEngine {
  tx: Sender<AppEvent>,
  rx: Receiver<AppEvent>,
  runtime: Runtime,
  pending: usize,
}

impl TaskEngine {
  pub fn new() -> Self {
    let (tx, rx) = mpsc::channel();
    let runtime = tokio::runtime::Builder::new_multi_thread()
      .worker_threads(2)
      .thread_name("easycsv-task")
      .enable_all()
      .build()
      .expect("failed to start tokio runtime");
    TaskEngine {
      tx,
      rx,
      runtime,
      pending: 0,
    }
  }

  /// Read a CSV preview through the core crate (no Tauri command layer).
  pub fn open_csv(
    &mut self,
    tab_id: String,
    path: String,
    fallback_delimiter: String,
    force_delimiter: bool,
  ) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let delimiter = if force_delimiter {
        Some(fallback_delimiter.clone())
      } else {
        None
      };
      let result = easycsv_core::csv::read_csv_file(
        path.clone(),
        delimiter,
        Some(fallback_delimiter),
        Some(50),
      )
      .await;
      let _ = tx.send(AppEvent::CsvLoaded {
        tab_id,
        path,
        result,
      });
    });
  }

  pub fn ensure_sample_data(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::samples::ensure_sample_data().await;
      let _ = tx.send(AppEvent::SampleReady(result));
    });
  }

  pub fn load_history(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::storage::load_execution_history(Some(100)).await;
      let _ = tx.send(AppEvent::HistoryLoaded(result));
    });
  }

  pub fn clear_history(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::storage::clear_execution_history().await;
      let _ = tx.send(AppEvent::HistoryCleared(result));
    });
  }

  pub fn save_history(&self, entry: String) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::storage::save_execution_history(entry).await;
    });
  }

  pub fn append_log(&self, entry: easycsv_core::logs::LogAppendEntry) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::logs::append_log(entry).await;
    });
  }

  pub fn check_xan(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let installed = easycsv_core::xan::check_xan_installed().await;
      let _ = tx.send(AppEvent::XanChecked(installed));
    });
  }

  /// Run `xan stats` for the ViewDock profile panel and parse its CSV output.
  pub fn load_profile(&mut self, tab_id: String, path: String, delimiter: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = async {
        let raw = easycsv_core::csv::profile_csv(path, delimiter).await?;
        let table =
          easycsv_core::csv::parse_csv_text(raw, Some(",".to_string()), Some(true), None).await?;
        let mut rows = Vec::with_capacity(table.rows.len() + 1);
        rows.push(table.headers);
        rows.extend(table.rows);
        Ok(rows)
      }
      .await;
      let _ = tx.send(AppEvent::ProfileLoaded { tab_id, result });
    });
  }

  pub fn load_versions(&mut self, tab_id: String, pipeline_id: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::storage::load_pipeline_versions(pipeline_id).await;
      let _ = tx.send(AppEvent::VersionsLoaded { tab_id, result });
    });
  }

  pub fn save_versions(&mut self, tab_id: String, pipeline_id: String, versions: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::storage::save_pipeline_versions(pipeline_id, versions).await;
      let _ = tx.send(AppEvent::VersionsSaved { tab_id, result });
    });
  }

  pub fn scan_convert_sources(&mut self, roots: Vec<String>, recursive: bool) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::convert::scan_convert_sources(roots, recursive).await;
      let _ = tx.send(AppEvent::ConvertScanned(result));
    });
  }

  pub fn convert_files(&mut self, run_id: String, request: ConvertRequest) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let sink = Arc::new(ConvertSink { tx: tx.clone() });
      let result = easycsv_core::convert::convert_files(sink, request, run_id.clone()).await;
      let _ = tx.send(AppEvent::ConvertFinished { run_id, result });
    });
  }

  pub fn cancel_convert(&self, run_id: &str) {
    easycsv_core::convert::cancel_convert(run_id.to_string());
  }

  pub fn reveal_paths(&self, paths: Vec<String>) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::storage::reveal_paths(paths).await;
    });
  }

  pub fn save_convert_last_record(&self, json: String) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::config::set_convert_last_record(&json);
    });
  }

  pub fn clear_convert_last_record(&self) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::config::clear_convert_last_record();
    });
  }

  pub fn load_templates(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::storage::load_pipeline_templates().await;
      let _ = tx.send(AppEvent::TemplatesLoaded(result));
    });
  }

  pub fn save_template(&mut self, template: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = match easycsv_core::storage::save_pipeline_template(template).await {
        Ok(()) => easycsv_core::storage::load_pipeline_templates().await,
        Err(error) => Err(error),
      };
      let _ = tx.send(AppEvent::TemplatesLoaded(result));
    });
  }

  pub fn delete_template(&mut self, id: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = match easycsv_core::storage::delete_pipeline_template(id).await {
        Ok(()) => easycsv_core::storage::load_pipeline_templates().await,
        Err(error) => Err(error),
      };
      let _ = tx.send(AppEvent::TemplatesLoaded(result));
    });
  }

  pub fn list_duckdb_tables(&mut self, path: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::tabular::list_duckdb_tables(path).await;
      let _ = tx.send(AppEvent::DuckdbTablesLoaded(result));
    });
  }

  pub fn read_duckdb_preview(&mut self, path: String, table: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::tabular::read_tabular_file(
        path,
        Some(table),
        None,
        Some(",".to_string()),
        Some(50),
      )
      .await;
      let _ = tx.send(AppEvent::DuckdbPreviewLoaded(result));
    });
  }

  pub fn load_settings(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = tokio::task::spawn_blocking(easycsv_core::config::load_config)
        .await
        .unwrap_or_else(|error| Err(error.to_string()));
      let _ = tx.send(AppEvent::SettingsLoaded(result));
    });
  }

  pub fn save_settings(&mut self, config: AppConfig) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let to_save = config.clone();
      let result = tokio::task::spawn_blocking(move || easycsv_core::config::save_config(&to_save))
        .await
        .unwrap_or_else(|error| Err(error.to_string()));
      let _ = tx.send(AppEvent::SettingsSaved { config, result });
    });
  }

  /// Schedules the startup silent update check: 5s delay, switched on, and at
  /// most once per local calendar day (the date is recorded at initiation, so
  /// a failed check does not retry all day).
  pub fn schedule_daily_update_check(&mut self, current_version: String) {
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      tokio::time::sleep(std::time::Duration::from_secs(5)).await;
      let config = easycsv_core::config::load_config().unwrap_or_default();
      let enabled = config.auto_check_update.unwrap_or(true);
      let today = easycsv_core::update::local_today();
      let last = easycsv_core::config::get_last_update_check_date();
      if !easycsv_core::update::should_auto_check(enabled, last.as_deref(), &today) {
        return;
      }
      let _ = easycsv_core::config::set_last_update_check_date(&today).await;
      let source =
        easycsv_core::update::normalize_source(config.update_source.as_deref().unwrap_or("github"));
      let result = easycsv_core::update::check_update(source, &current_version).await;
      let _ = tx.send(AppEvent::UpdateChecked {
        manual: false,
        result,
      });
    });
  }

  /// Manual check ignores the daily limit but still records today's date.
  pub fn load_plugin_catalog(&mut self, refresh: bool) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::plugin_catalog::get_plugin_catalog(if refresh {
        Some(true)
      } else {
        None
      })
      .await;
      let _ = tx.send(AppEvent::PluginCatalogLoaded(result));
    });
  }

  pub fn install_plugin(&mut self, name: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let progress_tx = tx.clone();
      let result =
        easycsv_core::plugin_install::install_plugin(&name, move |progress| {
          let _ = progress_tx.send(AppEvent::PluginProgress(progress));
        })
        .await;
      let _ = tx.send(AppEvent::PluginInstallFinished { name, result });
    });
  }

  pub fn cancel_plugin_install(&mut self, name: String) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::plugin_install::cancel_plugin_install(&name).await;
    });
  }

  pub fn uninstall_plugin(&mut self, name: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::plugin_install::uninstall_plugin(&name).await;
      let _ = tx.send(AppEvent::PluginUninstalled { name, result });
    });
  }

  /// Load the saved (encrypted) API key for one AI provider.
  pub fn load_ai_key(&mut self, provider: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result =
        easycsv_core::config::load_api_key(provider.clone()).await;
      let _ = tx.send(AppEvent::AiKeyLoaded { provider, result });
    });
  }

  pub fn save_ai_key(&mut self, provider: String, api_key: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let saved = easycsv_core::config::save_api_key(
        provider.clone(),
        api_key.clone(),
      )
      .await;
      let result = match saved {
        Ok(()) => Ok(api_key),
        Err(error) => Err(error),
      };
      let _ = tx.send(AppEvent::AiKeyLoaded { provider, result });
    });
  }

  pub fn delete_ai_key(&mut self, provider: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let deleted = easycsv_core::config::delete_api_key(provider.clone()).await;
      let result = match deleted {
        Ok(()) => Ok(String::new()),
        Err(error) => Err(error),
      };
      let _ = tx.send(AppEvent::AiKeyLoaded { provider, result });
    });
  }

  pub fn ai_chat(
    &mut self,
    request_id: u64,
    request: easycsv_core::ai::AIRequest,
  ) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let delta_tx = tx.clone();
      let callback = move |event: &easycsv_core::ai::AIStreamEvent| {
        if let Some(delta) = &event.delta {
          if !delta.is_empty() {
            let _ = delta_tx.send(AppEvent::AiStreamDelta {
              request_id,
              delta: delta.clone(),
            });
          }
        }
      };
      let result = easycsv_core::ai::call_ai(&request, Some(Box::new(callback))).await;
      let _ = tx.send(AppEvent::AiChatFinished { request_id, result });
    });
  }

  pub fn list_ai_sessions(&mut self) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = easycsv_core::ai_memory::list_ai_sessions(Some(40)).await;
      let _ = tx.send(AppEvent::AiSessionsLoaded(result));
    });
  }

  pub fn load_ai_session(&mut self, session_id: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let id = session_id.clone();
      let result = easycsv_core::ai_memory::load_ai_session(session_id).await;
      let _ = tx.send(AppEvent::AiSessionLoaded {
        session_id: id,
        result,
      });
    });
  }

  pub fn save_ai_session(
    &mut self,
    session_id: String,
    title: String,
    messages: String,
  ) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let _ = easycsv_core::ai_memory::save_ai_session(session_id, title, messages).await;
      let result = easycsv_core::ai_memory::list_ai_sessions(Some(40)).await;
      let _ = tx.send(AppEvent::AiSessionsLoaded(result));
    });
  }

  pub fn rename_ai_session(&mut self, session_id: String, title: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let _ = easycsv_core::ai_memory::rename_ai_session(session_id, title).await;
      let result = easycsv_core::ai_memory::list_ai_sessions(Some(40)).await;
      let _ = tx.send(AppEvent::AiSessionsLoaded(result));
    });
  }

  pub fn delete_ai_session(&mut self, session_id: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let _ = easycsv_core::ai_memory::delete_ai_session(session_id).await;
      let result = easycsv_core::ai_memory::list_ai_sessions(Some(40)).await;
      let _ = tx.send(AppEvent::AiSessionsLoaded(result));
    });
  }

  /// Persist one thumbs-up / thumbs-down record (best effort, no event).
  pub fn save_ai_feedback(&self, feedback: String) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::ai_memory::save_feedback(feedback).await;
    });
  }

  /// Persist a correction rule derived from a negative feedback dialog.
  pub fn save_ai_correction(&self, correction: String) {
    self.runtime.spawn(async move {
      let _ = easycsv_core::ai_memory::save_correction(correction).await;
    });
  }

  pub fn check_update_now(&mut self, source: String, current_version: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let today = easycsv_core::update::local_today();
      let _ = easycsv_core::config::set_last_update_check_date(&today).await;
      let result = easycsv_core::update::check_update(&source, &current_version).await;
      let _ = tx.send(AppEvent::UpdateChecked {
        manual: true,
        result,
      });
    });
  }

  pub fn run_simple_tool(&mut self, tool_id: String, locale: Locale, job: SimpleToolJob) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = match job {
        SimpleToolJob::MergeExcel(request) => {
          easycsv_core::excel_merge::merge_excel_sources(request)
            .await
            .map(|result| {
              let mut lines = vec![
                format!(
                  "{}: {}",
                  t(locale, "tool_result_output"),
                  result.output_path
                ),
                format!(
                  "{}: {} · {}: {} · {}: {}",
                  t(locale, "tool_result_sources"),
                  result.source_file_count,
                  t(locale, "tool_result_sheets"),
                  result.sheet_count,
                  t(locale, "tool_result_rows"),
                  result.total_rows
                ),
                format!(
                  "{}: {}",
                  t(locale, "tool_result_cols"),
                  result.header.join(", ")
                ),
                format!(
                  "{}: {:.2}s",
                  t(locale, "tool_result_elapsed"),
                  result.elapsed_ms as f32 / 1000.0
                ),
              ];
              for output in result.outputs.iter().skip(1) {
                lines.push(format!(
                  "{}: {}",
                  t(locale, "tool_result_output"),
                  output.path
                ));
              }
              for warning in result.warnings.iter().take(3) {
                lines.push(format!(
                  "{}: {}",
                  t(locale, "tool_result_warnings"),
                  warning
                ));
              }
              for skipped in result.skipped.iter().take(3) {
                lines.push(format!("{}: {}", t(locale, "tool_result_skipped"), skipped));
              }
              lines.join("\n")
            })
        }
        SimpleToolJob::Separate {
          path,
          delimiter,
          expected_columns,
          skiprows,
          out_dir,
          no_headers,
        } => easycsv_core::csv::separate_csv(
          path,
          delimiter,
          true,
          expected_columns,
          skiprows,
          out_dir,
          None,
          Some(no_headers),
        )
        .await
        .map(|result| {
          format!(
            "{}: {} ({})\n{}: {} ({})\n{}: {}\n{}: {:.2}s",
            t(locale, "tool_result_good"),
            result.good_rows,
            result.good_path,
            t(locale, "tool_result_bad"),
            result.bad_rows,
            result.bad_path,
            t(locale, "tool_result_cols"),
            result.expected_columns,
            t(locale, "tool_result_elapsed"),
            result.elapsed_ms as f32 / 1000.0
          )
        }),
        SimpleToolJob::SplitLines {
          path,
          lines_per_file,
          out_dir,
          no_headers,
        } => easycsv_core::csv::split_lines(path, lines_per_file, out_dir, Some(no_headers))
          .await
          .map(|result| {
            let mut lines = vec![
              format!(
                "{}: {} → {}",
                t(locale, "tool_result_files"),
                result.file_count,
                result.output_dir
              ),
              format!(
                "{}: {} · {}: {:.2}s",
                t(locale, "tool_result_rows"),
                result.total_rows,
                t(locale, "tool_result_elapsed"),
                result.elapsed_ms as f32 / 1000.0
              ),
            ];
            lines.extend(result.output_paths.iter().take(5).cloned());
            lines.join("\n")
          }),
        SimpleToolJob::Encoding {
          input_path,
          output_path,
          source_encoding,
          target_encoding,
        } => easycsv_core::csv::convert_csv_encoding(
          input_path,
          output_path,
          source_encoding,
          target_encoding,
        )
        .await
        .map(|result| {
          format!(
            "{}: {}\n{}: {} B / {} B · {}: {:.2}s",
            t(locale, "tool_result_output"),
            result.output_path,
            t(locale, "tool_result_bytes"),
            result.bytes_read,
            result.bytes_written,
            t(locale, "tool_result_elapsed"),
            result.elapsed_ms as f32 / 1000.0
          )
        }),
        SimpleToolJob::CsvDiff {
          file_a,
          file_b,
          delimiter_a,
          delimiter_b,
          key_columns,
        } => {
          easycsv_core::csv::diff_csv_files(file_a, file_b, delimiter_a, delimiter_b, key_columns)
            .await
            .map(|result| {
              format!(
                "{}: {}\n{}: {} · {}: {} · {}: {} · {}: {}",
                t(locale, "tool_result_same"),
                result.equal_count,
                t(locale, "tool_result_removed"),
                result.removed_count,
                t(locale, "tool_result_added"),
                result.added_count,
                t(locale, "tool_result_modified"),
                result.modified_count,
                t(locale, "tool_result_key_cols"),
                if result.key_cols.is_empty() {
                  "-".to_string()
                } else {
                  result
                    .key_cols
                    .iter()
                    .map(|index| index.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
                }
              )
            })
        }
        SimpleToolJob::Clean {
          path,
          out_path,
          remove_cr,
          merge_blank_lines,
          tab_to_space,
          remove_quotes,
          custom_chars,
          merge_quoted_newlines,
        } => easycsv_core::csv::clean_special_chars(
          path,
          out_path,
          remove_cr,
          merge_blank_lines,
          tab_to_space,
          remove_quotes,
          custom_chars,
          Some(merge_quoted_newlines),
        )
        .await
        .map(|result| {
          format!(
            "{}: {}\n{}: {} · {}: {} · {}: {}\n{}: {} · {}: {:.2}s",
            t(locale, "tool_result_output"),
            result.output_path,
            t(locale, "tool_result_rows"),
            result.rows,
            t(locale, "tool_result_removed_chars"),
            result.removed_chars,
            t(locale, "tool_result_replaced_chars"),
            result.replaced_chars,
            t(locale, "tool_result_unclosed"),
            result.unclosed_lines,
            t(locale, "tool_result_elapsed"),
            result.elapsed_ms as f32 / 1000.0
          )
        }),
        SimpleToolJob::GroupEnum {
          path,
          group_by_column,
          index_column,
          sorted,
          skiprows,
          quoting,
          flexible,
          delimiter,
          out_dir,
        } => easycsv_core::csv::enumerate_by_group(
          path,
          group_by_column,
          index_column,
          Some(sorted),
          Some(skiprows),
          Some(quoting),
          Some(flexible),
          delimiter,
          out_dir,
        )
        .await
        .map(|result| {
          format!(
            "{}: {}\n{}: {} · {}: {} · {}: {}\n{}: {:.2}s",
            t(locale, "tool_result_output"),
            result.output_path,
            t(locale, "tool_result_rows"),
            result.total_rows,
            t(locale, "tool_result_groups"),
            result.group_count,
            t(locale, "tool_result_cols"),
            format!("{} → {}", result.group_by_column, result.index_column),
            t(locale, "tool_result_elapsed"),
            result.elapsed_ms as f32 / 1000.0
          )
        }),
        SimpleToolJob::BatchSearch(config) => {
          let zh = locale == crate::i18n::Locale::Zh;
          let text = crate::tools::batch_cat::BatchText {
            need_file: t(locale, "tool_error_need_file"),
            need_column: t(locale, "batch_error_column"),
            no_values: t(locale, "batch_error_values"),
            output_dir: t(locale, "batch_output_dir"),
            values: t(locale, "batch_result_values"),
            generated: t(locale, "batch_result_generated"),
            failed: t(locale, "batch_result_failed"),
            elapsed: t(locale, "tool_result_elapsed"),
            last_error: if zh { "错误" } else { "Error" },
          };
          crate::tools::batch_cat::run_batch_filter(config, &text).await
        }
        SimpleToolJob::CatCsv {
          roots,
          recursive,
          output_path,
          union,
        } => crate::tools::batch_cat::run_cat_csv(roots, recursive, output_path, union)
          .await
          .map(|(output, files, elapsed)| {
            format!(
              "{}: {}\n{}: {}\n{}: {:.2}s",
              t(locale, "tool_result_output"),
              output,
              t(locale, "tool_result_sources"),
              files,
              t(locale, "tool_result_elapsed"),
              elapsed
            )
          })
          .map_err(|error| {
            if error == "no_csv_files" {
              t(locale, "tool_error_need_sources").to_string()
            } else if error == "missing_output" {
              t(locale, "tool_error_need_output").to_string()
            } else {
              error
            }
          }),
      };
      let _ = tx.send(AppEvent::SimpleToolFinished { tool_id, result });
    });
  }

  /// Execute a generic command pipeline (filters and catalog commands) through
  /// `easycsv_core::pipeline` and parse the result for the table.
  pub fn run_commands(
    &mut self,
    run_id: String,
    input_path: String,
    delimiter: String,
    no_headers: bool,
    commands: Vec<PipelineCommand>,
  ) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let started = Instant::now();
      let execution = easycsv_core::pipeline::execute_xan_pipeline(
        commands,
        input_path,
        None,
        delimiter.clone(),
        None,
        run_id.clone(),
      )
      .await;
      let elapsed_ms = started.elapsed().as_millis() as u64;
      let result = match execution {
        Ok(execution) => {
          let (table, parse_error) = if execution.success {
            match easycsv_core::csv::parse_csv_text(
              execution.output.clone(),
              Some(delimiter),
              Some(!no_headers),
              Some(50_000),
            )
            .await
            {
              Ok(table) => (Some(table), None),
              Err(error) => (None, Some(error)),
            }
          } else {
            (None, None)
          };
          Ok(PipelineOutcome {
            execution,
            table,
            parse_error,
          })
        }
        Err(error) => Err(error),
      };
      let _ = tx.send(AppEvent::PipelineFinished {
        run_id,
        result,
        elapsed_ms,
      });
    });
  }

  /// Execute the filter steps through `easycsv_core::pipeline` and parse the
  /// result for the table.
  #[allow(dead_code)]
  pub fn run_filters(
    &mut self,
    run_id: String,
    input_path: String,
    delimiter: String,
    no_headers: bool,
    expressions: Vec<String>,
  ) {
    let commands = build_filter_commands(&expressions);
    self.run_commands(run_id, input_path, delimiter, no_headers, commands);
  }

  pub fn cancel_run(&self, run_id: &str) {
    easycsv_core::pipeline::cancel_pipeline(run_id.to_string());
  }

  pub fn export_csv(&mut self, tab_id: String, path: String, content: String) {
    self.pending += 1;
    let tx = self.tx.clone();
    self.runtime.spawn(async move {
      let result = tokio::fs::write(&path, content.as_bytes())
        .await
        .map_err(|error| error.to_string());
      let _ = tx.send(AppEvent::CsvExported {
        tab_id,
        path,
        result,
      });
    });
  }

  /// Drain all completed events; every event is a terminal notification.
  pub fn drain(&mut self) -> Vec<AppEvent> {
    let mut out = Vec::new();
    while let Ok(event) = self.rx.try_recv() {
      // Progress notifications ride the same channel but do not complete the
      // parent background task (scan/convert/run).
      if !matches!(
        event,
        AppEvent::ConvertProgress(_)
          | AppEvent::PluginProgress(_)
          | AppEvent::AiStreamDelta { .. }
      ) {
        self.pending = self.pending.saturating_sub(1);
      }
      out.push(event);
    }
    out
  }

  pub fn pending(&self) -> usize {
    self.pending
  }
}

impl Default for TaskEngine {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn filter_commands_are_sequential_positional_expressions() {
    let commands = build_filter_commands(&[
      "amount > 100".to_string(),
      "  region == \"West\"  ".to_string(),
    ]);
    assert_eq!(commands.len(), 2);
    assert!(commands.iter().all(|command| command.name == "filter"));
    assert_eq!(commands[0].id.as_deref(), Some("filter-1"));
    assert_eq!(commands[1].id.as_deref(), Some("filter-2"));
    assert_eq!(commands[0].parameters[0].name, "expression");
    assert_eq!(commands[0].parameters[0].value, "amount > 100");
    assert_eq!(commands[1].parameters[0].value, "region == \"West\"");
    assert_eq!(commands[0].parameters[0].is_positional, Some(true));
  }

  #[test]
  fn default_export_name_sits_beside_the_source() {
    assert_eq!(
      default_export_name(r"D:\data\sales 2026.csv"),
      "sales 2026_filtered.csv"
    );
    assert_eq!(
      parent_dir(r"D:\data\sales 2026.csv").as_deref(),
      Some(Path::new(r"D:\data"))
    );
  }
}
