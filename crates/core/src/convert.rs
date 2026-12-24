//! File format conversion (design 093): batch `xan from` / `xan to`.
//!
//! One command does the whole batch: per-file conversion with progress events,
//! a cancel flag, atomic output replacement and per-file error isolation.
//! - csv → other:      `xan to <format>`
//! - other → csv:      `xan from`
//! - other → other:    `xan from` → temp CSV → `xan to`
//! - same format:      skipped

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use crate::events::{CoreEvent, EventSink};

use crate::csv::resolve_read_delimiter;
use crate::tabular::run_capture;
use crate::xan::find_xan_executable;

pub const CONVERT_PROGRESS_EVENT: &str = "convert-progress";

const XAN_MISSING: &str =
  "xan is not installed. Open the plugins tab to install it, then try again.";

/// Formats `xan from` understands (csv is pass-through, never passed to `from`).
const SOURCE_FORMATS: &[&str] = &[
  "csv", "xlsx", "xls", "xlsb", "ods", "json", "jsonl", "ndjson", "toml", "txt", "npy", "tar",
  "md", "raw",
];

/// Formats `xan to` can emit (csv is produced by `from`, never by `to`).
const TARGET_FORMATS: &[&str] = &[
  "csv", "xlsx", "json", "jsonl", "ndjson", "md", "html", "latex", "txt", "npy",
];

// --- cancellation registry ----------------------------------------------------

static CONVERT_FLAGS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();

fn convert_flags() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
  CONVERT_FLAGS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn register_convert_run(run_id: &str) -> Arc<AtomicBool> {
  let flag = Arc::new(AtomicBool::new(false));
  convert_flags()
    .lock()
    .unwrap()
    .insert(run_id.to_string(), Arc::clone(&flag));
  flag
}

fn unregister_convert_run(run_id: &str) {
  convert_flags().lock().unwrap().remove(run_id);
}

struct ConvertRunGuard(String);

impl Drop for ConvertRunGuard {
  fn drop(&mut self) {
    unregister_convert_run(&self.0);
  }
}

/// Cancel exactly one running batch conversion. Unknown ids are a no-op.
pub fn cancel_convert(run_id: String) {
  if let Some(flag) = convert_flags().lock().unwrap().get(&run_id) {
    flag.store(true, Ordering::SeqCst);
  }
}

// --- payload types ------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct ConvertSourceFile {
  pub path: String,
  pub name: String,
  /// Inferred format, or `None` when the extension is not a known source.
  pub format: Option<String>,
  pub supported: bool,
}

#[derive(Debug, Serialize)]
pub struct ConvertScanResult {
  pub files: Vec<ConvertSourceFile>,
  pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConvertToOptions {
  #[serde(default)]
  pub sample_size: Option<i64>,
  #[serde(default)]
  pub nulls: bool,
  #[serde(default)]
  pub omit: bool,
  #[serde(default)]
  pub strings: Option<String>,
  #[serde(default)]
  pub dtype: Option<String>,
  #[serde(default)]
  pub select: Option<String>,
  #[serde(default)]
  pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
  pub files: Vec<String>,
  /// `None` / `"auto"` = infer per file from its extension.
  #[serde(default)]
  pub source_format: Option<String>,
  pub target_format: String,
  /// `None` = write next to each source file.
  #[serde(default)]
  pub out_dir: Option<String>,
  /// `None` / empty = detect each CSV source's delimiter.
  #[serde(default)]
  pub delimiter: Option<String>,
  #[serde(default)]
  pub to_options: ConvertToOptions,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConvertFileResult {
  pub path: String,
  pub name: String,
  /// `"done"` | `"failed"` | `"skipped"` (same format).
  pub status: String,
  pub output_path: Option<String>,
  pub error: Option<String>,
  pub elapsed_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct ConvertSummary {
  pub results: Vec<ConvertFileResult>,
  pub success: usize,
  pub failed: usize,
  pub skipped: usize,
  pub cancelled: bool,
  pub total: usize,
  pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertProgressEvent {
  pub run_id: String,
  /// 1-based position in the batch.
  pub index: usize,
  pub total: usize,
  pub path: String,
  pub name: String,
  /// `"started"` | `"done"` | `"failed"` | `"skipped"`
  pub status: String,
  pub output_path: Option<String>,
  pub error: Option<String>,
  pub elapsed_ms: Option<u64>,
}

// --- pure helpers (unit-testable without xan) -------------------------------

/// Lowercase, strip a leading dot and fold aliases onto the canonical name.
pub(crate) fn normalize_format(value: &str) -> String {
  match value.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
    "markdown" => "md".to_string(),
    "tex" => "latex".to_string(),
    "numpy" => "npy".to_string(),
    "json-lines" | "jsonlines" => "jsonl".to_string(),
    other => other.to_string(),
  }
}

/// Extension → xan format. Unknown extensions return `None`.
pub(crate) fn infer_format(path: &Path) -> Option<String> {
  let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
  let format = match ext.as_str() {
    "csv" => "csv",
    "xlsx" => "xlsx",
    "xls" => "xls",
    "xlsb" => "xlsb",
    "ods" => "ods",
    "json" => "json",
    "jsonl" => "jsonl",
    "ndjson" => "ndjson",
    "toml" => "toml",
    "txt" => "txt",
    "npy" => "npy",
    "tar" => "tar",
    "md" | "markdown" => "md",
    "raw" => "raw",
    _ => return None,
  };
  Some(format.to_string())
}

pub(crate) fn is_supported_source(format: &str) -> bool {
  SOURCE_FORMATS.contains(&format)
}

pub(crate) fn is_supported_target(format: &str) -> bool {
  TARGET_FORMATS.contains(&format)
}

/// File extension written for a target format.
pub(crate) fn target_extension(format: &str) -> &str {
  match format {
    "latex" => "tex",
    "md" => "md",
    "jsonl" => "jsonl",
    "ndjson" => "ndjson",
    other => other,
  }
}

/// `{stem}.{ext}` next to the input, or inside `out_dir` when one is given.
pub(crate) fn output_path_for(
  input: &Path,
  target_format: &str,
  out_dir: Option<&str>,
) -> PathBuf {
  let ext = target_extension(target_format);
  let stem = input
    .file_stem()
    .map(|s| s.to_string_lossy().into_owned())
    .unwrap_or_else(|| "output".to_string());
  let file_name = format!("{stem}.{ext}");
  match out_dir.map(str::trim).filter(|dir| !dir.is_empty()) {
    Some(dir) => Path::new(dir).join(file_name),
    None => input.with_file_name(file_name),
  }
}

/// `xan from` arguments: read `input` as `source_format`, write CSV to `output`.
pub(crate) fn build_from_args(source_format: &str, input: &Path, output: &Path) -> Vec<String> {
  vec![
    "from".to_string(),
    "--format".to_string(),
    source_format.to_string(),
    input.to_string_lossy().into_owned(),
    "-o".to_string(),
    output.to_string_lossy().into_owned(),
  ]
}

/// `xan to` arguments: read CSV `input` (with `delimiter`) and write `target_format`.
pub(crate) fn build_to_args(
  target_format: &str,
  input: &Path,
  output: &Path,
  delimiter: Option<char>,
  to_options: &ConvertToOptions,
) -> Vec<String> {
  let mut args = vec![
    "to".to_string(),
    target_format.to_string(),
    input.to_string_lossy().into_owned(),
    "-o".to_string(),
    output.to_string_lossy().into_owned(),
  ];
  if let Some(delimiter) = delimiter {
    args.push("-d".to_string());
    args.push(delimiter.to_string());
  }
  if let Some(sample_size) = to_options.sample_size {
    args.push("--sample-size".to_string());
    args.push(sample_size.to_string());
  }
  if to_options.nulls {
    args.push("--nulls".to_string());
  }
  if to_options.omit {
    args.push("--omit".to_string());
  }
  let trimmed = |value: &Option<String>| {
    value
      .as_deref()
      .map(str::trim)
      .filter(|text| !text.is_empty())
      .map(str::to_string)
  };
  if let Some(strings) = trimmed(&to_options.strings) {
    args.push("--strings".to_string());
    args.push(strings);
  }
  if let Some(dtype) = trimmed(&to_options.dtype) {
    args.push("--dtype".to_string());
    args.push(dtype);
  }
  if let Some(select) = trimmed(&to_options.select) {
    args.push("--select".to_string());
    args.push(select);
  }
  if let Some(limit) = to_options.limit {
    args.push("--limit".to_string());
    args.push(limit.to_string());
  }
  args
}

/// Display name of a path: its final component, falling back to the whole path.
pub(crate) fn file_name_of(path: &Path) -> String {
  path
    .file_name()
    .map(|s| s.to_string_lossy().into_owned())
    .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn canonical_key(path: &Path) -> String {
  fs::canonicalize(path)
    .map(|p| p.to_string_lossy().to_lowercase())
    .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/").to_lowercase())
}

// --- source scanning ----------------------------------------------------------

fn scan_sync(roots: &[String], recursive: bool) -> ConvertScanResult {
  let mut found: Vec<PathBuf> = Vec::new();
  let mut warnings: Vec<String> = Vec::new();
  let mut seen: HashSet<String> = HashSet::new();
  let mut stack: Vec<PathBuf> = roots
    .iter()
    .map(|root| root.trim())
    .filter(|root| !root.is_empty())
    .map(PathBuf::from)
    .collect();

  while let Some(current) = stack.pop() {
    let meta = match fs::metadata(&current) {
      Ok(meta) => meta,
      Err(error) => {
        warnings.push(format!("Cannot access {}: {}", current.display(), error));
        continue;
      }
    };
    if meta.is_file() {
      if seen.insert(canonical_key(&current)) {
        found.push(current);
      }
      continue;
    }
    if !meta.is_dir() {
      continue;
    }
    let entries = match fs::read_dir(&current) {
      Ok(entries) => entries,
      Err(error) => {
        warnings.push(format!("Cannot read directory {}: {}", current.display(), error));
        continue;
      }
    };
    let mut files: Vec<PathBuf> = Vec::new();
    let mut subdirs: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
      let file_type = match entry.file_type() {
        Ok(file_type) => file_type,
        Err(_) => continue,
      };
      if file_type.is_dir() {
        if file_type.is_symlink() {
          warnings.push(format!(
            "Skipped symlinked directory {}",
            entry.path().display()
          ));
          continue;
        }
        if recursive {
          subdirs.push(entry.path());
        }
        continue;
      }
      if file_type.is_symlink() {
        continue;
      }
      files.push(entry.path());
    }
    files.sort();
    for file in files {
      if seen.insert(canonical_key(&file)) {
        found.push(file);
      }
    }
    for dir in subdirs {
      stack.push(dir);
    }
  }

  found.sort_by_key(|path| path.to_string_lossy().to_lowercase());
  let files = found
    .into_iter()
    .map(|path| {
      let format = infer_format(&path);
      let supported = format
        .as_deref()
        .map(is_supported_source)
        .unwrap_or(false);
      ConvertSourceFile {
        name: file_name_of(&path),
        path: path.to_string_lossy().into_owned(),
        format,
        supported,
      }
    })
    .collect();
  ConvertScanResult { files, warnings }
}

/// List files that would be converted. Never converts anything.
pub async fn scan_convert_sources(
  roots: Vec<String>,
  recursive: bool,
) -> Result<ConvertScanResult, String> {
  tokio::task::spawn_blocking(move || scan_sync(&roots, recursive))
    .await
    .map_err(|error| format!("Task join error: {error}"))
}

// --- conversion ---------------------------------------------------------------

fn xan_executable() -> Result<PathBuf, String> {
  find_xan_executable()
    .map(PathBuf::from)
    .ok_or_else(|| XAN_MISSING.to_string())
}

fn xan_error(stderr: &[u8]) -> String {
  let text = String::from_utf8_lossy(stderr)
    .lines()
    .map(|line| line.trim())
    .filter(|line| !line.is_empty())
    .collect::<Vec<_>>()
    .join("; ");
  if text.is_empty() {
    "xan exited with an error (no stderr output)".to_string()
  } else {
    text
  }
}

fn xan_run(exe: &Path, args: &[String]) -> Result<(), String> {
  let output = run_capture(exe, args, "xan")?;
  if output.status.success() {
    Ok(())
  } else {
    Err(xan_error(&output.stderr))
  }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_temp_path(dir: &Path, label: &str) -> PathBuf {
  let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
  dir.join(format!(
    ".easycsv-{label}-{}-{counter}.part",
    std::process::id()
  ))
}

/// Deletes a temporary file when it goes out of scope (success or failure).
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.0);
  }
}

fn delimiter_for_csv_source(
  input: &Path,
  forced_delimiter: Option<&str>,
  fallback_delimiter: Option<&str>,
) -> Result<char, String> {
  if let Some(text) = forced_delimiter.map(str::trim).filter(|t| !t.is_empty()) {
    return text
      .chars()
      .next()
      .ok_or_else(|| "Delimiter must be a single character".to_string());
  }
  let input_text = input.to_string_lossy();
  let (byte, _, _) = resolve_read_delimiter(&input_text, None, fallback_delimiter)?;
  Ok(byte as char)
}

/// Convert one file. Output is written to a temporary sibling first and renamed
/// into place, replacing an existing file with the same name (design 093).
#[allow(clippy::too_many_arguments)]
fn convert_one(
  exe: &Path,
  input: &Path,
  source_format: &str,
  target_format: &str,
  out_dir: Option<&str>,
  forced_delimiter: Option<&str>,
  fallback_delimiter: Option<&str>,
  to_options: &ConvertToOptions,
) -> Result<PathBuf, String> {
  let output = output_path_for(input, target_format, out_dir);
  if output == input {
    return Err("Refusing to overwrite the source file".to_string());
  }
  let parent = output
    .parent()
    .filter(|dir| !dir.as_os_str().is_empty())
    .map(Path::to_path_buf)
    .unwrap_or_else(|| PathBuf::from("."));
  fs::create_dir_all(&parent)
    .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;

  let temp_output = unique_temp_path(&parent, "convert-out");
  let _temp_output_guard = RemoveOnDrop(temp_output.clone());

  let source_is_csv = source_format == "csv";
  let target_is_csv = target_format == "csv";

  if !source_is_csv && target_is_csv {
    // other → CSV: `xan from`
    let args = build_from_args(source_format, input, &temp_output);
    xan_run(exe, &args)?;
  } else if source_is_csv && !target_is_csv {
    // CSV → other: `xan to`
    let delimiter = delimiter_for_csv_source(input, forced_delimiter, fallback_delimiter)?;
    let args = build_to_args(
      target_format,
      input,
      &temp_output,
      Some(delimiter),
      to_options,
    );
    xan_run(exe, &args)?;
  } else if !source_is_csv && !target_is_csv {
    // other → other: `xan from` → temp CSV → `xan to`
    let temp_csv = unique_temp_path(&std::env::temp_dir(), "convert-mid");
    let _temp_csv_guard = RemoveOnDrop(temp_csv.clone());
    xan_run(exe, &build_from_args(source_format, input, &temp_csv))?;
    let args = build_to_args(target_format, &temp_csv, &temp_output, Some(','), to_options);
    xan_run(exe, &args)?;
  } else {
    return Err("Source and target are both CSV".to_string());
  }

  // Overwrite policy (design 093): replace an existing destination. On Windows
  // `rename` refuses to replace, so remove first.
  if output.exists() {
    fs::remove_file(&output)
      .map_err(|error| format!("Failed to replace {}: {error}", output.display()))?;
  }
  fs::rename(&temp_output, &output)
    .map_err(|error| format!("Failed to write {}: {error}", output.display()))?;
  Ok(output)
}

fn convert_batch<F: FnMut(ConvertProgressEvent)>(
  run_id: &str,
  request: &ConvertRequest,
  exe: &Path,
  cancel: &Arc<AtomicBool>,
  mut on_progress: F,
) -> ConvertSummary {
  let started = Instant::now();
  let target = normalize_format(&request.target_format);
  let forced_source = request
    .source_format
    .as_deref()
    .map(normalize_format)
    .filter(|format| !format.is_empty() && format != "auto");
  let fallback_delimiter = crate::config::load_config()
    .ok()
    .and_then(|config| config.default_delimiter);
  let total = request.files.len();

  let mut results: Vec<ConvertFileResult> = Vec::new();
  let mut success = 0usize;
  let mut failed = 0usize;
  let mut skipped = 0usize;
  let mut cancelled = false;

  for (position, raw_path) in request.files.iter().enumerate() {
    if cancel.load(Ordering::SeqCst) {
      cancelled = true;
      break;
    }
    let input = PathBuf::from(raw_path);
    let name = file_name_of(&input);
    on_progress(ConvertProgressEvent {
      run_id: run_id.to_string(),
      index: position + 1,
      total,
      path: raw_path.clone(),
      name: name.clone(),
      status: "started".to_string(),
      output_path: None,
      error: None,
      elapsed_ms: None,
    });

    let file_started = Instant::now();
    let source = forced_source
      .clone()
      .or_else(|| infer_format(&input));
    let result = match source {
      None => ConvertFileResult {
        path: raw_path.clone(),
        name,
        status: "failed".to_string(),
        output_path: None,
        error: Some(
          "Cannot determine the file format. Rename the file with a known extension."
            .to_string(),
        ),
        elapsed_ms: file_started.elapsed().as_millis() as u64,
      },
      Some(_) if !input.is_file() => ConvertFileResult {
        path: raw_path.clone(),
        name,
        status: "failed".to_string(),
        output_path: None,
        error: Some(format!("File not found: {}", input.display())),
        elapsed_ms: file_started.elapsed().as_millis() as u64,
      },
      Some(format) if format == target => ConvertFileResult {
        path: raw_path.clone(),
        name,
        status: "skipped".to_string(),
        output_path: None,
        error: None,
        elapsed_ms: 0,
      },
      Some(format) if !is_supported_source(&format) => ConvertFileResult {
        path: raw_path.clone(),
        name,
        status: "failed".to_string(),
        output_path: None,
        error: Some(format!("Unsupported source format: {format}")),
        elapsed_ms: file_started.elapsed().as_millis() as u64,
      },
      Some(format) => {
        match convert_one(
          exe,
          &input,
          &format,
          &target,
          request.out_dir.as_deref(),
          request.delimiter.as_deref(),
          fallback_delimiter.as_deref(),
          &request.to_options,
        ) {
          Ok(output) => ConvertFileResult {
            path: raw_path.clone(),
            name,
            status: "done".to_string(),
            output_path: Some(output.to_string_lossy().into_owned()),
            error: None,
            elapsed_ms: file_started.elapsed().as_millis() as u64,
          },
          Err(error) => ConvertFileResult {
            path: raw_path.clone(),
            name,
            status: "failed".to_string(),
            output_path: None,
            error: Some(error),
            elapsed_ms: file_started.elapsed().as_millis() as u64,
          },
        }
      }
    };

    match result.status.as_str() {
      "done" => success += 1,
      "skipped" => skipped += 1,
      _ => failed += 1,
    }
    on_progress(ConvertProgressEvent {
      run_id: run_id.to_string(),
      index: position + 1,
      total,
      path: result.path.clone(),
      name: result.name.clone(),
      status: result.status.clone(),
      output_path: result.output_path.clone(),
      error: result.error.clone(),
      elapsed_ms: Some(result.elapsed_ms),
    });
    results.push(result);
  }

  ConvertSummary {
    results,
    success,
    failed,
    skipped,
    cancelled,
    total,
    elapsed_ms: started.elapsed().as_millis() as u64,
  }
}

/// Convert a batch of files with `xan from` / `xan to`. Emits
/// `convert-progress` per file; individual failures never abort the batch.
pub async fn convert_files(
  sink: Arc<dyn EventSink>,
  request: ConvertRequest,
  run_id: String,
) -> Result<ConvertSummary, String> {
  let target = normalize_format(&request.target_format);
  if !is_supported_target(&target) {
    return Err(format!(
      "Unsupported target format: {}",
      request.target_format
    ));
  }
  if let Some(source) = request.source_format.as_deref() {
    let source = normalize_format(source);
    if !source.is_empty() && source != "auto" && !is_supported_source(&source) {
      return Err(format!("Unsupported source format: {source}"));
    }
  }
  if request.files.is_empty() {
    return Ok(ConvertSummary {
      results: Vec::new(),
      success: 0,
      failed: 0,
      skipped: 0,
      cancelled: false,
      total: 0,
      elapsed_ms: 0,
    });
  }

  let exe = xan_executable()?;
  let cancel = register_convert_run(&run_id);
  let _guard = ConvertRunGuard(run_id.clone());
  let request = ConvertRequest {
    target_format: target,
    ..request
  };
  let run_id_for_task = run_id.clone();
  tokio::task::spawn_blocking(move || {
    convert_batch(&run_id_for_task, &request, &exe, &cancel, |event| {
      sink.emit(CoreEvent::ConvertProgress(
        serde_json::to_value(event).unwrap_or(serde_json::Value::Null),
      ));
    })
  })
  .await
  .map_err(|error| format!("Task join error: {error}"))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
      "easycsv-convert-test-{label}-{}-{}",
      std::process::id(),
      TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
  }

  #[test]
  fn infers_formats_from_extensions() {
    assert_eq!(infer_format(Path::new("/a/b.csv")), Some("csv".into()));
    assert_eq!(infer_format(Path::new("/a/b.XLSX")), Some("xlsx".into()));
    assert_eq!(infer_format(Path::new("/a/b.jsonl")), Some("jsonl".into()));
    assert_eq!(infer_format(Path::new("/a/b.ndjson")), Some("ndjson".into()));
    assert_eq!(infer_format(Path::new("/a/b.markdown")), Some("md".into()));
    assert_eq!(infer_format(Path::new("/a/b.toml")), Some("toml".into()));
    assert_eq!(infer_format(Path::new("/a/b.png")), None);
    assert_eq!(infer_format(Path::new("/a/b")), None);
  }

  #[test]
  fn normalizes_aliases_and_target_extensions() {
    assert_eq!(normalize_format("Markdown"), "md");
    assert_eq!(normalize_format(".tex"), "latex");
    assert_eq!(normalize_format("numpy"), "npy");
    assert_eq!(normalize_format("auto"), "auto");
    assert_eq!(target_extension("latex"), "tex");
    assert_eq!(target_extension("xlsx"), "xlsx");
    assert_eq!(target_extension("jsonl"), "jsonl");
  }

  #[test]
  fn output_defaults_to_source_directory_and_honours_out_dir() {
    let input = Path::new("/data/reports/annual.json");
    assert_eq!(
      output_path_for(input, "xlsx", None),
      PathBuf::from("/data/reports/annual.xlsx")
    );
    assert_eq!(
      output_path_for(input, "latex", Some("/out")),
      PathBuf::from("/out/annual.tex")
    );
    assert_eq!(
      output_path_for(input, "csv", Some("  ")),
      PathBuf::from("/data/reports/annual.csv")
    );
  }

  #[test]
  fn builds_from_args() {
    let args = build_from_args("xlsx", Path::new("/in/a.xlsx"), Path::new("/out/a.csv"));
    assert_eq!(
      args,
      vec![
        "from",
        "--format",
        "xlsx",
        "/in/a.xlsx",
        "-o",
        "/out/a.csv"
      ]
    );
  }

  #[test]
  fn builds_to_args_with_delimiter_and_options() {
    let options = ConvertToOptions {
      sample_size: Some(100),
      nulls: true,
      omit: false,
      strings: Some("code".into()),
      dtype: Some("f32".into()),
      select: Some("amount".into()),
      limit: Some(50),
    };
    let args = build_to_args(
      "json",
      Path::new("/in/a.csv"),
      Path::new("/out/a.json"),
      Some(';'),
      &options,
    );
    assert_eq!(
      args,
      vec![
        "to",
        "json",
        "/in/a.csv",
        "-o",
        "/out/a.json",
        "-d",
        ";",
        "--sample-size",
        "100",
        "--nulls",
        "--strings",
        "code",
        "--dtype",
        "f32",
        "--select",
        "amount",
        "--limit",
        "50"
      ]
    );
  }

  #[test]
  fn scan_lists_files_recursively_and_marks_unsupported() {
    let dir = temp_dir("scan");
    fs::create_dir_all(dir.join("in/sub")).unwrap();
    fs::write(dir.join("in/a.xlsx"), b"x").unwrap();
    fs::write(dir.join("in/b.csv"), b"x").unwrap();
    fs::write(dir.join("in/pic.png"), b"x").unwrap();
    fs::write(dir.join("in/sub/c.json"), b"{}").unwrap();
    let root = dir.join("in").to_string_lossy().into_owned();

    let top = scan_sync(std::slice::from_ref(&root), false);
    let names: Vec<_> = top.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["a.xlsx", "b.csv", "pic.png"]);
    let png = top.files.iter().find(|f| f.name == "pic.png").unwrap();
    assert!(!png.supported);
    assert_eq!(png.format, None);
    let xlsx = top.files.iter().find(|f| f.name == "a.xlsx").unwrap();
    assert!(xlsx.supported);
    assert_eq!(xlsx.format.as_deref(), Some("xlsx"));

    let all = scan_sync(std::slice::from_ref(&root), true);
    let all_names: Vec<_> = all.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(all_names, vec!["a.xlsx", "b.csv", "pic.png", "c.json"]);
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn batch_skips_same_format_and_unknown_without_touching_xan() {
    let dir = temp_dir("skip");
    let csv = dir.join("data.csv");
    fs::write(&csv, "a,b\n1,2\n").unwrap();
    let unknown = dir.join("notes.xyz");
    fs::write(&unknown, "x").unwrap();
    let request = ConvertRequest {
      files: vec![
        csv.to_string_lossy().into_owned(),
        unknown.to_string_lossy().into_owned(),
      ],
      source_format: None,
      target_format: "csv".into(),
      out_dir: None,
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    // Nonexistent exe is fine: neither file reaches xan (skip / infer failure).
    let summary = convert_batch(
      "run-1",
      &request,
      Path::new("definitely-not-xan"),
      &Arc::new(AtomicBool::new(false)),
      |_| {},
    );
    assert_eq!(summary.total, 2);
    assert_eq!(summary.skipped, 1);
    assert_eq!(summary.failed, 1);
    assert_eq!(summary.results[0].status, "skipped");
    assert_eq!(summary.results[1].status, "failed");
    assert!(summary.results[1].error.as_deref().unwrap().contains("format"));
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn cancelled_batch_stops_before_the_first_file() {
    let request = ConvertRequest {
      files: vec!["/tmp/whatever.csv".into()],
      source_format: None,
      target_format: "json".into(),
      out_dir: None,
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    let cancel = Arc::new(AtomicBool::new(true));
    let summary = convert_batch(
      "run-cancel",
      &request,
      Path::new("xan"),
      &cancel,
      |_| panic!("no progress expected once cancelled"),
    );
    assert!(summary.cancelled);
    assert_eq!(summary.total, 1);
    assert!(summary.results.is_empty());
  }

  #[test]
  fn run_guard_unregisters_on_drop() {
    {
      let _flag = register_convert_run("test-convert-guard");
      let _guard = ConvertRunGuard("test-convert-guard".into());
      assert!(convert_flags().lock().unwrap().contains_key("test-convert-guard"));
    }
    assert!(!convert_flags().lock().unwrap().contains_key("test-convert-guard"));
  }

  // -- xan-gated integration tests (skipped gracefully when xan is absent) -----

  fn xan_for_test() -> Option<PathBuf> {
    static INSTALLED: OnceLock<Option<PathBuf>> = OnceLock::new();
    INSTALLED
      .get_or_init(|| {
        let source = locate_xan_source()?;
        let target = crate::config::get_resources_dir()
          .join("plugins")
          .join(crate::plugins::PLATFORM_DIR)
          .join(if cfg!(windows) { "xan.exe" } else { "xan" });
        if !target.is_file() {
          fs::create_dir_all(target.parent()?).ok()?;
          fs::copy(&source, &target).ok()?;
          let _ = run_capture(&target, &["--version".to_string()], "xan");
        }
        Some(target)
      })
      .clone()
  }

  fn locate_xan_source() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("EASYCSV_XAN_FOR_TEST") {
      let candidate = PathBuf::from(path);
      if candidate.is_file() {
        return Some(candidate);
      }
    }
    let candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
      .join("resources")
      .join("plugins")
      .join(crate::plugins::PLATFORM_DIR)
      .join(if cfg!(windows) { "xan.exe" } else { "xan" });
    if candidate.is_file() {
      return Some(candidate);
    }
    find_xan_executable().map(PathBuf::from)
  }

  fn run_batch(exe: &Path, request: &ConvertRequest) -> ConvertSummary {
    convert_batch(
      "test-run",
      request,
      exe,
      &Arc::new(AtomicBool::new(false)),
      |_| {},
    )
  }

  #[test]
  fn real_xan_converts_csv_to_json_and_xlsx_to_csv() {
    let Some(exe) = xan_for_test() else {
      return;
    };
    let dir = temp_dir("real");
    let csv = dir.join("data.csv");
    fs::write(&csv, "name,age\nAlice,30\nBob,25\n").unwrap();

    let csv_to_json = ConvertRequest {
      files: vec![csv.to_string_lossy().into_owned()],
      source_format: None,
      target_format: "json".into(),
      out_dir: None,
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    let summary = run_batch(&exe, &csv_to_json);
    assert_eq!(summary.success, 1, "{:?}", summary.results);
    let json_path = dir.join("data.json");
    assert!(json_path.is_file());
    let json = fs::read_to_string(&json_path).unwrap();
    assert!(json.contains("\"Alice\""), "{json}");

    let xlsx_to_csv = ConvertRequest {
      files: vec![csv.to_string_lossy().into_owned()],
      source_format: None,
      target_format: "xlsx".into(),
      out_dir: None,
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    let summary = run_batch(&exe, &xlsx_to_csv);
    assert_eq!(summary.success, 1, "{:?}", summary.results);
    let xlsx_path = dir.join("data.xlsx");
    assert!(xlsx_path.is_file());

    let back_to_csv = ConvertRequest {
      files: vec![xlsx_path.to_string_lossy().into_owned()],
      source_format: None,
      target_format: "csv".into(),
      out_dir: Some(dir.join("out").to_string_lossy().into_owned()),
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    let summary = run_batch(&exe, &back_to_csv);
    assert_eq!(summary.success, 1, "{:?}", summary.results);
    let out_csv = dir.join("out").join("data.csv");
    let text = fs::read_to_string(&out_csv).unwrap();
    assert!(text.contains("Alice,30"), "{text}");

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn real_xan_converts_json_to_xlsx_in_one_batch_and_reports_failures() {
    let Some(exe) = xan_for_test() else {
      return;
    };
    let dir = temp_dir("real-json");
    let good = dir.join("rows.json");
    fs::write(&good, r#"[{"id":1,"name":"A"},{"id":2,"name":"B"}]"#).unwrap();
    let bad = dir.join("broken.json");
    fs::write(&bad, "{not json").unwrap();

    let request = ConvertRequest {
      files: vec![
        good.to_string_lossy().into_owned(),
        bad.to_string_lossy().into_owned(),
      ],
      source_format: None,
      target_format: "xlsx".into(),
      out_dir: None,
      delimiter: None,
      to_options: ConvertToOptions::default(),
    };
    let summary = run_batch(&exe, &request);
    assert_eq!(summary.success, 1, "{:?}", summary.results);
    assert_eq!(summary.failed, 1, "{:?}", summary.results);
    assert!(dir.join("rows.xlsx").is_file());
    assert!(!dir.join("broken.xlsx").is_file());
    let _ = fs::remove_dir_all(&dir);
  }
}