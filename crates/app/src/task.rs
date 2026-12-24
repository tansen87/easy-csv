//! Background task runtime and event channel.
//!
//! M0 proves the architecture used by later milestones: work runs on a tokio
//! runtime off the UI thread and reports back through `mpsc::Sender<AppEvent>`;
//! the immediate-mode UI drains events at the start of a frame.

use std::sync::mpsc::{self, Receiver, Sender};

use easycsv_core::csv::CsvData;
use tokio::runtime::Runtime;

#[derive(Debug)]
pub enum AppEvent {
  CsvLoaded {
    path: String,
    result: Result<CsvData, String>,
  },
  XanChecked(bool),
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
  pub fn open_csv(&mut self, path: String, fallback_delimiter: String, force_delimiter: bool) {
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
      let _ = tx.send(AppEvent::CsvLoaded { path, result });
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

  /// Drain all completed events; both events are terminal notifications.
  pub fn drain(&mut self) -> Vec<AppEvent> {
    let mut out = Vec::new();
    while let Ok(event) = self.rx.try_recv() {
      self.pending = self.pending.saturating_sub(1);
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