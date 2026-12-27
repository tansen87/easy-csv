//! M3 workbench state: multiple tabs, concurrent run scheduler, logs, execution
//! history, bottom dock selection and simple-mode flag.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use cpui::IconName;
use easycsv_core::csv::{CsvData, ParsedTable};
use easycsv_core::logs::LogAppendEntry;
use easycsv_core::pipeline::{ExecutionResult, PipelineCommand};
use serde_json::Value;

use crate::flow::FlowState;
use crate::i18n::{Locale, t};
use crate::task::{PipelineOutcome, TaskEngine};

pub mod render;
pub mod viewdock;

pub const MAX_CONCURRENT_LIMIT: usize = 16;
pub const DEFAULT_MAX_CONCURRENT: usize = 4;

/// Right-side view dock panels (design 076 A: single slot + tab strip).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewPanel {
  Profile,
  Versions,
  Lineage,
  Variables,
}

impl ViewPanel {
  /// Same order as the React rail (version, profile, variables, then the
  /// native-only lineage panel; AI is not ported yet).
  pub const ALL: [ViewPanel; 4] = [
    ViewPanel::Versions,
    ViewPanel::Profile,
    ViewPanel::Variables,
    ViewPanel::Lineage,
  ];

  pub fn title_key(self) -> &'static str {
    match self {
      ViewPanel::Profile => "view_profile",
      ViewPanel::Versions => "view_versions",
      ViewPanel::Lineage => "view_lineage",
      ViewPanel::Variables => "view_variables",
    }
  }

  /// Lucide-equivalent rail icons: History / Table / Braces / GitBranch.
  pub fn icon(self) -> IconName {
    match self {
      ViewPanel::Profile => IconName::Table,
      ViewPanel::Versions => IconName::History,
      ViewPanel::Lineage => IconName::GitBranch,
      ViewPanel::Variables => IconName::Braces,
    }
  }
}

/// One saved pipeline version shown in the Versions dock panel.
#[derive(Clone, Debug)]
pub struct VersionEntry {
  pub id: String,
  pub name: String,
  pub created_at: String,
  pub steps: usize,
  pub graph: serde_json::Value,
}

impl VersionEntry {
  pub fn from_json(value: &serde_json::Value) -> Option<Self> {
    let id = value.get("id")?.as_str()?.to_string();
    let graph = value.get("graph")?.clone();
    if !graph.is_object() {
      return None;
    }
    Some(VersionEntry {
      id,
      name: value
        .get("name")
        .and_then(|name| name.as_str())
        .unwrap_or("")
        .to_string(),
      created_at: value
        .get("createdAt")
        .and_then(|at| at.as_str())
        .unwrap_or("")
        .to_string(),
      steps: value
        .get("steps")
        .and_then(|steps| steps.as_u64())
        .unwrap_or(0) as usize,
      graph,
    })
  }

  pub fn to_json(&self) -> serde_json::Value {
    serde_json::json!({
      "id": self.id,
      "name": self.name,
      "createdAt": self.created_at,
      "steps": self.steps,
      "graph": self.graph,
    })
  }
}

pub fn parse_versions(json: &str) -> Result<Vec<VersionEntry>, String> {
  let raw: serde_json::Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
  let list = raw
    .as_array()
    .ok_or_else(|| "versions payload is not an array".to_string())?;
  Ok(list.iter().filter_map(VersionEntry::from_json).collect())
}

pub fn serialize_versions(entries: &[VersionEntry]) -> String {
  serde_json::Value::Array(entries.iter().map(VersionEntry::to_json).collect()).to_string()
}

/// Stable storage key for a tab's versions file: derived from the file path so
/// the history follows the CSV across restarts; blank tabs fall back to tab id.
pub fn pipeline_id_for_tab(tab: &TabState) -> String {
  let Some(file) = &tab.file else {
    return tab.id.clone();
  };
  let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
  for byte in file.path.as_bytes() {
    hash ^= *byte as u64;
    hash = hash.wrapping_mul(0x1000_0000_01b3);
  }
  format!("native-{:016x}", hash)
}

pub struct LoadedCsv {
  pub path: String,
  pub data: CsvData,
}

pub struct RunResult {
  pub execution: ExecutionResult,
  pub table: Option<ParsedTable>,
  pub parse_error: Option<String>,
  pub elapsed_ms: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunPhase {
  Queued,
  Running,
}

pub struct TabRun {
  pub run_id: String,
  pub phase: RunPhase,
  pub started_at: Instant,
  pub started_wall: String,
  pub cancelling: bool,
}

pub struct QueuedRun {
  pub tab_id: String,
  pub run_id: String,
  pub input_path: String,
  pub delimiter: String,
  pub no_headers: bool,
  pub commands: Vec<PipelineCommand>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockTab {
  Logs,
  Result,
  Runs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogLevel {
  Info,
  Warn,
  Error,
}

impl LogLevel {
  pub fn label(self) -> &'static str {
    match self {
      LogLevel::Info => "INFO",
      LogLevel::Warn => "WARN",
      LogLevel::Error => "ERROR",
    }
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogFilter {
  All,
  Info,
  Warn,
  Error,
}

impl LogFilter {
  pub fn matches(self, level: LogLevel) -> bool {
    match self {
      LogFilter::All => true,
      LogFilter::Info => level == LogLevel::Info,
      LogFilter::Warn => level == LogLevel::Warn,
      LogFilter::Error => level == LogLevel::Error,
    }
  }
}

#[derive(Clone)]
pub struct LogEntry {
  pub time: String,
  pub level: LogLevel,
  pub tab_name: String,
  pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryRecord {
  pub id: Option<i64>,
  pub tab_id: String,
  pub tab_name: String,
  pub status: String,
  pub duration_ms: u64,
  pub rows: u64,
  pub output_summary: String,
  pub started_at: String,
}

impl HistoryRecord {
  pub fn from_json(value: &Value) -> Option<Self> {
    Some(HistoryRecord {
      id: value.get("id").and_then(Value::as_i64),
      tab_id: value
        .get("tabId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string(),
      tab_name: value
        .get("tabName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string(),
      status: value
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string(),
      duration_ms: value.get("durationMs").and_then(Value::as_u64).unwrap_or(0),
      rows: value.get("rows").and_then(Value::as_u64).unwrap_or(0),
      output_summary: value
        .get("outputSummary")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string(),
      started_at: value
        .get("startedAt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string(),
    })
  }

  pub fn to_json(&self) -> String {
    serde_json::json!({
      "id": self.id,
      "tabId": self.tab_id,
      "tabName": self.tab_name,
      "pipelineSnapshotHash": "",
      "versionId": null,
      "status": self.status,
      "durationMs": self.duration_ms,
      "rows": self.rows,
      "outputSummary": self.output_summary,
      "startedAt": self.started_at,
    })
    .to_string()
  }
}

pub struct TabState {
  pub id: String,
  pub title: String,
  pub file: Option<LoadedCsv>,
  pub error: Option<String>,
  pub status: String,
  pub status_loading: bool,
  pub flow: FlowState,
  pub run: Option<TabRun>,
  pub result: Option<RunResult>,
  pub run_error: Option<String>,
  /// New result waiting for the user to look at the Result dock tab.
  pub result_unread: bool,
  pub show_result: bool,
  pub exporting: bool,
  pub logs: Vec<LogEntry>,
  pub dock_tab: DockTab,
  /// View dock: profile CSV stats (`None` = not loaded yet).
  pub profile: Option<Result<Vec<Vec<String>>, String>>,
  pub profile_loading: bool,
  /// Column names whose profile detail is expanded (React DataProfileRow).
  pub profile_expanded: std::collections::BTreeSet<String>,
  /// Column search query in the profile panel.
  pub profile_search: String,
  /// View dock: saved pipeline versions for this tab's file.
  pub versions: Vec<VersionEntry>,
  pub versions_loaded: bool,
  pub versions_loading: bool,
  pub version_name: String,
  pub versions_message: Option<String>,
  /// View dock: pipeline variable values keyed by placeholder name.
  pub variables: BTreeMap<String, String>,
}

impl TabState {
  pub fn display_title(&self, locale: Locale) -> String {
    if self.title.is_empty() {
      t(locale, "tab_untitled").to_string()
    } else {
      self.title.clone()
    }
  }

  /// A tab that has never been used can receive the next open instead of
  /// forcing a blank tab to stay around.
  pub fn is_pristine(&self) -> bool {
    self.file.is_none()
      && self.error.is_none()
      && !self.status_loading
      && self.run.is_none()
      && self.result.is_none()
      && self.logs.is_empty()
  }
}

pub struct Workbench {
  pub tabs: Vec<TabState>,
  pub active: usize,
  pub queue: VecDeque<QueuedRun>,
  pub max_concurrent: usize,
  pub history: Vec<HistoryRecord>,
  pub log_filter: LogFilter,
  pub log_scope_all: bool,
  pub log_search: String,
  pub dock_open: bool,
  /// Dragged / stored height of the bottom dock drawer (default 260, min 160).
  pub dock_height: f32,
  /// Drawer expanded to the full canvas column (React BottomDock maximize).
  pub dock_maximized: bool,
  /// Active resize drag: `(pointer_y_at_press, height_at_press)`.
  pub dock_drag_start: Option<(f32, f32)>,
  pub simple_mode: bool,
  pub view_panel: Option<ViewPanel>,
  /// ViewDock width (default 320, drag range 280..420).
  pub view_width: f32,
  /// Active ViewDock resize drag: `(pointer_x_at_press, width_at_press)`.
  pub view_drag_start: Option<(f32, f32)>,
  pub view_text_focused: bool,
  next_tab_id: u64,
  next_run_seq: u64,
  no_headers_override: Option<bool>,
}

fn new_tab(id: String) -> TabState {
  TabState {
    id,
    title: String::new(),
    file: None,
    error: None,
    status: String::new(),
    status_loading: false,
    flow: FlowState::new(),
    run: None,
    result: None,
    run_error: None,
    result_unread: false,
    show_result: false,
    exporting: false,
    logs: Vec::new(),
    dock_tab: DockTab::Logs,
    profile: None,
    profile_loading: false,
    profile_expanded: std::collections::BTreeSet::new(),
    profile_search: String::new(),
    versions: Vec::new(),
    versions_loaded: false,
    versions_loading: false,
    version_name: String::new(),
    versions_message: None,
    variables: BTreeMap::new(),
  }
}

/// Current local-ish timestamp (`UTC+8`) formatted as `YYYY-MM-DD HH:MM:SS`.
pub fn now_local_string() -> String {
  let secs = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|duration| duration.as_secs())
    .unwrap_or(0)
    + 8 * 3600;
  let days = (secs / 86_400) as i64;
  let rem = secs % 86_400;
  let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
  // Howard Hinnant's civil_from_days.
  let z = days + 719_468;
  let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
  let doe = (z - era * 146_097) as u64;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let y = yoe as i64 + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let month = if mp < 10 { mp + 3 } else { mp - 9 };
  let year = if month <= 2 { y + 1 } else { y };
  format!("{year:04}-{month:02}-{d:02} {h:02}:{m:02}:{s:02}")
}

pub fn clock_hms() -> String {
  let full = now_local_string();
  full
    .split_whitespace()
    .nth(1)
    .unwrap_or("00:00:00")
    .to_string()
}

pub fn one_line(text: &str) -> String {
  let line = text
    .lines()
    .map(str::trim)
    .find(|line| !line.is_empty())
    .unwrap_or("");
  if line.chars().count() > 140 {
    let mut short: String = line.chars().take(140).collect();
    short.push('…');
    short
  } else {
    line.to_string()
  }
}

fn title_from_path(path: &str) -> String {
  Path::new(path)
    .file_name()
    .and_then(|name| name.to_str())
    .unwrap_or(path)
    .to_string()
}

impl Workbench {
  pub fn new(max_concurrent: usize) -> Self {
    let mut wb = Workbench {
      tabs: Vec::new(),
      active: 0,
      queue: VecDeque::new(),
      max_concurrent: max_concurrent.clamp(1, MAX_CONCURRENT_LIMIT),
      history: Vec::new(),
      log_filter: LogFilter::All,
      log_scope_all: false,
      log_search: String::new(),
      dock_open: true,
      dock_height: 260.0,
      dock_maximized: false,
      dock_drag_start: None,
      simple_mode: false,
      view_panel: None,
      view_width: 320.0,
      view_drag_start: None,
      view_text_focused: false,
      next_tab_id: 1,
      next_run_seq: 1,
      no_headers_override: None,
    };
    let id = wb.allocate_tab_id();
    wb.tabs.push(new_tab(id));
    wb
  }

  fn allocate_tab_id(&mut self) -> String {
    let id = format!("tab-{}", self.next_tab_id);
    self.next_tab_id += 1;
    id
  }

  pub fn push_empty_tab(&mut self) -> usize {
    let id = self.allocate_tab_id();
    self.tabs.push(new_tab(id));
    self.tabs.len() - 1
  }

  pub fn ensure_open_target(&mut self) -> usize {
    self.active = self.active.min(self.tabs.len().saturating_sub(1));
    if self
      .tabs
      .get(self.active)
      .is_some_and(TabState::is_pristine)
    {
      self.active
    } else {
      let idx = self.push_empty_tab();
      self.active = idx;
      idx
    }
  }

  pub fn tab_index(&self, id: &str) -> Option<usize> {
    self.tabs.iter().position(|tab| tab.id == id)
  }

  pub fn active_tab(&self) -> &TabState {
    &self.tabs[self.active]
  }

  pub fn active_tab_mut(&mut self) -> &mut TabState {
    let idx = self.active.min(self.tabs.len().saturating_sub(1));
    &mut self.tabs[idx]
  }

  /// Single-slot view dock toggle: clicking the active panel closes it.
  pub fn toggle_view_panel(&mut self, panel: ViewPanel) {
    self.view_panel = if self.view_panel == Some(panel) {
      None
    } else {
      Some(panel)
    };
  }

  pub fn active_id(&self) -> String {
    self.active_tab().id.clone()
  }

  pub fn active_run_count(&self) -> usize {
    self
      .tabs
      .iter()
      .filter(|tab| {
        tab
          .run
          .as_ref()
          .is_some_and(|run| run.phase == RunPhase::Running)
      })
      .count()
  }

  fn next_run_id(&mut self, tab_id: &str) -> String {
    let stamp = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|duration| duration.as_nanos())
      .unwrap_or(0);
    let seq = self.next_run_seq;
    self.next_run_seq += 1;
    format!("native-{tab_id}-{seq}-{stamp:x}")
  }

  pub fn log(
    &mut self,
    tasks: &TaskEngine,
    tab_idx: usize,
    level: LogLevel,
    message: impl Into<String>,
    run_id: Option<&str>,
  ) {
    let Some(tab) = self.tabs.get(tab_idx) else {
      return;
    };
    let message = message.into();
    let tab_id = tab.id.clone();
    let tab_name = if tab.title.is_empty() {
      "untitled".to_string()
    } else {
      tab.title.clone()
    };
    let entry = LogEntry {
      time: clock_hms(),
      level,
      tab_name: tab_name.clone(),
      message: message.clone(),
    };
    let target = &mut self.tabs[tab_idx];
    target.logs.push(entry);
    if target.logs.len() > 500 {
      let overflow = target.logs.len() - 500;
      target.logs.drain(0..overflow);
    }
    tasks.append_log(LogAppendEntry {
      level: level.label().to_ascii_lowercase(),
      tab_id: Some(tab_id),
      tab_name: Some(tab_name),
      run_id: run_id.map(str::to_string),
      message,
    });
  }

  pub fn begin_open(
    &mut self,
    tasks: &mut TaskEngine,
    tab_idx: usize,
    path: String,
    fallback_delimiter: String,
    force_delimiter: bool,
    locale: Locale,
  ) {
    if tab_idx >= self.tabs.len() {
      return;
    }
    if let Some(run) = self.tabs[tab_idx].run.take() {
      tasks.cancel_run(&run.run_id);
    }
    self.queue.retain(|job| job.tab_id != self.tabs[tab_idx].id);
    let tab_id = self.tabs[tab_idx].id.clone();
    {
      let tab = &mut self.tabs[tab_idx];
      tab.title = title_from_path(&path);
      tab.file = None;
      tab.error = None;
      tab.result = None;
      tab.run_error = None;
      tab.show_result = false;
      tab.exporting = false;
      tab.status_loading = true;
      tab.status = format!("{} {path}", t(locale, "loading"));
      tab.flow.reset();
      tab.logs.clear();
    }
    self.log(
      tasks,
      tab_idx,
      LogLevel::Info,
      format!("{} {path}", t(locale, "loading")),
      None,
    );
    tasks.open_csv(tab_id, path, fallback_delimiter, force_delimiter);
  }

  pub fn handle_csv_loaded(
    &mut self,
    tasks: &TaskEngine,
    tab_id: &str,
    path: String,
    result: Result<CsvData, String>,
    locale: Locale,
  ) {
    let Some(idx) = self.tab_index(tab_id) else {
      return;
    };
    let mut log_level = LogLevel::Info;
    let log_msg;
    {
      let tab = &mut self.tabs[idx];
      tab.status_loading = false;
      tab.title = title_from_path(&path);
      tab.flow.reset();
      tab.result = None;
      tab.profile = None;
      tab.profile_loading = false;
      tab.profile_expanded.clear();
      tab.profile_search.clear();
      tab.versions.clear();
      tab.versions_loaded = false;
      tab.versions_loading = false;
      tab.versions_message = None;
      tab.variables.clear();
      tab.run_error = None;
      tab.show_result = false;
      match result {
        Ok(data) => {
          let rows = data.rows.len();
          let cols = data.columns;
          tab.file = Some(LoadedCsv {
            path: path.clone(),
            data,
          });
          tab.error = None;
          tab.status = format!(
            "{path} · {rows} {} · {cols} {}",
            t(locale, "rows_cols"),
            t(locale, "columns")
          );
          log_msg = format!(
            "{}: {path} ({rows} {}, {cols} {})",
            t(locale, "log_file_opened"),
            t(locale, "rows_cols"),
            t(locale, "columns")
          );
        }
        Err(error) => {
          tab.error = Some(error.clone());
          tab.status = format!("{}: {path}", t(locale, "open_failed"));
          log_level = LogLevel::Error;
          log_msg = format!(
            "{}: {} ({path})",
            t(locale, "open_failed"),
            one_line(&error)
          );
        }
      }
    }
    self.log(tasks, idx, log_level, log_msg, None);
  }

  pub fn handle_sample_ready(
    &mut self,
    tasks: &mut TaskEngine,
    result: Result<String, String>,
    fallback_delimiter: String,
    force_delimiter: bool,
    locale: Locale,
  ) {
    match result {
      Ok(path) => {
        let idx = self.ensure_open_target();
        self.begin_open(
          tasks,
          idx,
          path,
          fallback_delimiter,
          force_delimiter,
          locale,
        );
      }
      Err(error) => {
        let idx = self.active.min(self.tabs.len().saturating_sub(1));
        self.tabs[idx].status = format!("{}: {}", t(locale, "sample_failed"), one_line(&error));
        self.log(
          tasks,
          idx,
          LogLevel::Error,
          format!("{}: {error}", t(locale, "sample_failed")),
          None,
        );
      }
    }
  }

  pub fn start_run(
    &mut self,
    tasks: &mut TaskEngine,
    tab_idx: usize,
    locale: Locale,
    xan_installed: Option<bool>,
  ) -> bool {
    let (tab_id, input_path, delimiter, commands) = {
      let Some(tab) = self.tabs.get_mut(tab_idx) else {
        return false;
      };
      if tab.run.is_some() {
        return false;
      }
      let Some(file) = &tab.file else {
        tab.status = t(locale, "no_file").to_string();
        return false;
      };
      if xan_installed == Some(false) {
        tab.status = t(locale, "xan_needed").to_string();
        return false;
      }
      let steps = tab.flow.step_commands_with_vars(&tab.variables);
      if steps.is_empty() {
        tab.status = t(locale, "no_steps").to_string();
        return false;
      }
      if let Some(step) = steps.iter().find(|step| !step.missing_required.is_empty()) {
        tab.flow.open_panel(step.node_id);
        tab.status = if step.command_id == "filter" {
          t(locale, "filter_expr_required").to_string()
        } else {
          t(locale, "step_params_required").to_string()
        };
        return false;
      }
      let commands: Vec<PipelineCommand> = steps.into_iter().map(|step| step.command).collect();
      let input_path = file.path.clone();
      let delimiter = file.data.delimiter.clone();
      (tab.id.clone(), input_path, delimiter, commands)
    };
    let no_headers = self.no_headers_override.unwrap_or(false);
    let run_id = self.next_run_id(&tab_id);
    let should_queue = self.should_queue();
    let started_wall = now_local_string();
    {
      let tab = &mut self.tabs[tab_idx];
      tab.result = None;
      tab.run_error = None;
      tab.show_result = false;
      tab.run = Some(TabRun {
        run_id: run_id.clone(),
        phase: if should_queue {
          RunPhase::Queued
        } else {
          RunPhase::Running
        },
        started_at: Instant::now(),
        started_wall,
        cancelling: false,
      });
      if should_queue {
        tab.status = format!("{}…", t(locale, "run_queued"));
      } else {
        tab.status = format!("{}…", t(locale, "running"));
      }
    }
    if should_queue {
      self.queue.push_back(QueuedRun {
        tab_id,
        run_id: run_id.clone(),
        input_path,
        delimiter,
        no_headers,
        commands,
      });
      self.log(
        tasks,
        tab_idx,
        LogLevel::Warn,
        format!("{} ({})", t(locale, "log_run_queued"), run_id),
        Some(&run_id),
      );
    } else {
      self.log(
        tasks,
        tab_idx,
        LogLevel::Info,
        format!("{} ({})", t(locale, "log_run_started"), run_id),
        Some(&run_id),
      );
      tasks.run_commands(run_id, input_path, delimiter, no_headers, commands);
    }
    true
  }

  fn launch_job(&mut self, tasks: &mut TaskEngine, job: QueuedRun, locale: Locale) {
    let Some(idx) = self.tab_index(&job.tab_id) else {
      return;
    };
    let matches = self.tabs[idx]
      .run
      .as_ref()
      .is_some_and(|run| run.run_id == job.run_id && run.phase == RunPhase::Queued);
    if !matches {
      return;
    }
    if let Some(run) = self.tabs[idx].run.as_mut() {
      run.phase = RunPhase::Running;
      run.started_at = Instant::now();
      run.started_wall = now_local_string();
    }
    self.tabs[idx].status = format!("{}…", t(locale, "running"));
    self.log(
      tasks,
      idx,
      LogLevel::Info,
      format!("{} ({})", t(locale, "log_run_started"), job.run_id),
      Some(&job.run_id),
    );
    tasks.run_commands(
      job.run_id,
      job.input_path,
      job.delimiter,
      job.no_headers,
      job.commands,
    );
  }

  pub fn pump_queue(&mut self, tasks: &mut TaskEngine, locale: Locale) {
    while self.active_run_count() < self.max_concurrent {
      let Some(job) = self.queue.pop_front() else {
        break;
      };
      self.launch_job(tasks, job, locale);
    }
  }

  pub fn cancel_run(&mut self, tasks: &mut TaskEngine, tab_idx: usize, locale: Locale) {
    let Some(tab) = self.tabs.get(tab_idx) else {
      return;
    };
    let Some(run) = &tab.run else {
      return;
    };
    let tab_id = tab.id.clone();
    let run_id = run.run_id.clone();
    match run.phase {
      RunPhase::Queued => {
        self.queue.retain(|job| job.tab_id != tab_id);
        if let Some(tab) = self.tabs.get_mut(tab_idx) {
          tab.run = None;
          tab.status = t(locale, "run_cancelled").to_string();
        }
        self.log(
          tasks,
          tab_idx,
          LogLevel::Warn,
          t(locale, "log_run_cancelled"),
          Some(&run_id),
        );
      }
      RunPhase::Running => {
        let first_request = if let Some(tab) = self.tabs.get_mut(tab_idx) {
          if let Some(run) = tab.run.as_mut() {
            if run.cancelling {
              false
            } else {
              run.cancelling = true;
              true
            }
          } else {
            false
          }
        } else {
          false
        };
        if first_request {
          tasks.cancel_run(&run_id);
          if let Some(tab) = self.tabs.get_mut(tab_idx) {
            tab.status = format!("{}…", t(locale, "cancel"));
          }
          self.log(
            tasks,
            tab_idx,
            LogLevel::Warn,
            format!("{} ({})", t(locale, "log_cancel_requested"), run_id),
            Some(&run_id),
          );
        }
      }
    }
  }

  #[allow(clippy::too_many_arguments)]
  pub fn handle_pipeline_finished(
    &mut self,
    tasks: &mut TaskEngine,
    locale: Locale,
    run_id: String,
    result: Result<PipelineOutcome, String>,
    elapsed_ms: u64,
  ) {
    let Some(idx) = self
      .tabs
      .iter()
      .position(|tab| tab.run.as_ref().is_some_and(|run| run.run_id == run_id))
    else {
      // The tab may have been closed while its run was in flight; free slot for queue.
      self.pump_queue(tasks, locale);
      return;
    };
    let started_wall = self.tabs[idx]
      .run
      .as_ref()
      .map(|run| run.started_wall.clone())
      .unwrap_or_else(now_local_string);
    let tab_id = self.tabs[idx].id.clone();
    let tab_name = self.tabs[idx].display_title(locale);
    let log_level;
    let log_msg;
    let history_status: &'static str;
    let history_rows;
    let history_summary;
    let mut open_dock = false;

    {
      let tab = &mut self.tabs[idx];
      tab.run = None;
      match result {
        Ok(outcome) => {
          if outcome.execution.cancelled {
            tab.result = None;
            tab.show_result = false;
            tab.status = t(locale, "run_cancelled").to_string();
            log_level = LogLevel::Warn;
            log_msg = t(locale, "run_cancelled").to_string();
            history_status = "cancelled";
            history_rows = 0;
            history_summary = t(locale, "run_cancelled").to_string();
          } else if !outcome.execution.success {
            let summary = one_line(&outcome.execution.error);
            tab.status = format!("{}: {}", t(locale, "run_failed"), summary);
            tab.result = Some(RunResult {
              execution: outcome.execution,
              table: outcome.table,
              parse_error: outcome.parse_error,
              elapsed_ms,
            });
            tab.show_result = true;
            tab.dock_tab = DockTab::Result;
            open_dock = true;
            log_level = LogLevel::Error;
            log_msg = format!("{} ({run_id}): {}", t(locale, "log_run_failed"), summary);
            history_status = "error";
            history_rows = 0;
            history_summary = summary;
          } else {
            let rows = outcome
              .table
              .as_ref()
              .map(|table| table.total_rows as u64)
              .unwrap_or(0);
            if let Some(error) = &outcome.parse_error {
              tab.status = format!("{}: {}", t(locale, "parse_failed"), one_line(error));
              log_level = LogLevel::Warn;
              log_msg = format!("{}: {}", t(locale, "parse_failed"), one_line(error));
            } else {
              log_level = LogLevel::Info;
              tab.status = format!(
                "{} · {rows} {} · {:.1}ms",
                t(locale, "run_ok"),
                t(locale, "result_rows"),
                elapsed_ms as f64
              );
              log_msg = format!(
                "{} ({run_id}): {rows} {} · {:.1}ms",
                t(locale, "log_run_ok"),
                t(locale, "result_rows"),
                elapsed_ms as f64
              );
            }
            tab.result = Some(RunResult {
              execution: outcome.execution,
              table: outcome.table,
              parse_error: outcome.parse_error,
              elapsed_ms,
            });
            tab.show_result = true;
            tab.dock_tab = DockTab::Result;
            open_dock = true;
            tab.result_unread = idx != self.active;
            history_status = "success";
            history_rows = rows;
            history_summary = format!("{rows} {}", t(locale, "result_rows"));
          }
        }
        Err(error) => {
          let summary = one_line(&error);
          tab.run_error = Some(error.clone());
          tab.status = format!("{}: {}", t(locale, "run_failed"), summary);
          tab.show_result = true;
          tab.dock_tab = DockTab::Result;
          open_dock = true;
          tab.result_unread = idx != self.active;
          log_level = LogLevel::Error;
          log_msg = format!("{} ({run_id}): {}", t(locale, "log_run_failed"), summary);
          history_status = "error";
          history_rows = 0;
          history_summary = summary;
        }
      }
    }
    if open_dock {
      self.dock_open = true;
    }

    {
      let record = HistoryRecord {
        id: None,
        tab_id,
        tab_name,
        status: history_status.to_string(),
        duration_ms: elapsed_ms,
        rows: history_rows,
        output_summary: history_summary,
        started_at: started_wall,
      };
      tasks.save_history(record.to_json());
      self.history.insert(0, record);
      if self.history.len() > 100 {
        self.history.truncate(100);
      }
    }
    self.log(tasks, idx, log_level, log_msg, Some(&run_id));
    self.pump_queue(tasks, locale);
  }

  pub fn handle_exported(
    &mut self,
    tasks: &TaskEngine,
    locale: Locale,
    tab_id: &str,
    path: String,
    result: Result<(), String>,
  ) {
    let Some(idx) = self.tab_index(tab_id) else {
      return;
    };
    self.tabs[idx].exporting = false;
    let (level, msg) = match result {
      Ok(()) => {
        self.tabs[idx].status = format!("{} {path}", t(locale, "export_done"));
        (
          LogLevel::Info,
          format!("{} {path}", t(locale, "export_done")),
        )
      }
      Err(error) => {
        self.tabs[idx].status = format!("{}: {}", t(locale, "export_failed"), one_line(&error));
        (
          LogLevel::Error,
          format!("{}: {}", t(locale, "export_failed"), one_line(&error)),
        )
      }
    };
    self.log(tasks, idx, level, msg, None);
  }

  pub fn invalidate_result(&mut self, tab_idx: usize) {
    if let Some(tab) = self.tabs.get_mut(tab_idx) {
      if tab.run.is_none() {
        tab.result = None;
        tab.run_error = None;
        tab.show_result = false;
      }
    }
  }

  pub fn close_tab(&mut self, tasks: &mut TaskEngine, idx: usize) {
    if idx >= self.tabs.len() {
      return;
    }
    let tab_id = self.tabs[idx].id.clone();
    if let Some(run) = &self.tabs[idx].run {
      if run.phase == RunPhase::Running {
        tasks.cancel_run(&run.run_id);
      }
    }
    self.queue.retain(|job| job.tab_id != tab_id);
    self.tabs.remove(idx);
    if self.tabs.is_empty() {
      let id = self.allocate_tab_id();
      self.tabs.push(new_tab(id));
    }
    if self.active >= self.tabs.len() {
      self.active = self.tabs.len() - 1;
    } else if idx < self.active {
      self.active -= 1;
    }
  }

  pub fn set_history_from_json(&mut self, json: &str) -> Result<(), String> {
    let values: Vec<Value> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    self.history = values.iter().filter_map(HistoryRecord::from_json).collect();
    Ok(())
  }

  pub fn clear_history_local(&mut self) {
    self.history.clear();
  }

  pub fn should_queue(&self) -> bool {
    self.active_run_count() >= self.max_concurrent || !self.queue.is_empty()
  }

  /// Optional override for `no_headers` set by the shell from config.db.
  pub fn set_no_headers(&mut self, no_headers: bool) {
    self.no_headers_override = Some(no_headers);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn log_filters_match_levels() {
    assert!(LogFilter::All.matches(LogLevel::Error));
    assert!(LogFilter::Warn.matches(LogLevel::Warn));
    assert!(!LogFilter::Info.matches(LogLevel::Error));
  }

  #[test]
  fn history_record_round_trips_through_json() {
    let record = HistoryRecord {
      id: Some(7),
      tab_id: "tab-1".into(),
      tab_name: "sales.csv".into(),
      status: "success".into(),
      duration_ms: 77,
      rows: 16,
      output_summary: "16 rows".into(),
      started_at: "2026-12-24 20:00:00".into(),
    };
    let value: Value = serde_json::from_str(&record.to_json()).unwrap();
    let parsed = HistoryRecord::from_json(&value).unwrap();
    assert_eq!(parsed, record);
  }

  #[test]
  fn closing_tabs_keeps_one_tab_and_clamps_active() {
    let mut tasks = TaskEngine::new();
    let mut wb = Workbench::new(4);
    let second = wb.push_empty_tab();
    wb.active = second;
    wb.close_tab(&mut tasks, 0);
    assert_eq!(wb.tabs.len(), 1);
    assert_eq!(wb.active, 0);
    wb.close_tab(&mut tasks, 0);
    assert_eq!(wb.tabs.len(), 1);
  }

  #[test]
  fn queue_condition_respects_limit_and_existing_queue() {
    let mut wb = Workbench::new(1);
    assert!(!wb.should_queue());
    wb.tabs[0].run = Some(TabRun {
      run_id: "r1".into(),
      phase: RunPhase::Running,
      started_at: Instant::now(),
      started_wall: now_local_string(),
      cancelling: false,
    });
    assert!(wb.should_queue());
    wb.tabs[0].run = None;
    wb.queue.push_back(QueuedRun {
      tab_id: "tab-1".into(),
      run_id: "r2".into(),
      input_path: "x.csv".into(),
      delimiter: ",".into(),
      no_headers: false,
      commands: crate::task::build_filter_commands(&["amount > 1".into()]),
    });
    assert!(wb.should_queue());
  }

  #[test]
  fn local_timestamp_has_expected_shape() {
    let now = now_local_string();
    assert_eq!(now.len(), 19);
    assert_eq!(&now[4..5], "-");
    assert_eq!(&now[13..14], ":");
  }

  #[test]
  fn cancelling_a_queued_run_removes_it_from_the_queue() {
    let mut tasks = TaskEngine::new();
    let mut wb = Workbench::new(1);
    let tab_id = wb.tabs[0].id.clone();
    wb.tabs[0].run = Some(TabRun {
      run_id: "queued-1".into(),
      phase: RunPhase::Queued,
      started_at: Instant::now(),
      started_wall: now_local_string(),
      cancelling: false,
    });
    wb.queue.push_back(QueuedRun {
      tab_id: tab_id.clone(),
      run_id: "queued-1".into(),
      input_path: "x.csv".into(),
      delimiter: ",".into(),
      no_headers: false,
      commands: crate::task::build_filter_commands(&["true".into()]),
    });
    wb.cancel_run(&mut tasks, 0, Locale::En);
    assert!(wb.tabs[0].run.is_none());
    assert!(wb.queue.is_empty());
    assert_eq!(wb.tabs[0].logs.len(), 1);
  }

  #[test]
  fn invalidate_result_clears_only_idle_tab() {
    let mut wb = Workbench::new(4);
    wb.tabs[0].result = Some(RunResult {
      execution: ExecutionResult {
        success: true,
        output: "a,b\n1,2\n".into(),
        error: String::new(),
        cancelled: false,
        step_errors: Default::default(),
      },
      table: None,
      parse_error: None,
      elapsed_ms: 1,
    });
    wb.tabs[0].show_result = true;
    wb.invalidate_result(0);
    assert!(wb.tabs[0].result.is_none());
    assert!(!wb.tabs[0].show_result);

    wb.tabs[0].result = Some(RunResult {
      execution: ExecutionResult {
        success: true,
        output: "a,b\n1,2\n".into(),
        error: String::new(),
        cancelled: false,
        step_errors: Default::default(),
      },
      table: None,
      parse_error: None,
      elapsed_ms: 1,
    });
    wb.tabs[0].run = Some(TabRun {
      run_id: "r".into(),
      phase: RunPhase::Running,
      started_at: Instant::now(),
      started_wall: now_local_string(),
      cancelling: false,
    });
    wb.invalidate_result(0);
    assert!(wb.tabs[0].result.is_some());
  }

  #[test]
  fn view_dock_toggles_single_active_panel() {
    let mut wb = Workbench::new(4);
    assert!(wb.view_panel.is_none());
    wb.toggle_view_panel(ViewPanel::Profile);
    assert_eq!(wb.view_panel, Some(ViewPanel::Profile));
    wb.toggle_view_panel(ViewPanel::Versions);
    assert_eq!(wb.view_panel, Some(ViewPanel::Versions));
    wb.toggle_view_panel(ViewPanel::Versions);
    assert!(wb.view_panel.is_none());
  }

  #[test]
  fn versions_round_trip_through_json() {
    let graph = serde_json::json!({"version": 1, "nodes": [], "edges": []});
    let entries = vec![VersionEntry {
      id: "v-1".into(),
      name: "baseline".into(),
      created_at: "2026-12-24 10:00:00".into(),
      steps: 2,
      graph,
    }];
    let json = serialize_versions(&entries);
    let parsed = parse_versions(&json).expect("versions parse");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "baseline");
    assert_eq!(parsed[0].steps, 2);
    assert!(parsed[0].graph.is_object());
    assert!(parse_versions("not json").is_err());
    assert!(parse_versions("{}").is_err());
  }
}
