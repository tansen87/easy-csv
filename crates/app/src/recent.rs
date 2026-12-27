//! Recently opened files for the native empty state, stored in the same
//! `data/recent-files.json` file as the Tauri shell (`{ path, name, openedAt }`).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub const MAX_RECENT_FILES: usize = 10;
pub const MAX_VISIBLE_RECENT: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentFile {
  pub path: String,
  pub name: String,
  pub opened_at: String,
}

fn store_path() -> PathBuf {
  easycsv_core::config::get_resources_dir()
    .join("data")
    .join("recent-files.json")
}

fn file_name_of(path: &str) -> String {
  Path::new(path)
    .file_name()
    .and_then(|name| name.to_str())
    .filter(|name| !name.is_empty())
    .unwrap_or(path)
    .to_string()
}

/// Read the stored list; malformed entries/files yield an empty list.
pub fn load() -> Vec<RecentFile> {
  let Ok(text) = std::fs::read_to_string(store_path()) else {
    return Vec::new();
  };
  parse(&text)
}

pub fn parse(text: &str) -> Vec<RecentFile> {
  let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) else {
    return Vec::new();
  };
  let mut files: Vec<RecentFile> = Vec::new();
  for item in items {
    let Some(path) = item
      .get("path")
      .and_then(|value| value.as_str())
      .filter(|path| !path.trim().is_empty())
    else {
      continue;
    };
    if files.iter().any(|entry| entry.path == path) {
      continue;
    }
    let name = item
      .get("name")
      .and_then(|value| value.as_str())
      .filter(|name| !name.trim().is_empty())
      .map(|name| name.to_string())
      .unwrap_or_else(|| file_name_of(path));
    let opened_at = item
      .get("openedAt")
      .or_else(|| item.get("opened_at"))
      .and_then(|value| value.as_str())
      .unwrap_or("")
      .to_string();
    files.push(RecentFile {
      path: path.to_string(),
      name,
      opened_at,
    });
  }
  files.truncate(MAX_RECENT_FILES);
  files
}

pub fn serialize(files: &[RecentFile]) -> String {
  let array: Vec<Value> = files
    .iter()
    .map(|file| {
      json!({
        "path": file.path,
        "name": file.name,
        "openedAt": file.opened_at,
      })
    })
    .collect();
  serde_json::to_string_pretty(&Value::Array(array)).unwrap_or_else(|_| "[]".to_string())
}

pub fn save(files: &[RecentFile]) {
  let path = store_path();
  if let Some(parent) = path.parent() {
    let _ = std::fs::create_dir_all(parent);
  }
  let _ = std::fs::write(path, serialize(files));
}

/// Move `path` to the front (deduplicated), cap at 10 and persist. Returns the
/// updated list so the caller can replace its cached copy.
pub fn remember(files: &mut Vec<RecentFile>, path: &str) -> Vec<RecentFile> {
  let path = path.trim();
  if path.is_empty() {
    return files.clone();
  }
  files.retain(|entry| !entry.path.eq_ignore_ascii_case(path));
  files.insert(
    0,
    RecentFile {
      path: path.to_string(),
      name: file_name_of(path),
      opened_at: crate::workbench::now_local_string(),
    },
  );
  files.truncate(MAX_RECENT_FILES);
  save(files);
  files.clone()
}

/// Remove a missing file from the list and persist.
pub fn remove(files: &mut Vec<RecentFile>, path: &str) {
  files.retain(|entry| !entry.path.eq_ignore_ascii_case(path));
  save(files);
}

/// Compact timestamp for the empty-state row (`MM-DD HH:MM` when parseable).
pub fn short_time(opened_at: &str) -> String {
  let trimmed = opened_at.trim();
  if trimmed.is_empty() {
    return String::new();
  }
  // Accept "YYYY-MM-DD HH:MM:SS", "YYYY-MM-DDTHH:MM..." and "/" separators.
  let normalized = trimmed.replace('/', "-").replace('T', " ");
  let mut parts = normalized.split_whitespace();
  let date = parts.next().unwrap_or("");
  let time = parts.next().unwrap_or("");
  let date_short = if date.len() >= 10 {
    let month_day = &date[5..10];
    month_day
  } else {
    date
  };
  let time_short = if time.len() >= 5 { &time[..5] } else { time };
  if date_short.is_empty() {
    trimmed.to_string()
  } else if time_short.is_empty() {
    date_short.to_string()
  } else {
    format!("{date_short} {time_short}")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parse_tolerates_missing_fields_and_dedupes() {
    let files = parse(
      r#"[
        {"path":"C:/a/b.csv","name":"b.csv","openedAt":"2026-12-27 11:51:07"},
        {"path":"C:/a/b.csv","name":"dup.csv"},
        {"path":"C:/a/c.csv"},
        {"name":"missing-path.csv"}
      ]"#,
    );
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].name, "b.csv");
    assert_eq!(files[1].name, "c.csv");
  }

  #[test]
  fn serialize_round_trips_and_short_time_formats() {
    let files = vec![RecentFile {
      path: "C:/a/b.csv".into(),
      name: "b.csv".into(),
      opened_at: "2026-12-27 09:05:01".into(),
    }];
    let text = serialize(&files);
    assert!(text.contains("\"openedAt\""));
    assert_eq!(parse(&text), files);
    assert_eq!(short_time("2026-12-27 09:05:01"), "12-27 09:05");
    assert_eq!(short_time("2026-12-27T09:05:01"), "12-27 09:05");
    assert_eq!(short_time(""), "");
  }
}