//! Background task runtime and event channel.
//!
//! Work runs on a tokio runtime off the UI thread and reports back through
//! `mpsc::Sender<AppEvent>`; the immediate-mode UI drains events at the start of
//! a frame and requests repaint while tasks are pending.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use easycsv_core::convert::{
  ConvertProgressEvent, ConvertRequest, ConvertScanResult, ConvertSummary,
};
use easycsv_core::csv::{CsvData, ParsedTable};
use easycsv_core::events::{CoreEvent, EventSink};
use easycsv_core::pipeline::{CommandParameter, ExecutionResult, PipelineCommand};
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
      if !matches!(event, AppEvent::ConvertProgress(_)) {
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
