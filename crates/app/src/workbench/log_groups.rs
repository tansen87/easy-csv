//! Run grouping for the log drawer (main `logGroups.ts` parity, design 071).
//!
//! One execution run = one group (`run:<id>`); lines without a run fall back
//! to a per-tab group so nothing is lost. Groups render oldest-first like a
//! terminal; the status dot shows the worst severity in the group.

use std::collections::HashMap;

use super::{LogEntry, LogLevel};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GroupStatus {
  Info,
  Success,
  Warning,
  Error,
}

/// A run (or tab-fallback) group: header facts + borrowed entries.
pub struct LogRunGroup<'a> {
  /// `run:<id>` / `tab:<name>` — also the collapse key.
  pub key: String,
  /// Tab display label for the header.
  pub label: String,
  pub run_id: Option<String>,
  /// True when the group came from a run (eligible for 重跑).
  pub is_run: bool,
  pub entries: Vec<&'a LogEntry>,
  /// Day number (UTC+8) of the first line, for day separators.
  pub day: i64,
  /// `last - first` for run groups (0 otherwise).
  pub duration_ms: u64,
  pub info_count: usize,
  pub success_count: usize,
  pub warn_count: usize,
  pub error_count: usize,
  pub status: GroupStatus,
}

fn level_rank(level: LogLevel) -> u8 {
  match level {
    LogLevel::Error => 3,
    LogLevel::Warn => 2,
    LogLevel::Success => 1,
    LogLevel::Info => 0,
  }
}

fn status_rank(status: GroupStatus) -> u8 {
  match status {
    GroupStatus::Error => 3,
    GroupStatus::Warning => 2,
    GroupStatus::Success => 1,
    GroupStatus::Info => 0,
  }
}

fn status_of(level: LogLevel) -> GroupStatus {
  match level {
    LogLevel::Error => GroupStatus::Error,
    LogLevel::Warn => GroupStatus::Warning,
    LogLevel::Success => GroupStatus::Success,
    LogLevel::Info => GroupStatus::Info,
  }
}

/// Build groups from the already-filtered entries, oldest-first. The caller
/// applies level/scope/search filtering; grouping itself sees only survivors.
pub fn build_log_groups<'a>(entries: &[&'a LogEntry]) -> Vec<LogRunGroup<'a>> {
  let mut groups: Vec<LogRunGroup<'a>> = Vec::new();
  let mut index_of: HashMap<String, usize> = HashMap::new();
  for entry in entries {
    let key = match &entry.run_id {
      Some(run_id) => format!("run:{run_id}"),
      None => format!("tab:{}", entry.tab_name),
    };
    let position = match index_of.get(&key) {
      Some(&position) => position,
      None => {
        index_of.insert(key.clone(), groups.len());
        groups.push(LogRunGroup {
          key,
          label: entry.tab_name.clone(),
          run_id: entry.run_id.clone(),
          is_run: entry.run_id.is_some(),
          entries: Vec::new(),
          day: entry.day,
          duration_ms: 0,
          info_count: 0,
          success_count: 0,
          warn_count: 0,
          error_count: 0,
          status: GroupStatus::Info,
        });
        groups.len() - 1
      }
    };
    let group = &mut groups[position];
    group.entries.push(entry);
    match entry.level {
      LogLevel::Info => group.info_count += 1,
      LogLevel::Success => group.success_count += 1,
      LogLevel::Warn => group.warn_count += 1,
      LogLevel::Error => group.error_count += 1,
    }
    if level_rank(entry.level) > status_rank(group.status) {
      group.status = status_of(entry.level);
    }
  }
  for group in &mut groups {
    if group.is_run {
      let first = group.entries.first().map(|entry| entry.at_ms).unwrap_or(0);
      let last = group.entries.last().map(|entry| entry.at_ms).unwrap_or(0);
      group.duration_ms = last.saturating_sub(first);
    }
  }
  groups.sort_by_key(|group| {
    group
      .entries
      .first()
      .map(|entry| entry.at_ms)
      .unwrap_or(0)
  });
  groups
}
