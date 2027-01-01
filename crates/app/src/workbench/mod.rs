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

pub mod log_groups;
pub mod render;
pub mod viewdock;

pub const MAX_CONCURRENT_LIMIT: usize = 16;
pub const DEFAULT_MAX_CONCURRENT: usize = 4;
/// React `DOCK_WIDTH_DEFAULT`: double-clicking the ViewDock grip restores it.
pub const DEFAULT_VIEW_WIDTH: f32 = 320.0;

/// Right-side view dock panels (design 076 A: single slot + tab strip).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewPanel {
  Profile,
  Versions,
  Variables,
  Ai,
}

impl ViewPanel {
  /// Same order as the React rail (version, profile, variables, AI).
  pub const ALL: [ViewPanel; 4] = [
    ViewPanel::Versions,
    ViewPanel::Profile,
    ViewPanel::Variables,
    ViewPanel::Ai,
  ];

  pub fn title_key(self) -> &'static str {
    match self {
      ViewPanel::Profile => "view_profile",
      ViewPanel::Versions => "view_versions",
      ViewPanel::Variables => "view_variables",
      ViewPanel::Ai => "view_ai",
    }
  }

  /// Lucide-equivalent rail icons: History / Table / Braces / Sparkle (AI).
  pub fn icon(self) -> IconName {
    match self {
      ViewPanel::Profile => IconName::Table,
      ViewPanel::Versions => IconName::History,
      ViewPanel::Variables => IconName::Braces,
      ViewPanel::Ai => IconName::Sparkle,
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
  pub tags: Vec<String>,
  /// Version this one was saved from (React `PipelineVersion.parentId`),
  /// used by the timeline view to nest children under their parent.
  pub parent_id: Option<String>,
}

/// Inline editor opened from a version row's menu (rename message / add tag).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VersionEditorKind {
  Name,
  Tag,
}

/// Inline version row editor state (React `VersionLogRow` editor block).
#[derive(Clone, Debug)]
pub struct VersionEditor {
  pub version_id: String,
  pub kind: VersionEditorKind,
  pub value: String,
}

/// Version action waiting for the confirm dialog (React ConfirmDialog).
#[derive(Clone, Debug)]
pub enum VersionPendingAction {
  Restore { id: String },
  Delete { id: String, name: String },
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
      tags: value
        .get("tags")
        .and_then(|tags| tags.as_array())
        .map(|tags| {
          tags
            .iter()
            .filter_map(|tag| tag.as_str())
            .map(|tag| tag.trim().trim_start_matches('#').to_string())
            .filter(|tag| !tag.is_empty())
            .collect()
        })
        .unwrap_or_default(),
      parent_id: value
        .get("parentId")
        .and_then(|id| id.as_str())
        .filter(|id| !id.is_empty())
        .map(str::to_string),
    })
  }

  pub fn to_json(&self) -> serde_json::Value {
    serde_json::json!({
      "id": self.id,
      "name": self.name,
      "createdAt": self.created_at,
      "steps": self.steps,
      "graph": self.graph,
      "tags": self.tags,
      "parentId": self.parent_id,
    })
  }
}

/// One declared pipeline variable (React `PipelineVariable`): the effective
/// values used at run time stay in `TabState.variables`.
#[derive(Clone, Debug, PartialEq)]
pub struct VariableDecl {
  pub name: String,
  pub default_value: String,
  pub value_type: String,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BranchStatus {
  Queued,
  Running,
  Done,
  Failed,
  Cancelled,
}

/// One executable branch (input → leaf chain) of the latest run on a tab.
/// Non-active branches keep their result here; the active branch's result is
/// mirrored in `TabState.result` so existing UI code keeps reading one slot.
pub struct BranchRun {
  /// Zero-based index in the full branch plan (before selection filtering).
  pub index: usize,
  pub run_id: String,
  pub status: BranchStatus,
  pub labels: Vec<String>,
  pub commands: Vec<PipelineCommand>,
  pub input_path: String,
  pub delimiter: String,
  pub no_headers: bool,
  pub result: Option<RunResult>,
  pub error: Option<String>,
  pub elapsed_ms: u64,
  pub started_wall: String,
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
  Success,
  Warn,
  Error,
}

impl LogLevel {
  pub fn label(self) -> &'static str {
    match self {
      LogLevel::Info => "INFO",
      LogLevel::Success => "SUCCESS",
      LogLevel::Warn => "WARN",
      LogLevel::Error => "ERROR",
    }
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogFilter {
  All,
  Info,
  Success,
  Warn,
  Error,
}

impl LogFilter {
  pub fn matches(self, level: LogLevel) -> bool {
    match self {
      LogFilter::All => true,
      LogFilter::Info => level == LogLevel::Info,
      LogFilter::Success => level == LogLevel::Success,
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
  /// Owning run (`run:<id>` grouping for the log drawer; `None` falls back
  /// to a per-tab group).
  pub run_id: Option<String>,
  /// Epoch milliseconds, for group ordering and durations.
  pub at_ms: u64,
  /// Day number (UTC+8), for the drawer's day separators.
  pub day: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryRecord {
  pub id: Option<i64>,
  pub tab_id: String,
  pub tab_name: String,
  pub pipeline_snapshot_hash: String,
  pub version_id: Option<String>,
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
      pipeline_snapshot_hash: value
        .get("pipelineSnapshotHash")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string(),
      version_id: value
        .get("versionId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string),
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
      "pipelineSnapshotHash": self.pipeline_snapshot_hash,
      "versionId": self.version_id,
      "status": self.status,
      "durationMs": self.duration_ms,
      "rows": self.rows,
      "outputSummary": self.output_summary,
      "startedAt": self.started_at,
    })
    .to_string()
  }
}

/// Compact execution summary stored with each history record as JSON
/// (`{columns, rows, bytes, preview}`), matching the Tauri/v0.8.10 schema.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OutputSummary {
  #[serde(default)]
  pub columns: u64,
  #[serde(default)]
  pub rows: u64,
  #[serde(default)]
  pub bytes: u64,
  #[serde(default)]
  pub preview: Vec<String>,
}

impl OutputSummary {
  pub fn parse(raw: &str) -> Option<Self> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.starts_with('{') {
      return None;
    }
    serde_json::from_str(trimmed).ok()
  }

  pub fn to_json(&self) -> String {
    serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
  }

  /// Build the compact summary from the successful branch results: row/column
  /// counts from the parsed tables, UTF-8 byte size and the first three
  /// non-empty output lines.
  pub fn from_results(results: &[&RunResult]) -> Self {
    let mut summary = OutputSummary::default();
    for result in results {
      if !result.execution.success {
        continue;
      }
      let text = result.execution.output.trim();
      if text.is_empty() {
        continue;
      }
      summary.bytes = summary.bytes.saturating_add(text.len() as u64);
      if let Some(table) = &result.table {
        summary.columns = summary.columns.max(table.headers.len() as u64);
        summary.rows = summary.rows.saturating_add(table.total_rows as u64);
      }
      if summary.preview.is_empty() {
        summary.preview = text
          .lines()
          .map(str::trim)
          .filter(|line| !line.is_empty())
          .take(3)
          .map(str::to_string)
          .collect();
      }
    }
    summary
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
  /// Latest run's branches (selected branches only, in plan order).
  pub branches: Vec<BranchRun>,
  /// Index into `branches` whose result is mirrored in `result`.
  pub active_branch: usize,
  /// User-selected plan indexes for the next run; empty = all branches.
  pub selected_branches: Vec<usize>,
  /// New result waiting for the user to look at the Result dock tab.
  pub result_unread: bool,
  pub show_result: bool,
  pub exporting: bool,
  pub logs: Vec<LogEntry>,
  /// Collapsed group keys in the log drawer (session-only).
  pub log_collapsed: std::collections::HashSet<String>,
  /// Log drawer group headers hovered on the previous frame (session-only,
  /// drives the hover-revealed copy/re-run actions).
  pub log_hover: std::collections::HashMap<String, bool>,
  pub dock_tab: DockTab,
  /// View dock: profile CSV stats (`None` = not loaded yet).
  pub profile: Option<Result<Vec<Vec<String>>, String>>,
  pub profile_loading: bool,
  /// Column names whose profile detail is expanded (React DataProfileRow).
  pub profile_expanded: std::collections::BTreeSet<String>,
  /// Column search query in the profile panel.
  pub profile_search: String,
  /// Profile sort toggle: false = column order, true = most missing first.
  pub profile_sort_missing: bool,
  /// View dock: saved pipeline versions for this tab's file.
  pub versions: Vec<VersionEntry>,
  pub versions_loaded: bool,
  pub versions_loading: bool,
  pub version_name: String,
  pub versions_message: Option<String>,
  /// Versions search query (React VersionControlPanel).
  pub versions_search: String,
  /// Versions composer open (header "Save version" opens it).
  pub version_composer_open: bool,
  /// Composer tags draft (comma separated).
  pub version_tags_input: String,
  /// "Clear all versions" confirmation box open.
  pub versions_clear_confirm: bool,
  /// Versions footer view mode: false = flat list, true = timeline tree.
  pub versions_timeline: bool,
  /// Version row expanded to show its diff against the compare target.
  pub version_expanded: Option<String>,
  /// Baseline for the expanded diff: `"current"` = workspace, else a version id.
  pub version_compare_target: String,
  /// Inline row editor (rename / add tag) opened from the row menu.
  pub version_editor: Option<VersionEditor>,
  /// Restore/delete awaiting the confirm dialog.
  pub version_pending: Option<VersionPendingAction>,
  /// Saved version the pipeline currently matches (set on save/restore).
  pub current_version_id: Option<String>,
  /// View dock: pipeline variable values keyed by placeholder name.
  pub variables: BTreeMap<String, String>,
  /// Declared variables (React `tab.variables`): name / default value / type.
  pub declared_variables: Vec<VariableDecl>,
  pub variable_add_open: bool,
  pub variable_new_name: String,
  pub variable_new_type: String,
  pub variable_expanded: Option<String>,
  pub variable_editing: Option<String>,
  pub variable_draft: String,
  pub variable_row_menu: Option<String>,
  pub variables_menu_open: bool,
  pub variables_clear_confirm: bool,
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
      && self.branches.is_empty()
      && self.logs.is_empty()
  }

  /// `(done, total)` branch counts for the latest run (including failed and
  /// cancelled branches as done).
  pub fn branch_progress(&self) -> (usize, usize) {
    let done = self
      .branches
      .iter()
      .filter(|branch| {
        matches!(
          branch.status,
          BranchStatus::Done | BranchStatus::Failed | BranchStatus::Cancelled
        )
      })
      .count();
    (done, self.branches.len())
  }

  /// Index into `branches` of the currently running (or first queued) branch.
  pub fn current_branch(&self) -> Option<usize> {
    self
      .branches
      .iter()
      .position(|branch| branch.status == BranchStatus::Running)
      .or_else(|| {
        self
          .branches
          .iter()
          .position(|branch| branch.status == BranchStatus::Queued)
      })
  }

  /// Clear the previous run's result, error and branch records together.
  pub fn clear_run_result(&mut self) {
    self.result = None;
    self.run_error = None;
    self.branches.clear();
    self.active_branch = 0;
    self.show_result = false;
  }

  /// Switch the visible result branch, swapping `result` with the branch's
  /// stored result so results are moved without cloning.
  pub fn select_branch(&mut self, index: usize) {
    if index >= self.branches.len() || index == self.active_branch {
      return;
    }
    if self.active_branch < self.branches.len() {
      if let Some(result) = self.result.take() {
        self.branches[self.active_branch].result = Some(result);
      }
    }
    self.active_branch = index;
    self.result = self.branches[index].result.take();
    self.run_error = self.branches[index].error.clone();
  }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct AiChatMessage {
  pub role: String,
  pub content: String,
  #[serde(default)]
  pub timestamp: u64,
}

#[derive(Clone, Debug, serde::Deserialize, PartialEq)]
pub struct AiSessionSummary {
  pub id: String,
  pub title: String,
  #[serde(default)]
  pub updated_at: String,
  #[serde(default)]
  pub message_count: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AiClarification {
  pub question: String,
  pub options: Vec<String>,
  pub original_query: String,
}

/// State of the right-dock AI chat panel (mirrors React AIPanel: provider /
/// model / key from config, persisted sessions, streaming chat, feedback and
/// clarification).
pub struct AiPanelState {
  pub messages: Vec<AiChatMessage>,
  pub input: String,
  pub sending: bool,
  pub request_id: u64,
  pub error: Option<String>,
  pub token_total: u64,
  pub sessions: Vec<AiSessionSummary>,
  pub sessions_loaded: bool,
  pub sessions_loading: bool,
  pub history_open: bool,
  pub active_session: Option<String>,
  pub session_title: String,
  pub confirm_delete: bool,
  pub renaming: Option<(String, String)>,
  pub provider: String,
  pub model: String,
  pub base_url: String,
  pub api_key: String,
  pub key_loaded: bool,
  pub key_loading: bool,
  pub key_error: Option<String>,
  pub config_loaded: bool,
  /// Whether the startup "open newest conversation" bootstrap has run.
  pub bootstrapped: bool,
  /// After deleting the active conversation the next session list opens the
  /// newest remaining conversation.
  pub reload_first_after_sessions: bool,
  /// Session id to load as soon as the shell sees it (set by state results).
  pub pending_load_session: Option<String>,
  /// Feedback per message index: `1` helpful, `-1` not helpful.
  pub feedback: std::collections::BTreeMap<usize, i8>,
  pub feedback_dialog: Option<usize>,
  pub feedback_text: String,
  pub clarification: Option<AiClarification>,
  pub last_timestamp: u64,
  /// `(message count, last content length)` already scrolled to the bottom.
  pub scroll_marker: (usize, usize),
  pub focus_input: bool,
  /// Timestamp of the user message highlighted in the timeline (0 = latest).
  pub active_timeline: u64,
  /// Message index a timeline dot asked to scroll into view.
  pub timeline_target: Option<usize>,
}

impl Default for AiPanelState {
  fn default() -> Self {
    Self {
      messages: Vec::new(),
      input: String::new(),
      sending: false,
      request_id: 0,
      error: None,
      token_total: 0,
      sessions: Vec::new(),
      sessions_loaded: false,
      sessions_loading: false,
      history_open: false,
      active_session: None,
      session_title: String::new(),
      confirm_delete: false,
      renaming: None,
      provider: "deepseek".to_string(),
      model: "deepseek-v4-flash".to_string(),
      base_url: String::new(),
      api_key: String::new(),
      key_loaded: false,
      key_loading: false,
      key_error: None,
      config_loaded: false,
      bootstrapped: false,
      reload_first_after_sessions: false,
      pending_load_session: None,
      feedback: std::collections::BTreeMap::new(),
      feedback_dialog: None,
      feedback_text: String::new(),
      clarification: None,
      last_timestamp: 0,
      scroll_marker: (0, 0),
      focus_input: false,
      active_timeline: 0,
      timeline_target: None,
    }
  }
}

#[derive(Clone, Copy, Debug)]
pub struct SimpleColumnMenu {
  pub col: usize,
  pub x: f32,
  pub y: f32,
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
  pub simple_column_menu: Option<SimpleColumnMenu>,
  pub view_panel: Option<ViewPanel>,
  /// ViewDock width (default 320, drag range 280..420).
  pub view_width: f32,
  /// Active ViewDock resize drag: `(pointer_x_at_press, width_at_press)`.
  pub view_drag_start: Option<(f32, f32)>,
  pub view_text_focused: bool,
  pub ai: AiPanelState,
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
    branches: Vec::new(),
    active_branch: 0,
    selected_branches: Vec::new(),
    result_unread: false,
    show_result: false,
    exporting: false,
    logs: Vec::new(),
    log_collapsed: std::collections::HashSet::new(),
    log_hover: std::collections::HashMap::new(),
    dock_tab: DockTab::Logs,
    profile: None,
    profile_loading: false,
    profile_expanded: std::collections::BTreeSet::new(),
    profile_search: String::new(),
    profile_sort_missing: false,
    versions: Vec::new(),
    versions_loaded: false,
    versions_loading: false,
    version_name: String::new(),
    versions_message: None,
    versions_search: String::new(),
    version_composer_open: false,
    version_tags_input: String::new(),
    versions_clear_confirm: false,
    versions_timeline: false,
    version_expanded: None,
    version_compare_target: "current".to_string(),
    version_editor: None,
    version_pending: None,
    current_version_id: None,
    variables: BTreeMap::new(),
    declared_variables: Vec::new(),
    variable_add_open: false,
    variable_new_name: String::new(),
    variable_new_type: "string".to_string(),
    variable_expanded: None,
    variable_editing: None,
    variable_draft: String::new(),
    variable_row_menu: None,
    variables_menu_open: false,
    variables_clear_confirm: false,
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

/// Epoch milliseconds right now.
pub fn now_epoch_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|duration| duration.as_millis() as u64)
    .unwrap_or(0)
}

/// Day number (UTC+8) for an epoch-milliseconds stamp - same offset as
/// `now_local_string`.
pub fn day_number_from_ms(at_ms: u64) -> i64 {
  ((at_ms / 1000).saturating_add(8 * 3600) / 86_400) as i64
}

/// `(month, day)` for a UTC+8 day number (Howard Hinnant's civil_from_days,
/// the same calendar `now_local_string` uses).
pub fn civil_month_day(day: i64) -> (u32, u32) {
  let z = day + 719_468;
  let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
  let doe = z - era * 146_097;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let month = if mp < 10 { mp + 3 } else { mp - 9 };
  (month as u32, d as u32)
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
      simple_column_menu: None,
      view_panel: None,
      view_width: DEFAULT_VIEW_WIDTH,
      view_drag_start: None,
      view_text_focused: false,
      ai: AiPanelState::default(),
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
    let at_ms = now_epoch_ms();
    let entry = LogEntry {
      time: clock_hms(),
      level,
      tab_name: tab_name.clone(),
      message: message.clone(),
      run_id: run_id.map(str::to_string),
      at_ms,
      day: day_number_from_ms(at_ms),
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
      tab.clear_run_result();
      tab.exporting = false;
      tab.status_loading = true;
      tab.status = format!("{} {path}", t(locale, "loading"));
      tab.flow.reset();
      tab.logs.clear();
    }
    // No log line here (main parity): opening a file only logs failures.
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
    // Main parity: a successful open writes no log line; only failures do.
    let mut log_line: Option<(LogLevel, String)> = None;
    {
      let tab = &mut self.tabs[idx];
      tab.status_loading = false;
      tab.title = title_from_path(&path);
      tab.flow.reset();
      tab.clear_run_result();
      tab.profile = None;
      tab.profile_loading = false;
      tab.profile_expanded.clear();
      tab.profile_search.clear();
      tab.versions.clear();
      tab.versions_loaded = false;
      tab.versions_loading = false;
      tab.versions_message = None;
      tab.versions_search.clear();
      tab.version_composer_open = false;
      tab.version_expanded = None;
      tab.version_compare_target = "current".to_string();
      tab.version_editor = None;
      tab.version_pending = None;
      tab.versions_clear_confirm = false;
      tab.variables.clear();
      tab.declared_variables.clear();
      tab.variable_add_open = false;
      tab.variable_new_name.clear();
      tab.variable_expanded = None;
      tab.variable_editing = None;
      tab.variable_row_menu = None;
      tab.variables_menu_open = false;
      tab.variables_clear_confirm = false;
      tab.run_error = None;
      tab.branches.clear();
      tab.active_branch = 0;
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
        }
        Err(error) => {
          tab.error = Some(error.clone());
          tab.status = format!("{}: {path}", t(locale, "open_failed"));
          log_line = Some((
            LogLevel::Error,
            format!(
              "{}: {} ({path})",
              t(locale, "open_failed"),
              one_line(&error)
            ),
          ));
        }
      }
    }
    if let Some((log_level, log_msg)) = log_line {
      self.log(tasks, idx, log_level, log_msg, None);
    }
  }

  /// Main-parity run-start line: `Executing branch {n}/{total}: alias -> alias`
  /// (main `executeBranch`; aliases are the canvas node labels).
  fn run_branch_start_line(&self, tab_idx: usize, run_id: &str) -> String {
    if let Some(tab) = self.tabs.get(tab_idx) {
      let total = tab.branches.len();
      if let Some(position) = tab
        .branches
        .iter()
        .position(|branch| branch.run_id == run_id)
      {
        let labels = tab.branches[position].labels.join(" -> ");
        return format!("Executing branch {}/{}: {}", position + 1, total, labels);
      }
    }
    "Executing branch".to_string()
  }

  pub fn start_run(
    &mut self,
    tasks: &mut TaskEngine,
    tab_idx: usize,
    locale: Locale,
    xan_installed: Option<bool>,
  ) -> bool {
    self.start_run_with_selection(tasks, tab_idx, locale, xan_installed, None)
  }

  /// Like `start_run`, but an explicit branch selection overrides the tab's
  /// persisted `selected_branches` for this run only (React `handleRunTab`
  /// per-run selection: rerun one branch / run remaining branches).
  pub fn start_run_with_selection(
    &mut self,
    tasks: &mut TaskEngine,
    tab_idx: usize,
    locale: Locale,
    xan_installed: Option<bool>,
    selection: Option<Vec<usize>>,
  ) -> bool {
    let Some(existing) = self.tabs.get(tab_idx) else {
      return false;
    };
    if existing.run.is_some() {
      return false;
    }
    let tab_id = existing.id.clone();
    let launch_param = {
      let tab = &mut self.tabs[tab_idx];
      let Some(file) = &tab.file else {
        tab.status = t(locale, "no_file").to_string();
        return false;
      };
      if xan_installed == Some(false) {
        tab.status = t(locale, "xan_needed").to_string();
        return false;
      }
      let input_path = file.path.clone();
      let delimiter = file.data.delimiter.clone();
      let branch_ids = tab.flow.branches();
      let branch_cmds = tab.flow.branch_commands_with_vars(&tab.variables);
      let branch_labels: Vec<Vec<String>> = branch_ids
        .iter()
        .map(|ids| {
          ids
            .iter()
            .filter_map(|id| {
              tab
                .flow
                .nodes
                .iter()
                .find(|node| node.id == *id)
                .map(|node| node.display_title())
            })
            .collect()
        })
        .collect();
      if branch_cmds.is_empty() {
        tab.status = t(locale, "no_steps").to_string();
        return false;
      }
      if let Some(step) = branch_cmds
        .iter()
        .flatten()
        .find(|step| !step.missing_required.is_empty())
      {
        let node_id = step.node_id;
        let command_id = step.command_id.clone();
        tab.flow.open_panel(node_id);
        tab.status = if command_id == "filter" {
          t(locale, "filter_expr_required").to_string()
        } else {
          t(locale, "step_params_required").to_string()
        };
        return false;
      }
      let total = branch_cmds.len();
      let mut selected: Vec<usize> = if let Some(explicit) = selection {
        explicit
          .into_iter()
          .filter(|index| *index < total)
          .collect()
      } else if tab.selected_branches.is_empty() {
        (0..total).collect()
      } else {
        tab
          .selected_branches
          .iter()
          .copied()
          .filter(|index| *index < total)
          .collect()
      };
      selected.sort_unstable();
      selected.dedup();
      if selected.is_empty() {
        selected = (0..total).collect();
      }
      (tab_id, input_path, delimiter, branch_labels, branch_cmds, selected)
    };
    let (tab_id, input_path, delimiter, branch_labels, branch_cmds, selected) = launch_param;
    let no_headers = self.no_headers_override.unwrap_or(false);
    let base_run_id = self.next_run_id(&tab_id);
    let should_queue = self.should_queue();
    let (first_run_id, first_commands) = {
      let tab = &mut self.tabs[tab_idx];
      let mut branch_runs = Vec::with_capacity(selected.len());
      for (slot, plan_index) in selected.iter().enumerate() {
        let run_id = if slot == 0 {
          base_run_id.clone()
        } else {
          format!("{base_run_id}-b{}", plan_index + 1)
        };
        let commands: Vec<PipelineCommand> = branch_cmds[*plan_index]
          .iter()
          .map(|step| step.command.clone())
          .collect();
        branch_runs.push(BranchRun {
          index: *plan_index,
          run_id,
          status: if slot == 0 && !should_queue {
            BranchStatus::Running
          } else {
            BranchStatus::Queued
          },
          labels: branch_labels[*plan_index].clone(),
          commands,
          input_path: input_path.clone(),
          delimiter: delimiter.clone(),
          no_headers,
          result: None,
          error: None,
          elapsed_ms: 0,
          started_wall: now_local_string(),
        });
      }
      let first_run_id = branch_runs[0].run_id.clone();
      let first_commands = branch_runs[0].commands.clone();
      tab.branches = branch_runs;
      tab.active_branch = 0;
      tab.result = None;
      tab.run_error = None;
      tab.show_result = false;
      tab.run = Some(TabRun {
        run_id: first_run_id.clone(),
        phase: if should_queue {
          RunPhase::Queued
        } else {
          RunPhase::Running
        },
        started_at: Instant::now(),
        started_wall: now_local_string(),
        cancelling: false,
      });
      if should_queue {
        tab.status = format!("{}…", t(locale, "run_queued"));
      } else {
        tab.status = format!("{}…", t(locale, "running"));
      }
      (first_run_id, first_commands)
    };
    if should_queue {
      self.queue.push_back(QueuedRun {
        tab_id,
        run_id: first_run_id.clone(),
        input_path,
        delimiter,
        no_headers,
        commands: first_commands,
      });
      self.log(
        tasks,
        tab_idx,
        LogLevel::Warn,
        format!("{} ({})", t(locale, "log_run_queued"), first_run_id),
        Some(&first_run_id),
      );
    } else {
      let start_line = self.run_branch_start_line(tab_idx, &first_run_id);
      self.log(
        tasks,
        tab_idx,
        LogLevel::Info,
        start_line,
        Some(&first_run_id),
      );
      tasks.run_commands(
        first_run_id,
        input_path,
        delimiter,
        no_headers,
        first_commands,
      );
    }
    self.tabs[tab_idx].flow.mark_saved();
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
    if let Some(branch) = self.tabs[idx].branches.get_mut(0) {
      branch.status = BranchStatus::Running;
      branch.started_wall = now_local_string();
    }
    self.tabs[idx].status = format!("{}…", t(locale, "running"));
    let start_line = self.run_branch_start_line(idx, &job.run_id);
    self.log(tasks, idx, LogLevel::Info, start_line, Some(&job.run_id));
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
          tab.result = None;
          tab.run_error = None;
          for branch in &mut tab.branches {
            if matches!(branch.status, BranchStatus::Queued | BranchStatus::Running) {
              branch.status = BranchStatus::Cancelled;
              branch.error = Some(t(locale, "run_cancelled").to_string());
            }
          }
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
      let found = self.tabs.iter().enumerate().find_map(|(index, tab)| {
        let run = tab.run.as_ref()?;
        if let Some(position) = tab
          .branches
          .iter()
          .position(|branch| branch.run_id == run_id)
        {
          return Some((index, position));
        }
        if run.run_id == run_id {
          return Some((index, usize::MAX));
        }
        None
      });
      let Some((idx, mut branch_idx)) = found else {
        // The tab may have been closed while its run was in flight; free slot for queue.
        self.pump_queue(tasks, locale);
        return;
      };
      if branch_idx == usize::MAX {
        // Legacy single-run state without branch records: synthesize branch 0.
        let started = self.tabs[idx]
          .run
          .as_ref()
          .map(|run| run.started_wall.clone())
          .unwrap_or_else(now_local_string);
        let tab = &mut self.tabs[idx];
        tab.branches.push(BranchRun {
          index: 0,
          run_id: run_id.clone(),
          status: BranchStatus::Running,
          labels: Vec::new(),
          commands: Vec::new(),
          input_path: String::new(),
          delimiter: String::new(),
          no_headers: false,
          result: None,
          error: None,
          elapsed_ms: 0,
          started_wall: started,
        });
        branch_idx = tab.branches.len() - 1;
      }
      let is_active_tab = idx == self.active;
      let tab_id = self.tabs[idx].id.clone();
      let tab_name = self.tabs[idx].display_title(locale);
      let mut launch_next: Option<(String, String, String, bool, Vec<PipelineCommand>)> = None;
      let mut finalize = false;
      {
        let tab = &mut self.tabs[idx];
        {
          let branch = &mut tab.branches[branch_idx];
          branch.elapsed_ms = elapsed_ms;
          match result {
            Ok(outcome) => {
              if outcome.execution.cancelled {
                branch.status = BranchStatus::Cancelled;
                branch.error = Some(t(locale, "run_cancelled").to_string());
                branch.result = None;
              } else if !outcome.execution.success {
                let summary = one_line(&outcome.execution.error);
                branch.status = BranchStatus::Failed;
                branch.error = Some(summary);
                branch.result = Some(RunResult {
                  execution: outcome.execution,
                  table: outcome.table,
                  parse_error: outcome.parse_error,
                  elapsed_ms,
                });
              } else {
                branch.status = BranchStatus::Done;
                branch.error = None;
                branch.result = Some(RunResult {
                  execution: outcome.execution,
                  table: outcome.table,
                  parse_error: outcome.parse_error,
                  elapsed_ms,
                });
              }
            }
            Err(error) => {
              branch.status = BranchStatus::Failed;
              branch.error = Some(one_line(&error));
              branch.result = None;
            }
          }
        }
        let cancelled_branch = tab.branches[branch_idx].status == BranchStatus::Cancelled;
        if cancelled_branch {
          for branch in tab.branches.iter_mut().skip(branch_idx + 1) {
            if branch.status == BranchStatus::Queued {
              branch.status = BranchStatus::Cancelled;
            }
          }
          finalize = true;
        } else if let Some(next_idx) = tab
          .branches
          .iter()
          .position(|branch| branch.status == BranchStatus::Queued)
        {
          let next = &mut tab.branches[next_idx];
          next.status = BranchStatus::Running;
          next.started_wall = now_local_string();
          let info = (
            next.run_id.clone(),
            next.input_path.clone(),
            next.delimiter.clone(),
            next.no_headers,
            next.commands.clone(),
          );
          let next_started_wall = next.started_wall.clone();
          if let Some(run) = tab.run.as_mut() {
            run.run_id = info.0.clone();
            run.started_at = Instant::now();
            run.started_wall = next_started_wall;
          }
          launch_next = Some(info);
        } else {
          finalize = true;
        }

        if finalize {
          let was_active = tab.active_branch;
          if tab.active_branch >= tab.branches.len() {
            tab.active_branch = 0;
          }
          let has_payload = |branch: &BranchRun| branch.result.is_some() || branch.error.is_some();
          let active_has_payload = tab.active_branch < tab.branches.len()
            && (has_payload(&tab.branches[tab.active_branch])
              || (was_active == tab.active_branch
                && (tab.result.is_some() || tab.run_error.is_some())));
          if !active_has_payload {
            if let Some(position) = tab.branches.iter().position(has_payload) {
              tab.active_branch = position;
            }
          }
          let switched = was_active != tab.active_branch;
          if let Some(branch) = tab.branches.get_mut(tab.active_branch) {
            if let Some(result) = branch.result.take() {
              tab.result = Some(result);
              tab.run_error = branch.error.clone();
            } else if switched {
              tab.result = None;
              tab.run_error = branch.error.clone();
            } else if branch.error.is_some() {
              tab.run_error = branch.error.clone();
            }
          } else {
            tab.result = None;
            tab.run_error = None;
          }
          tab.run = None;
          tab.show_result = true;
          tab.dock_tab = DockTab::Result;
          if !is_active_tab {
            tab.result_unread = true;
          }
          let (done, total) = tab.branch_progress();
          let failed = tab
            .branches
            .iter()
            .filter(|branch| branch.status == BranchStatus::Failed)
            .count();
          let cancelled = tab
            .branches
            .iter()
            .filter(|branch| branch.status == BranchStatus::Cancelled)
            .count();
          let rows = tab
            .result
            .as_ref()
            .and_then(|result| result.table.as_ref())
            .map(|table| table.total_rows as u64)
            .unwrap_or(0);
          let active_success = tab
            .result
            .as_ref()
            .is_some_and(|result| result.execution.success);
          let branch_note = if total > 1 {
            format!(
              "{} · ",
              t(locale, "branch_progress")
                .replace("{done}", &done.to_string())
                .replace("{total}", &total.to_string())
            )
          } else {
            String::new()
          };
          if cancelled > 0 && !active_success && failed == 0 {
            tab.status = format!("{}{}", branch_note, t(locale, "run_cancelled"));
          } else if active_success {
            let parse_error = tab
              .result
              .as_ref()
              .and_then(|result| result.parse_error.as_deref());
            if let Some(error) = parse_error {
              tab.status = format!("{}: {}", t(locale, "parse_failed"), one_line(error));
            } else {
              tab.status = format!(
                "{} · {}{} {} · {:.1}ms",
                t(locale, "run_ok"),
                branch_note,
                rows,
                t(locale, "result_rows"),
                elapsed_ms as f64
              );
            }
          } else if let Some(error) = &tab.run_error {
            tab.status = format!("{}: {}", t(locale, "run_failed"), one_line(error));
          } else if let Some(result) = &tab.result {
            if !result.execution.error.is_empty() {
              tab.status = format!(
                "{}: {}",
                t(locale, "run_failed"),
                one_line(&result.execution.error)
              );
            }
          } else if cancelled > 0 {
            tab.status = format!("{}{}", branch_note, t(locale, "run_cancelled"));
          }
        }
      }

      if let Some((next_run_id, input_path, delimiter, no_headers, commands)) = launch_next {
        let start_line = self.run_branch_start_line(idx, &next_run_id);
        self.log(tasks, idx, LogLevel::Info, start_line, Some(&next_run_id));
        tasks.run_commands(next_run_id, input_path, delimiter, no_headers, commands);
        return;
      }
      if !finalize {
        return;
      }
      self.dock_open = true;
      let (
        history_status,
        history_rows,
        history_summary,
        history_version,
        log_level,
        log_msg,
        started_wall,
      ) = {
        let tab = &self.tabs[idx];
        let failed = tab
          .branches
          .iter()
          .filter(|branch| branch.status == BranchStatus::Failed)
          .count();
        let cancelled = tab
          .branches
          .iter()
          .filter(|branch| branch.status == BranchStatus::Cancelled)
          .count();
        let rows = tab
          .result
          .as_ref()
          .and_then(|result| result.table.as_ref())
          .map(|table| table.total_rows as u64)
          .unwrap_or(0);
        let active_success = tab
          .result
          .as_ref()
          .is_some_and(|result| result.execution.success);
        let mut results: Vec<&RunResult> = Vec::new();
        if tab.branches.is_empty() {
          if let Some(result) = &tab.result {
            results.push(result);
          }
        } else {
          for (index, branch) in tab.branches.iter().enumerate() {
            if index == tab.active_branch {
              if let Some(result) = &tab.result {
                results.push(result);
              }
            } else if let Some(result) = &branch.result {
              results.push(result);
            }
          }
        }
        let summary = OutputSummary::from_results(&results);
        let history_status = if active_success {
          "success"
        } else if cancelled > 0 && failed == 0 {
          "cancelled"
        } else {
          "error"
        };
        let history_rows = summary.rows;
        let active_summary = if active_success {
          format!("{rows} {}", t(locale, "result_rows"))
        } else if let Some(error) = &tab.run_error {
          one_line(error)
        } else if let Some(result) = &tab.result {
          if !result.execution.error.is_empty() {
            one_line(&result.execution.error)
          } else if let Some(error) = &result.parse_error {
            one_line(error)
          } else {
            t(locale, "run_cancelled").to_string()
          }
        } else {
          t(locale, "run_cancelled").to_string()
        };
        let (log_level, log_msg) = if active_success {
          // Main parity (071): no row counts in the completion line - the
          // execution history owns the numbers, the log owns the timeline.
          (
            LogLevel::Success,
            format!("Execution completed at {}", clock_hms()),
          )
        } else if history_status == "cancelled" {
          (LogLevel::Warn, "Execution cancelled by user".to_string())
        } else {
          (LogLevel::Error, active_summary.clone())
        };
        let started_wall = tab
          .branches
          .first()
          .map(|branch| branch.started_wall.clone())
          .unwrap_or_else(now_local_string);
        (
          history_status,
          history_rows,
          summary.to_json(),
          tab.current_version_id.clone(),
          log_level,
          log_msg,
          started_wall,
        )
      };

      {
        let record = HistoryRecord {
          id: None,
          tab_id,
          tab_name,
          pipeline_snapshot_hash: String::new(),
          version_id: history_version,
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
      // Main parity (executeBranch): a successful branch logs its result
      // table as CSV text, before the completion line.
      let output_lines: Vec<String> = if history_status == "success" {
        let mut lines = Vec::new();
        let total = self.tabs[idx].branches.len();
        for position in 0..total {
          let table = if position == self.tabs[idx].active_branch {
            self.tabs[idx]
              .result
              .as_ref()
              .and_then(|result| result.table.as_ref())
          } else {
            self.tabs[idx].branches[position]
              .result
              .as_ref()
              .and_then(|result| result.table.as_ref())
          };
          if let Some(table) = table {
            let text =
              crate::workbench::render::table_to_csv(&table.headers, &table.rows);
            let text = text.trim().to_string();
            if !text.is_empty() {
              lines.push(text);
            }
          }
        }
        lines
      } else {
        Vec::new()
      };
      for output in output_lines {
        self.log(tasks, idx, LogLevel::Success, output, Some(&run_id));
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
        tab.clear_run_result();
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

  /// Load provider/model/base_url from the shared `ai_config` table once.
  pub fn sync_ai_config(&mut self) {
    if self.ai.config_loaded {
      return;
    }
    if let Ok((provider, model, base_url, _name, _models)) =
      easycsv_core::config::load_ai_config()
    {
      self.ai.provider = if provider.trim().is_empty() {
        "deepseek".to_string()
      } else {
        provider
      };
      self.ai.model = model;
      self.ai.base_url = base_url;
    }
    self.ai.config_loaded = true;
  }

  fn next_ai_timestamp(&mut self) -> u64 {
    let now = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|duration| duration.as_millis() as u64)
      .unwrap_or(0);
    let next = now.max(self.ai.last_timestamp.saturating_add(1)).max(1);
    self.ai.last_timestamp = next;
    next
  }

  fn derive_ai_session_title(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let title: String = one_line.chars().take(24).collect();
    title
  }

  /// Concise system prompt: CSV/context facts, xan command index and the
  /// response contract expected by `ai_parse::parse_ai_response`.
  fn ai_system_prompt(&self) -> String {
    let mut prompt = String::new();
    prompt.push_str(
      "你是Easy CSV的AI助手.\n你的职责: 理解用户的自然语言需求,转换为xan命令,以JSON格式返回.需要多步骤时,按正确顺序返回命令数组.\n",
    );
    prompt.push_str(
      "\n## 核心规则(必须遵守)\n\
- 筛选/搜索某列=某值(等于/不等于)必须用search + exact匹配,严禁用filter.即使列是数字也一样.示例: {\"command\":\"search\",\"parameters\":{\"select\":\"idx\",\"exact\":true,\"pattern\":\"1001\"},\"explanation\":\"筛选idx等于1001\"}.filter仅用于数值大小比较(>、<、>=、<=).\n\
- 需求含导出/保存/转换为非CSV格式(如json、xlsx/excel、html、md、txt、jsonl等)时,必须用to命令,format参数指定输出格式.output只负责把CSV写入文件,不转换格式.\n\
- 创建新列时必须使用as指定列名.示例: {\"command\":\"map\",\"parameters\":{\"expression\":\"col(\\\"debit\\\") - col(\\\"credit\\\") as amount\"},\"explanation\":\"计算debit减去credit得到amount列\"}.严禁省略as.\n\
- groupby/agg的expression参数必须包含as子句,例如 sum(col(\"sales\")) as sales.别名写在函数括号外面;中文、空格或特殊字符别名必须用双引号包裹.\n\
- 对多列做同一种聚合时用一条agg命令,多个表达式用英文逗号连接,每个都要有as别名.\n\
- 合并目录下所有CSV用cat命令: mode=rows, union=true, glob填通配符.不要用join、merge或output.\n\
- search 参数: select/-s 列, pattern/-p 模式, exact/-e 精确匹配, regex/-r 正则, ignore-case/-i, invert-match/-v, empty, non-empty.\n\
- 表达式语法: 比较 == != > < >= <=, 逻辑 && || !, 正则 .matches(\"pattern\"), 列引用 col(\"列名\"), split/contains/starts_with/ends_with; 数组下标从0开始.\n",
    );
    prompt.push_str(
      "\n## 响应格式\n返回JSON,必须用数字编号区分每个步骤,每个字段单独一行.必须用```json代码块包裹.\n\
多步骤:\n```json\n1. {\n  \"command\": \"命令1\",\n  \"parameters\": {\"参数1\": \"值1\"},\n  \"explanation\": \"...\"\n}\n2. {\n  \"command\": \"命令2\",\n  \"parameters\": {\"参数1\": \"值1\"},\n  \"explanation\": \"...\"\n}\n```\n\
单步骤:\n```json\n{\n  \"command\": \"命令名\",\n  \"parameters\": {\"参数1\": \"值1\"},\n  \"explanation\": \"...\"\n}\n```\n\
模糊需求:\n```json\n{\"suggestion\":\"建议的提示词\",\"commands\":[编号步骤]}\n```\n\
意图澄清:\n```json\n{\"clarification\":\"澄清问题\",\"clarificationOptions\":[\"选项1\",\"选项2\"]}\n```\n\
非CSV问题可自然语言回答,但优先引导到CSV处理.\n",
    );
    prompt.push_str("\n## 当前状态\n");
    if let Some(tab) = self.tabs.get(self.active) {
      if let Some(file) = &tab.file {
        if !file.data.headers.is_empty() {
          prompt.push_str(&format!("当前CSV表头: {}\n", file.data.headers.join(", ")));
        }
        let steps = tab.flow.step_commands().len();
        if steps > 0 {
          prompt.push_str(&format!("当前管道已有 {steps} 个步骤\n"));
        }
        let name = std::path::Path::new(&file.path)
          .file_name()
          .and_then(|name| name.to_str())
          .unwrap_or(&file.path);
        prompt.push_str(&format!("当前输入文件: {name}\n"));
      } else {
        prompt.push_str("未打开文件\n");
      }
    }
    prompt.push_str("\n## 可用命令(名称: 参数)\n");
    for spec in easycsv_core::commands::all_commands() {
      if !spec.runnable_via_xan() {
        continue;
      }
      let params = spec
        .parameters
        .iter()
        .map(|param| param.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
      if params.is_empty() {
        prompt.push_str(&format!("- {}\n", spec.name));
      } else {
        prompt.push_str(&format!("- {}: {}\n", spec.name, params));
      }
    }
    prompt
  }

  fn ai_session_payload(&self) -> Option<(String, String, String)> {
    let session_id = self.ai.active_session.clone()?;
    let payload: Vec<serde_json::Value> = self
      .ai
      .messages
      .iter()
      .filter(|message| !message.content.is_empty())
      .map(|message| {
        serde_json::json!({
          "role": message.role,
          "content": message.content,
          "timestamp": message.timestamp,
        })
      })
      .collect();
    if payload.is_empty() {
      return None;
    }
    let json = serde_json::to_string(&payload).ok()?;
    Some((session_id, self.ai.session_title.clone(), json))
  }

  /// Build the next AI request from the input box (or an explicit message),
  /// append the user message plus a streaming assistant placeholder, and
  /// return `(request_id, request)`.
  pub fn start_ai_send(
    &mut self,
    direct_message: Option<String>,
  ) -> Option<(u64, easycsv_core::ai::AIRequest)> {
    if self.ai.sending {
      return None;
    }
    let text = direct_message
      .unwrap_or_else(|| self.ai.input.clone())
      .trim()
      .to_string();
    if text.is_empty() {
      return None;
    }
    if self.ai.api_key.trim().is_empty() {
      self.ai.error = Some("Please configure the API Key in the settings first".to_string());
      return None;
    }
    if self.ai.active_session.is_none() {
      let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
      self.ai.active_session = Some(format!(
        "ai_{millis}_{}",
        self.ai.request_id.saturating_add(1)
      ));
      if self.ai.session_title.trim().is_empty() {
        self.ai.session_title = Self::derive_ai_session_title(&text);
      }
    }
    // History is everything before this new user message.
    let previous: Vec<easycsv_core::ai::AIMessage> = self
      .ai
      .messages
      .iter()
      .filter(|message| !message.content.is_empty())
      .rev()
      .take(6)
      .collect::<Vec<_>>()
      .into_iter()
      .rev()
      .map(|message| easycsv_core::ai::AIMessage {
        role: message.role.clone(),
        content: message.content.clone(),
      })
      .collect();
    let user_timestamp = self.next_ai_timestamp();
    self.ai.messages.push(AiChatMessage {
      role: "user".to_string(),
      content: text.clone(),
      timestamp: user_timestamp,
    });
    let assistant_timestamp = self.next_ai_timestamp();
    self.ai.messages.push(AiChatMessage {
      role: "assistant".to_string(),
      content: String::new(),
      timestamp: assistant_timestamp,
    });
    let mut request_messages = vec![easycsv_core::ai::AIMessage {
      role: "system".to_string(),
      content: self.ai_system_prompt(),
    }];
    request_messages.extend(previous);
    request_messages.push(easycsv_core::ai::AIMessage {
      role: "user".to_string(),
      content: text,
    });
    self.ai.request_id += 1;
    let request_id = self.ai.request_id;
    self.ai.input.clear();
    self.ai.error = None;
    self.ai.confirm_delete = false;
    self.ai.clarification = None;
    self.ai.feedback_dialog = None;
    self.ai.sending = true;
    let request = easycsv_core::ai::AIRequest {
      messages: request_messages,
      model: self.ai.model.clone(),
      api_key: self.ai.api_key.clone(),
      provider: self.ai.provider.clone(),
      base_url: if self.ai.base_url.trim().is_empty() {
        None
      } else {
        Some(self.ai.base_url.clone())
      },
      request_id: Some(format!("native-ai-{request_id}")),
    };
    Some((request_id, request))
  }

  pub fn apply_ai_delta(&mut self, request_id: u64, delta: &str) {
    if !self.ai.sending || request_id != self.ai.request_id {
      return;
    }
    if let Some(last) = self.ai.messages.last_mut() {
      if last.role == "assistant" {
        last.content.push_str(delta);
      }
    }
  }

  fn ai_param_value(value: &serde_json::Value) -> String {
    match value {
      serde_json::Value::Bool(true) => "true".to_string(),
      serde_json::Value::Bool(false) | serde_json::Value::Null => String::new(),
      serde_json::Value::String(text) => text.clone(),
      serde_json::Value::Number(number) => number.to_string(),
      other => other.to_string(),
    }
  }

  /// Add parsed AI commands to the active tab's pipeline, applying the
  /// returned parameters onto the catalog defaults.
  fn apply_ai_commands(&mut self, calls: &[crate::ai_parse::AiCommandCall]) -> bool {
    if self.tabs.is_empty() {
      return false;
    }
    let idx = self.active.min(self.tabs.len() - 1);
    let mut added = false;
    for call in calls {
      let Some(spec) = easycsv_core::commands::all_commands()
        .iter()
        .find(|spec| spec.id == call.command || spec.name == call.command)
      else {
        continue;
      };
      let Some(_node_id) = self.tabs[idx].flow.add_command_node(&spec.id) else {
        continue;
      };
      added = true;
      if let Some(node_id) = self.tabs[idx]
        .flow
        .step_order()
        .last()
        .copied()
      {
        for (key, value) in &call.parameters {
          if spec.param(key).is_some() {
            self.tabs[idx].flow.set_command_param(
              node_id,
              key,
              Self::ai_param_value(value),
            );
          }
        }
      }
    }
    if added {
      self.invalidate_result(idx);
    }
    added
  }

  /// Finalize a streamed response, parse command blocks, update the reply and
  /// return a session payload to persist.
  pub fn apply_ai_finished(
    &mut self,
    request_id: u64,
    result: Result<easycsv_core::ai::AIResponse, String>,
  ) -> Option<(String, String, String)> {
    if request_id != self.ai.request_id || !self.ai.sending {
      return None;
    }
    self.ai.sending = false;
    let display = match result {
      Ok(response) => {
        if let Some(usage) = response.usage {
          self.ai.token_total = self.ai.token_total.saturating_add(usage.total_tokens as u64);
        }
        let parsed = crate::ai_parse::parse_ai_response(&response.content);
        let commands_text = parsed
          .commands
          .iter()
          .map(|call| {
            call.explanation.clone().unwrap_or_else(|| {
              if call.parameters.is_empty() {
                call.command.clone()
              } else {
                let params = serde_json::Value::Object(
                  call
                    .parameters
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
                );
                format!("{} {}", call.command, params)
              }
            })
          })
          .collect::<Vec<_>>()
          .join("\n");
        let mut display = String::new();
        if let Some(suggestion) = &parsed.suggestion {
          display.push_str(&format!("💡suggestion: {suggestion}\n\n"));
        }
        if let Some((question, _)) = &parsed.clarification {
          display.push_str(question);
          let original_query = self
            .ai
            .messages
            .iter()
            .rev()
            .find(|message| message.role == "user")
            .map(|message| message.content.clone())
            .unwrap_or_default();
          if let Some((question, options)) = parsed.clarification.clone() {
            self.ai.clarification = Some(AiClarification {
              question,
              options,
              original_query,
            });
          }
        } else if !parsed.content.trim().is_empty() {
          display.push_str(parsed.content.trim());
        } else if !commands_text.is_empty() {
          display.push_str(&commands_text);
        } else if let Some(error) = &response.error {
          display.push_str(error);
        } else {
          display.push_str("Sorry, I didn't understand your request.");
        }
        if !parsed.commands.is_empty() {
          self.apply_ai_commands(&parsed.commands);
        }
        self.ai.error = None;
        display
      }
      Err(error) => {
        self.ai.error = None;
        error
      }
    };
    if let Some(last) = self.ai.messages.last_mut() {
      if last.role == "assistant" {
        last.content = display;
      }
    }
    self.ai_session_payload()
  }

  pub fn apply_ai_sessions(&mut self, result: Result<String, String>) {
    self.ai.sessions_loading = false;
    self.ai.sessions_loaded = true;
    match result {
      Ok(json) => {
        if let Ok(list) = serde_json::from_str::<Vec<AiSessionSummary>>(&json) {
          self.ai.sessions = list;
        }
      }
      Err(error) => {
        self.ai.error = Some(error);
      }
    }
    let should_open_first = self.ai.reload_first_after_sessions
      || (!self.ai.bootstrapped
        && !self.ai.sending
        && self.ai.messages.is_empty()
        && self.ai.active_session.is_none());
    if self.ai.reload_first_after_sessions {
      self.ai.reload_first_after_sessions = false;
    }
    if should_open_first {
      self.ai.bootstrapped = true;
      if let Some(first) = self.ai.sessions.first().cloned() {
        self.ai.active_session = Some(first.id.clone());
        self.ai.session_title = first.title.clone();
        self.ai.pending_load_session = Some(first.id);
        self.ai.messages.clear();
        self.ai.feedback.clear();
        self.ai.feedback_dialog = None;
        self.ai.clarification = None;
        self.ai.token_total = 0;
        self.ai.error = None;
      } else if self.ai.reload_first_after_sessions {
        self.ai.active_session = None;
        self.ai.session_title.clear();
        self.ai.messages.clear();
      }
    } else if let Some(active) = self.ai.active_session.clone() {
      if let Some(summary) = self.ai.sessions.iter().find(|session| session.id == active) {
        if self.ai.session_title.trim().is_empty() {
          self.ai.session_title = summary.title.clone();
        }
      }
    }
  }

  pub fn take_pending_ai_load_session(&mut self) -> Option<String> {
    self.ai.pending_load_session.take()
  }

  pub fn apply_ai_session_loaded(&mut self, session_id: &str, result: Result<String, String>) {
    if self.ai.active_session.as_deref() != Some(session_id) {
      return;
    }
    match result {
      Ok(json) => {
        if let Ok(list) = serde_json::from_str::<Vec<AiChatMessage>>(&json) {
          for message in &list {
            self.ai.last_timestamp = self.ai.last_timestamp.max(message.timestamp);
          }
          self.ai.messages = list;
          self.ai.error = None;
          self.ai.feedback.clear();
          self.ai.feedback_dialog = None;
          self.ai.clarification = None;
          self.ai.token_total = 0;
          self.ai.confirm_delete = false;
          self.ai.scroll_marker = (0, 0);
          self.ai.active_timeline = 0;
          self.ai.timeline_target = None;
        }
      }
      Err(error) => {
        self.ai.error = Some(error);
      }
    }
  }

  pub fn apply_ai_key(&mut self, provider: String, result: Result<String, String>) {
    if provider != self.ai.provider {
      return;
    }
    self.ai.key_loading = false;
    self.ai.key_loaded = true;
    match result {
      Ok(key) => {
        self.ai.api_key = key;
        self.ai.key_error = None;
      }
      Err(error) => {
        self.ai.key_error = Some(error);
      }
    }
  }

  pub fn new_ai_session(&mut self) {
    self.ai.messages.clear();
    self.ai.input.clear();
    self.ai.error = None;
    self.ai.token_total = 0;
    self.ai.active_session = None;
    self.ai.session_title.clear();
    self.ai.confirm_delete = false;
    self.ai.renaming = None;
    self.ai.feedback.clear();
    self.ai.feedback_dialog = None;
    self.ai.feedback_text.clear();
    self.ai.clarification = None;
    self.ai.scroll_marker = (0, 0);
    self.ai.active_timeline = 0;
    self.ai.timeline_target = None;
    self.ai.focus_input = true;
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
      pipeline_snapshot_hash: "abc123".into(),
      version_id: Some("v-2026-12-24-1".into()),
      status: "success".into(),
      duration_ms: 77,
      rows: 16,
      output_summary: r#"{"columns":4,"rows":16,"bytes":512,"preview":["id,name"]}"#.into(),
      started_at: "2026-12-24 20:00:00".into(),
    };
    let value: Value = serde_json::from_str(&record.to_json()).unwrap();
    assert_eq!(value.get("versionId").and_then(Value::as_str), Some("v-2026-12-24-1"));
    let parsed = HistoryRecord::from_json(&value).unwrap();
    assert_eq!(parsed, record);
    let summary = OutputSummary::parse(&record.output_summary).unwrap();
    assert_eq!(summary.rows, 16);
    assert_eq!(summary.columns, 4);
    assert_eq!(summary.preview, vec!["id,name".to_string()]);
    // Legacy free-text summaries are not mistaken for the JSON schema.
    assert!(OutputSummary::parse("16 rows").is_none());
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
  fn branch_selection_swaps_result_without_cloning() {
    let result_with_rows = |rows: u64| RunResult {
      execution: ExecutionResult {
        success: true,
        output: format!("rows={rows}"),
        error: String::new(),
        cancelled: false,
        step_errors: Default::default(),
      },
      table: None,
      parse_error: None,
      elapsed_ms: rows,
    };
    let mut wb = Workbench::new(4);
    wb.tabs[0].branches = vec![
      BranchRun {
        index: 0,
        run_id: "r-b0".into(),
        status: BranchStatus::Done,
        labels: vec!["filter".into()],
        commands: Vec::new(),
        input_path: "x.csv".into(),
        delimiter: ",".into(),
        no_headers: false,
        result: None,
        error: None,
        elapsed_ms: 1,
        started_wall: now_local_string(),
      },
      BranchRun {
        index: 1,
        run_id: "r-b1".into(),
        status: BranchStatus::Done,
        labels: vec!["sort".into()],
        commands: Vec::new(),
        input_path: "x.csv".into(),
        delimiter: ",".into(),
        no_headers: false,
        result: Some(result_with_rows(3)),
        error: None,
        elapsed_ms: 3,
        started_wall: now_local_string(),
      },
    ];
    wb.tabs[0].active_branch = 0;
    wb.tabs[0].result = Some(result_with_rows(2));
    assert_eq!(wb.tabs[0].branch_progress(), (2, 2));
    assert_eq!(wb.tabs[0].current_branch(), None);
    wb.tabs[0].select_branch(1);
    assert_eq!(wb.tabs[0].active_branch, 1);
    assert_eq!(wb.tabs[0].result.as_ref().unwrap().elapsed_ms, 3);
    assert_eq!(wb.tabs[0].branches[0].result.as_ref().unwrap().elapsed_ms, 2);
    assert!(wb.tabs[0].branches[1].result.is_none());
    wb.tabs[0].select_branch(0);
    assert_eq!(wb.tabs[0].active_branch, 0);
    assert_eq!(wb.tabs[0].result.as_ref().unwrap().elapsed_ms, 2);
    assert_eq!(wb.tabs[0].branches[1].result.as_ref().unwrap().elapsed_ms, 3);
    assert!(wb.tabs[0].branches[0].result.is_none());
  }

  #[test]
  fn finishing_last_branch_finalizes_active_result_and_history() {
    let mut tasks = TaskEngine::new();
    let mut wb = Workbench::new(4);
    let tab_id = wb.tabs[0].id.clone();
    wb.tabs[0].run = Some(TabRun {
      run_id: "r-b1".into(),
      phase: RunPhase::Running,
      started_at: Instant::now(),
      started_wall: now_local_string(),
      cancelling: false,
    });
    wb.tabs[0].branches = vec![
      BranchRun {
        index: 0,
        run_id: "r-b0".into(),
        status: BranchStatus::Done,
        labels: vec!["filter".into()],
        commands: Vec::new(),
        input_path: "x.csv".into(),
        delimiter: ",".into(),
        no_headers: false,
        result: None,
        error: None,
        elapsed_ms: 4,
        started_wall: "2026-12-24 20:00:00".into(),
      },
      BranchRun {
        index: 1,
        run_id: "r-b1".into(),
        status: BranchStatus::Running,
        labels: vec!["sort".into()],
        commands: Vec::new(),
        input_path: "x.csv".into(),
        delimiter: ",".into(),
        no_headers: false,
        result: None,
        error: None,
        elapsed_ms: 0,
        started_wall: "2026-12-24 20:00:01".into(),
      },
    ];
    wb.tabs[0].active_branch = 0;
    wb.tabs[0].result = Some(RunResult {
      execution: ExecutionResult {
        success: true,
        output: "a,b\n1,2\n".into(),
        error: String::new(),
        cancelled: false,
        step_errors: Default::default(),
      },
      table: Some(ParsedTable {
        headers: vec!["a".into(), "b".into()],
        rows: vec![vec!["1".into(), "2".into()]],
        truncated: false,
        total_rows: 5,
      }),
      parse_error: None,
      elapsed_ms: 4,
    });
    wb.handle_pipeline_finished(
      &mut tasks,
      Locale::En,
      "r-b1".into(),
      Ok(PipelineOutcome {
        execution: ExecutionResult {
          success: true,
          output: "a,b\n3,4\n".into(),
          error: String::new(),
          cancelled: false,
          step_errors: Default::default(),
        },
        table: Some(ParsedTable {
          headers: vec!["a".into(), "b".into()],
          rows: vec![vec!["3".into(), "4".into()]],
          truncated: false,
          total_rows: 1,
        }),
        parse_error: None,
      }),
      7,
    );
    assert!(wb.tabs[0].run.is_none());
    assert_eq!(wb.tabs[0].branch_progress(), (2, 2));
    assert_eq!(wb.tabs[0].active_branch, 0);
    assert_eq!(wb.tabs[0].result.as_ref().unwrap().elapsed_ms, 4);
    let second = wb.tabs[0].branches[1].result.as_ref().unwrap();
    assert_eq!(second.elapsed_ms, 7);
    assert_eq!(second.table.as_ref().unwrap().total_rows, 1);
    assert!(wb.dock_open);
    assert_eq!(wb.tabs[0].dock_tab, DockTab::Result);
    assert_eq!(
      wb.tabs[0].status,
      "Run finished · Branch 2/2 · 5 result rows · 7.0ms"
    );
    let record = wb.history.first().expect("history record");
    assert_eq!(record.tab_id, tab_id);
    assert_eq!(record.status, "success");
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
      tags: vec!["release".into()],
      parent_id: Some("v-0".into()),
    }];
    let json = serialize_versions(&entries);
    let parsed = parse_versions(&json).expect("versions parse");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "baseline");
    assert_eq!(parsed[0].steps, 2);
    assert_eq!(parsed[0].tags, vec!["release".to_string()]);
    assert_eq!(parsed[0].parent_id.as_deref(), Some("v-0"));
    assert!(parsed[0].graph.is_object());
    assert!(parse_versions("not json").is_err());
    assert!(parse_versions("{}").is_err());
  }
}
