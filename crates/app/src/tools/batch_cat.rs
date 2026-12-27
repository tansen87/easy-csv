//! Native implementations of the two M4-era Tauri tools that the CPUI shell
//! had not ported yet: Batch filter (`xan search` / `filter` per value) and
//! Concatenate CSV (`xan cat rows` + `map basename`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use easycsv_core::pipeline::{CommandParameter, PipelineCommand, execute_xan_pipeline};

#[derive(Clone, Debug)]
pub struct BatchFilterConfig {
  pub input_file: String,
  pub output_dir: String,
  pub delimiter: String,
  pub column: String,
  pub filter_type: String,
  pub text_operator: String,
  pub number_operator: String,
  pub value_mode: String,
  pub manual_values: String,
  pub extract_column: String,
  pub case_insensitive: bool,
}

fn run_id(prefix: &str) -> String {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|duration| duration.as_nanos())
    .unwrap_or(0);
  format!("{prefix}-{nanos}")
}

fn param(name: &str, value: impl Into<String>, positional: bool) -> CommandParameter {
  CommandParameter {
    name: name.to_string(),
    value: value.into(),
    is_positional: Some(positional),
  }
}

fn command(name: &str, parameters: Vec<CommandParameter>) -> PipelineCommand {
  PipelineCommand {
    name: name.to_string(),
    parameters,
    id: None,
  }
}

fn file_stem(path: &str) -> String {
  Path::new(path)
    .file_stem()
    .and_then(|stem| stem.to_str())
    .filter(|stem| !stem.is_empty())
    .map(|stem| stem.to_string())
    .unwrap_or_else(|| "output".to_string())
}

fn parent_dir(path: &str) -> String {
  Path::new(path)
    .parent()
    .map(|parent| parent.display().to_string())
    .filter(|parent| !parent.is_empty())
    .unwrap_or_else(|| ".".to_string())
}

fn sanitize_file_name(value: &str) -> String {
  let cleaned: String = value
    .chars()
    .filter(|ch| !matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !ch.is_control())
    .take(50)
    .collect();
  if cleaned.trim().is_empty() {
    "value".to_string()
  } else {
    cleaned
  }
}

fn escape_regex(value: &str) -> String {
  let mut out = String::with_capacity(value.len() + 8);
  for ch in value.chars() {
    if matches!(ch, '.' | '*' | '+' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\') {
      out.push('\\');
    }
    out.push(ch);
  }
  out
}

fn build_regex_pattern(operator: &str, value: &str) -> String {
  let escaped = escape_regex(value);
  match operator {
    "equals" | "not_equals" => format!("^{escaped}$"),
    "starts_with" | "not_starts_with" => format!("^{escaped}"),
    "ends_with" | "not_ends_with" => format!("{escaped}$"),
    _ => escaped,
  }
}

/// Split delimited text into records, honouring `"..."` quoting and embedded
/// newlines (mirrors `utils/batchFilterValues.ts`).
fn split_records(text: &str, delimiter: char) -> Vec<Vec<String>> {
  let mut records = Vec::new();
  let mut cells = Vec::new();
  let mut current = String::new();
  let mut in_quotes = false;
  let mut chars = text.chars().peekable();
  while let Some(ch) = chars.next() {
    if in_quotes {
      if ch == '"' {
        if chars.peek() == Some(&'"') {
          current.push('"');
          chars.next();
        } else {
          in_quotes = false;
        }
      } else {
        current.push(ch);
      }
    } else if ch == '"' {
      in_quotes = true;
    } else if ch == delimiter {
      cells.push(std::mem::take(&mut current));
    } else if ch == '\n' {
      cells.push(std::mem::take(&mut current));
      records.push(std::mem::take(&mut cells));
    } else if ch == '\r' {
      if chars.peek() == Some(&'\n') {
        chars.next();
      }
      cells.push(std::mem::take(&mut current));
      records.push(std::mem::take(&mut cells));
    } else {
      current.push(ch);
    }
  }
  if !current.is_empty() || !cells.is_empty() {
    cells.push(current);
    records.push(cells);
  }
  records
}

/// Parse `xan frequency` stdout into distinct values (second column, skipping
/// `<empty>`/`<rest>` sentinels).
pub fn parse_frequency_values(output: &str, preferred_delimiter: &str) -> Vec<String> {
  let text = output.strip_prefix('\u{FEFF}').unwrap_or(output);
  let first_line = text.split(['\n', '\r']).next().unwrap_or("");
  let preferred = if preferred_delimiter.chars().count() == 1 {
    preferred_delimiter.chars().next()
  } else {
    None
  };
  let mut candidates: Vec<char> = preferred.into_iter().collect();
  for candidate in ['\t', ',', ';', '|'] {
    if !candidates.contains(&candidate) {
      candidates.push(candidate);
    }
  }
  let mut delimiter = preferred.unwrap_or(',');
  let mut has_header = false;
  for candidate in candidates {
    if let Some(first) = split_records(first_line, candidate).into_iter().next() {
      if first.len() == 3 && first[0] == "field" && first[1] == "value" && first[2] == "count" {
        delimiter = candidate;
        has_header = true;
        break;
      }
    }
  }
  let mut values: Vec<String> = Vec::new();
  for (index, record) in split_records(text, delimiter).into_iter().enumerate() {
    if index == 0 && has_header {
      continue;
    }
    let Some(value) = record.get(1) else {
      continue;
    };
    if value.is_empty() || value == "<empty>" || value == "<rest>" {
      continue;
    }
    if !values.contains(value) {
      values.push(value.clone());
    }
  }
  values
}

fn search_command(
  column: &str,
  operator: &str,
  value: &str,
  case_insensitive: bool,
  output_path: &str,
) -> PipelineCommand {
  let mut params = vec![param("select", column, false)];
  let negative = matches!(
    operator,
    "not_equals" | "not_starts_with" | "not_ends_with" | "not_contains"
  );
  match operator {
    "equals" | "not_equals" => {
      params.push(param("exact", "true", false));
      params.push(param("pattern", value, true));
      if case_insensitive {
        params.push(param("ignore-case", "true", false));
      }
      if negative {
        params.push(param("invert-match", "true", false));
      }
    }
    "regex" => {
      params.push(param("pattern", value, true));
      params.push(param("regex", "true", false));
      if case_insensitive {
        params.push(param("ignore-case", "true", false));
      }
    }
    _ => {
      let pattern = build_regex_pattern(operator, value);
      params.push(param("pattern", pattern, true));
      params.push(param("regex", "true", false));
      if case_insensitive {
        params.push(param("ignore-case", "true", false));
      }
      if negative {
        params.push(param("invert-match", "true", false));
      }
    }
  }
  params.push(param("output", output_path, false));
  command("search", params)
}

fn number_operator_sql(operator: &str) -> &'static str {
  match operator {
    "not_equals" => "!=",
    "greater_than" => ">",
    "greater_or_equal" => ">=",
    "less_than" => "<",
    "less_or_equal" => "<=",
    _ => "==",
  }
}

fn number_command(column: &str, operator: &str, value: &str, output_path: &str) -> PipelineCommand {
  let expression = format!(
    "col(\"{}\") {} {}",
    column.replace('"', "\\\""),
    number_operator_sql(operator),
    value
  );
  command(
    "filter",
    vec![
      param("expression", expression, true),
      param("output", output_path, false),
    ],
  )
}

async fn extract_column_values(
  input_file: &str,
  delimiter: &str,
  column: &str,
) -> Result<Vec<String>, String> {
  let column = column.trim();
  if column.is_empty() {
    return Err("missing_column".to_string());
  }
  let commands = vec![command(
    "frequency",
    vec![
      param("select", column, false),
      param("all", "true", false),
      param("no-extra", "true", false),
    ],
  )];
  let result = execute_xan_pipeline(
    commands,
    input_file.to_string(),
    None,
    delimiter.to_string(),
    None,
    run_id("batch-extract"),
  )
  .await?;
  if !result.success {
    return Err(result.error);
  }
  Ok(parse_frequency_values(&result.output, delimiter))
}

/// Run batch filter and return a human-readable multi-line summary.
pub async fn run_batch_filter(
  config: BatchFilterConfig,
  text: &BatchText,
) -> Result<String, String> {
  let started = Instant::now();
  let input = config.input_file.trim().to_string();
  if input.is_empty() {
    return Err(text.need_file.to_string());
  }
  if config.column.trim().is_empty() {
    return Err(text.need_column.to_string());
  }
  let delimiter = if config.delimiter.trim().is_empty() {
    ",".to_string()
  } else {
    config.delimiter.trim().to_string()
  };
  let output_dir = if config.output_dir.trim().is_empty() {
    parent_dir(&input)
  } else {
    config.output_dir.trim().to_string()
  };
  let _ = std::fs::create_dir_all(&output_dir);
  let base_name = file_stem(&input);

  let values: Vec<String> = if config.value_mode == "column" {
    let column = if config.extract_column.trim().is_empty() {
      config.column.trim()
    } else {
      config.extract_column.trim()
    };
    extract_column_values(&input, &delimiter, column).await?
  } else {
    config
      .manual_values
      .lines()
      .map(|value| value.trim())
      .filter(|value| !value.is_empty())
      .map(|value| value.to_string())
      .collect()
  };
  if values.is_empty() {
    return Err(text.no_values.to_string());
  }

  let is_null_case = matches!(config.text_operator.as_str(), "is_null" | "is_not_null");
  let mut generated = 0usize;
  let mut failed = 0usize;
  let mut last_error = String::new();
  let mut paths: Vec<String> = Vec::new();

  if is_null_case {
    let output_path = Path::new(&output_dir)
      .join(format!("{base_name}_{}.csv", config.text_operator))
      .display()
      .to_string();
    let flag = if config.text_operator == "is_null" {
      "empty"
    } else {
      "non-empty"
    };
    let cmd = command(
      "search",
      vec![
        param("select", config.column.trim(), false),
        param(flag, "true", false),
        param("output", output_path.clone(), false),
      ],
    );
    let result = execute_xan_pipeline(
      vec![cmd],
      input.clone(),
      None,
      delimiter.clone(),
      None,
      run_id("batch-search"),
    )
    .await?;
    if result.success {
      generated += 1;
      paths.push(output_path);
    } else {
      failed += 1;
      last_error = result.error;
    }
  } else {
    for value in &values {
      let output_path = Path::new(&output_dir)
        .join(format!("{base_name}_{}.csv", sanitize_file_name(value)))
        .display()
        .to_string();
      let cmd = if config.filter_type == "number" {
        number_command(
          config.column.trim(),
          &config.number_operator,
          value,
          &output_path,
        )
      } else {
        search_command(
          config.column.trim(),
          &config.text_operator,
          value,
          config.case_insensitive,
          &output_path,
        )
      };
      match execute_xan_pipeline(
        vec![cmd],
        input.clone(),
        None,
        delimiter.clone(),
        None,
        run_id("batch-search"),
      )
      .await
      {
        Ok(result) if result.success => {
          generated += 1;
          paths.push(output_path);
        }
        Ok(result) => {
          failed += 1;
          last_error = result.error;
        }
        Err(error) => {
          failed += 1;
          last_error = error;
        }
      }
    }
  }

  let mut lines = vec![
    format!("{}: {}", text.output_dir, output_dir),
    format!("{}: {}", text.values, values.len()),
    format!("{}: {} · {}: {}", text.generated, generated, text.failed, failed),
    format!("{}: {:.2}s", text.elapsed, started.elapsed().as_secs_f32()),
  ];
  for path in paths.iter().take(5) {
    lines.push(path.clone());
  }
  if failed > 0 && !last_error.is_empty() {
    lines.push(format!("{}: {}", text.last_error, last_error));
  }
  Ok(lines.join("\n"))
}

/// Localized labels passed into the async runner so it does not depend on the
/// UI crate's locale at completion time.
pub struct BatchText {
  pub need_file: &'static str,
  pub need_column: &'static str,
  pub no_values: &'static str,
  pub output_dir: &'static str,
  pub values: &'static str,
  pub generated: &'static str,
  pub failed: &'static str,
  pub elapsed: &'static str,
  pub last_error: &'static str,
}

/// Expand picked files/folders into a sorted list of CSV files.
pub fn scan_cat_sources(
  roots: &[String],
  recursive: bool,
) -> Result<Vec<PathBuf>, String> {
  let mut files: Vec<PathBuf> = Vec::new();
  let mut seen: HashSet<String> = HashSet::new();
  fn add_file(files: &mut Vec<PathBuf>, seen: &mut HashSet<String>, path: PathBuf) {
    let key = path.display().to_string().to_lowercase();
    if seen.insert(key) {
      files.push(path);
    }
  }
  fn scan_dir(
    dir: &Path,
    recursive: bool,
    files: &mut Vec<PathBuf>,
    seen: &mut HashSet<String>,
  ) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for entry in entries.flatten() {
      let path = entry.path();
      if path.is_dir() {
        if recursive {
          scan_dir(&path, recursive, files, seen)?;
        }
      } else if path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("csv"))
        .unwrap_or(false)
      {
        add_file(files, seen, path);
      }
    }
    Ok(())
  }
  for raw in roots {
    let root = raw.trim();
    if root.is_empty() {
      continue;
    }
    let path = PathBuf::from(root);
    let is_csv = path
      .extension()
      .and_then(|ext| ext.to_str())
      .map(|ext| ext.eq_ignore_ascii_case("csv"))
      .unwrap_or(false);
    if is_csv && !path.is_dir() {
      add_file(&mut files, &mut seen, path);
    } else if path.is_dir() {
      scan_dir(&path, recursive, &mut files, &mut seen)?;
    }
  }
  files.sort_by(|a, b| {
    a.display()
      .to_string()
      .to_lowercase()
      .cmp(&b.display().to_string().to_lowercase())
  });
  Ok(files)
}

/// Concatenate CSV files with `xan cat rows` (+ `map basename(source)`), mirroring
/// the Tauri `cat_csv` flow with a temporary manifest file.
pub async fn run_cat_csv(
  roots: Vec<String>,
  recursive: bool,
  output_path: String,
  union: bool,
) -> Result<(String, usize, f32), String> {
  let started = Instant::now();
  let files = scan_cat_sources(&roots, recursive)?;
  if files.is_empty() {
    return Err("no_csv_files".to_string());
  }
  let output = output_path.trim().to_string();
  if output.is_empty() {
    return Err("missing_output".to_string());
  }
  if let Some(parent) = Path::new(&output).parent() {
    if !parent.as_os_str().is_empty() {
      let _ = std::fs::create_dir_all(parent);
    }
  }
  let file_count = files.len();
  let temp_dir = std::env::temp_dir().join(format!(
    "easycsv-cat-{}-{}",
    std::process::id(),
    SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|duration| duration.as_nanos())
      .unwrap_or(0)
  ));
  std::fs::create_dir_all(&temp_dir).map_err(|error| error.to_string())?;

  // `xan cat --union` silently drops `--source-column`, so for union mode we
  // first tag every input with its `easycsv_source` column (map basename) into
  // a temp copy, then union those copies. Strict mode keeps the direct
  // `--source-column` + basename map chain.
  let manifest = temp_dir.join("manifest.txt");
  let manifest_text = if union {
    let mut tagged = Vec::with_capacity(files.len());
    for (index, file) in files.iter().enumerate() {
      let temp_out = temp_dir.join(format!("src_{index}.csv"));
      let path_literal = file
        .display()
        .to_string()
        .replace('\\', "/")
        .replace('"', "\\\"");
      let expression = format!("basename(\"{path_literal}\") as easycsv_source");
      let response = execute_xan_pipeline(
        vec![command(
          "map",
          vec![
            param("expression", expression, true),
            param("overwrite", "true", false),
            param("output", temp_out.display().to_string(), false),
          ],
        )],
        file.display().to_string(),
        None,
        ",".to_string(),
        None,
        run_id("cat-tag"),
      )
      .await?;
      if !response.success {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(if response.error.is_empty() {
          "xan map failed".to_string()
        } else {
          response.error
        });
      }
      tagged.push(temp_out);
    }
    tagged
      .iter()
      .map(|path| path.display().to_string())
      .collect::<Vec<_>>()
      .join("\n")
  } else {
    files
      .iter()
      .map(|path| path.display().to_string())
      .collect::<Vec<_>>()
      .join("\n")
  };
  std::fs::write(&manifest, manifest_text).map_err(|error| error.to_string())?;

  let mut cat_params = vec![param("rows", "rows", true)];
  if union {
    cat_params.push(param("union", "true", false));
  }
  cat_params.push(param("paths", manifest.display().to_string(), false));
  if !union {
    cat_params.push(param("source-column", "easycsv_source", false));
  }
  let mut commands = vec![command("cat", cat_params)];
  if union {
    commands.push(command(
      "map",
      vec![
        param("expression", "easycsv_source", true),
        param("overwrite", "true", false),
        param("output", output.clone(), false),
      ],
    ));
  } else {
    commands.push(command(
      "map",
      vec![
        param(
          "expression",
          "basename(easycsv_source) as easycsv_source",
          true,
        ),
        param("overwrite", "true", false),
        param("output", output.clone(), false),
      ],
    ));
  }
  let response = execute_xan_pipeline(
    commands,
    files[0].display().to_string(),
    None,
    ",".to_string(),
    None,
    run_id("cat-csv"),
  )
  .await;
  let _ = std::fs::remove_dir_all(&temp_dir);
  let result = response?;
  if !result.success {
    return Err(if result.error.is_empty() {
      "xan cat failed".to_string()
    } else {
      result.error
    });
  }
  Ok((output, file_count, started.elapsed().as_secs_f32()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn frequency_parser_skips_header_and_sentinels() {
    let out = "field,value,count\n地区,西南,3\n地区,华东,2\n地区,<empty>,1\n地区,<rest>,1\n";
    assert_eq!(parse_frequency_values(out, ","), vec!["西南", "华东"]);
  }

  #[test]
  fn frequency_parser_handles_quoted_delimiters() {
    let out = "field,value,count\n品类,\"a,b\",2\n品类,c,1\n";
    assert_eq!(parse_frequency_values(out, ","), vec!["a,b", "c"]);
  }

  #[test]
  fn regex_patterns_match_operator_shapes() {
    assert_eq!(build_regex_pattern("starts_with", "a.b"), "^a\\.b");
    assert_eq!(build_regex_pattern("contains", "x"), "x");
    assert_eq!(build_regex_pattern("ends_with", "c"), "c$");
  }

  #[test]
  fn sanitize_strips_windows_reserved_chars() {
    assert_eq!(sanitize_file_name("a/b:c?*"), "abc");
    assert_eq!(sanitize_file_name("   "), "value");
  }

  #[test]
  fn real_xan_batch_and_cat_smoke() {
    if easycsv_core::xan::find_xan_executable().is_none() {
      let bundled = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug/plugins/windows-x86_64/xan.exe");
      if bundled.is_file() {
        let target_dir = easycsv_core::config::get_resources_dir()
          .join("plugins/windows-x86_64");
        let _ = std::fs::create_dir_all(&target_dir);
        let _ = std::fs::copy(&bundled, target_dir.join("xan.exe"));
      }
    }
    if easycsv_core::xan::find_xan_executable().is_none() {
      return;
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
      .enable_all()
      .build()
      .expect("runtime");
    let dir = std::env::temp_dir().join(format!("easycsv-bc-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("sales.csv");
    std::fs::write(&input, "地区,金额\n西南,10\n华东,20\n西南,30\n").unwrap();
    let text = BatchText {
      need_file: "need file",
      need_column: "need column",
      no_values: "no values",
      output_dir: "dir",
      values: "values",
      generated: "generated",
      failed: "failed",
      elapsed: "elapsed",
      last_error: "err",
    };
    let summary = runtime
      .block_on(run_batch_filter(
        BatchFilterConfig {
          input_file: input.display().to_string(),
          output_dir: dir.join("out").display().to_string(),
          delimiter: ",".to_string(),
          column: "地区".to_string(),
          filter_type: "text".to_string(),
          text_operator: "equals".to_string(),
          number_operator: "equals".to_string(),
          value_mode: "manual".to_string(),
          manual_values: "西南\n华东".to_string(),
          extract_column: String::new(),
          case_insensitive: false,
        },
        &text,
      ))
      .expect("batch summary");
    assert!(summary.contains("generated"), "{summary}");
    let west = std::fs::read_to_string(dir.join("out").join("sales_西南.csv")).expect("west csv");
    assert!(west.contains("西南,30"), "{west}");
    let east = std::fs::read_to_string(dir.join("out").join("sales_华东.csv")).expect("east csv");
    assert!(east.contains("华东,20"), "{east}");

    let b = dir.join("b.csv");
    let c = dir.join("c.csv");
    std::fs::write(&b, "a,b\n1,2\n").unwrap();
    std::fs::write(&c, "a,c\n3,4\n").unwrap();
    let out = dir.join("merged.csv");
    let (_, count, _) = runtime
      .block_on(run_cat_csv(
        vec![b.display().to_string(), c.display().to_string()],
        false,
        out.display().to_string(),
        true,
      ))
      .expect("cat result");
    assert_eq!(count, 2);
    let merged = std::fs::read_to_string(&out).expect("merged csv");
    assert!(merged.contains("easycsv_source"), "{merged}");
    assert!(merged.contains("b.csv"), "{merged}");
    assert!(merged.contains("c.csv"), "{merged}");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn cat_scan_filters_csv_and_sorts() {
    let dir = std::env::temp_dir().join(format!("easycsv-cat-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("b.csv"), "x\n1\n").unwrap();
    std::fs::write(dir.join("a.txt"), "ignore").unwrap();
    std::fs::write(dir.join("sub").join("c.csv"), "x\n2\n").unwrap();
    let top = scan_cat_sources(&[dir.display().to_string()], false).unwrap();
    assert_eq!(top.len(), 1);
    let all = scan_cat_sources(&[dir.display().to_string()], true).unwrap();
    assert_eq!(all.len(), 2);
    assert!(all[0].ends_with("b.csv") || all[0].ends_with("c.csv"));
    let _ = std::fs::remove_dir_all(&dir);
  }
}