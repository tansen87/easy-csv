//! Workflow (pipeline) export / import / script-save helpers, mirroring the
//! Tauri 0.8.10 `useImportExport` + `useFileSave` behaviour:
//!
//! * `.easycsv-flow.json` export wraps the native graph (`nativeGraph`) plus a
//!   React-compatible `pipeline` list so a workflow can travel between shells.
//! * import accepts the native wrapper, a bare native graph, or a React
//!   `pipeline` file and converts it to a native graph.
//! * save produces a runnable PowerShell / POSIX shell script built from the
//!   command catalog.

use easycsv_core::commands::{CommandSpec, find_command};
use serde_json::{Map, Value, json};

use crate::flow::FlowState;
use crate::flow::model::StepCommand;

pub const WORKFLOW_EXT: &str = "easycsv-flow.json";

/// File name for File → Save pipeline (`.ps1` on Windows, `.sh` elsewhere).
pub fn script_file_name(tab_name: &str, windows: bool) -> String {
  let stem = if tab_name.trim().is_empty() {
    "pipeline".to_string()
  } else {
    tab_name.trim().to_string()
  };
  format!("{stem}.{}", if windows { "ps1" } else { "sh" })
}

/// File name for File → Export workflow.
pub fn workflow_file_name(tab_name: &str) -> String {
  let stem = if tab_name.trim().is_empty() {
    "pipeline".to_string()
  } else {
    tab_name.trim().to_string()
  };
  format!("{stem}.{WORKFLOW_EXT}")
}

/// Build the `.easycsv-flow.json` export document for the active tab.
pub fn export_workflow_json(
  name: &str,
  input_file: &str,
  delimiter: &str,
  flow: &FlowState,
) -> String {
  let steps: Vec<Value> = flow
    .step_commands()
    .into_iter()
    .map(|step| {
      let command_id = find_command(&step.command_id)
        .map(|spec| spec.id.clone())
        .unwrap_or_else(|| step.command_id.clone());
      let mut params = Map::new();
      for param in &step.command.parameters {
        if param.value.is_empty() {
          continue;
        }
        params.insert(param.name.clone(), json_param_value(param.value.clone()));
      }
      let node = flow.nodes.iter().find(|node| node.id == step.node_id);
      let pos = node.map(|node| node.pos).unwrap_or((0.0, 0.0));
      json!({
        "id": format!("node-{}", step.node_id),
        "commandId": command_id,
        "parameters": Value::Object(params),
        "position": { "x": pos.0, "y": pos.1 },
      })
    })
    .collect();
  let edges: Vec<Value> = flow
    .edges
    .iter()
    .map(|edge| json!({ "source": format!("node-{}", edge.from), "target": format!("node-{}", edge.to) }))
    .collect();
  let input_pos = flow
    .nodes
    .iter()
    .find(|node| matches!(node.kind, crate::flow::model::NodeKind::Input))
    .map(|node| json!({ "x": node.pos.0, "y": node.pos.1 }))
    .unwrap_or_else(|| json!({ "x": 0.0, "y": 0.0 }));
  let doc = json!({
    "format": "easycsv-native-flow",
    "version": 1,
    "name": name,
    "pipeline": steps,
    "inputFile": input_file,
    "defaultDelimiter": delimiter,
    "edges": edges,
    "inputPosition": input_pos,
    "nativeGraph": flow.graph_json(),
    "created": crate::workbench::now_local_string(),
  });
  serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

/// React stores flags as booleans and multi-value params as arrays; convert to
/// the native string map where flags use `"true"` / `""`.
fn json_param_value(value: String) -> Value {
  match value.as_str() {
    "" => Value::Null,
    "true" => Value::Bool(true),
    _ => Value::String(value),
  }
}

/// Result of reading a workflow document.
#[derive(Debug)]
pub struct ImportedWorkflow {
  pub graph: Value,
  pub input_file: Option<String>,
  pub delimiter: Option<String>,
}

fn param_to_native_string(value: &Value) -> String {
  match value {
    Value::Null => String::new(),
    Value::Bool(true) => "true".to_string(),
    Value::Bool(false) => String::new(),
    Value::String(text) => text.clone(),
    Value::Number(number) => number.to_string(),
    Value::Array(items) => items
      .iter()
      .map(param_to_native_string)
      .filter(|item| !item.is_empty())
      .collect::<Vec<_>>()
      .join(","),
    Value::Object(_) => value.to_string(),
  }
}

/// Convert a React `.easycsv-flow.json` `pipeline` list into a native graph.
fn react_pipeline_to_graph(pipeline: &[Value]) -> Result<Value, String> {
  let mut nodes: Vec<Value> = vec![json!({
    "id": 1,
    "kind": "input",
    "pos": [40.0, 120.0],
    "expression": "",
    "commandId": "",
    "params": {},
  })];
  let mut edges: Vec<Value> = Vec::new();
  let mut previous = 1u64;
  for (index, step) in pipeline.iter().enumerate() {
    let Some(command_id) = step.get("commandId").and_then(|value| value.as_str()) else {
      continue;
    };
    if command_id.is_empty() {
      continue;
    }
    let id = index as u64 + 2;
    let kind = if command_id == "filter" { "filter" } else { "command" };
    let mut params = Map::new();
    if let Some(map) = step.get("parameters").and_then(|value| value.as_object()) {
      for (key, value) in map {
        let text = param_to_native_string(value);
        if !text.is_empty() {
          params.insert(key.clone(), Value::String(text));
        }
      }
    }
    let expression = if kind == "filter" {
      params
        .get("expression")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string()
    } else {
      String::new()
    };
    let position = step.get("position");
    let x = position
      .and_then(|pos| pos.get("x"))
      .and_then(|value| value.as_f64())
      .unwrap_or(280.0 * (index as f64 + 1.0));
    let y = position
      .and_then(|pos| pos.get("y"))
      .and_then(|value| value.as_f64())
      .unwrap_or(120.0);
    nodes.push(json!({
      "id": id,
      "kind": kind,
      "pos": [x, y],
      "expression": expression,
      "commandId": command_id,
      "params": Value::Object(params),
    }));
    edges.push(json!({ "from": previous, "to": id }));
    previous = id;
  }
  if nodes.len() == 1 {
    return Err("empty_workflow".to_string());
  }
  Ok(json!({
    "version": 1,
    "nextId": previous + 1,
    "nodes": nodes,
    "edges": edges,
  }))
}

/// Parse an imported workflow document into a native graph.
pub fn import_workflow_json(text: &str) -> Result<ImportedWorkflow, String> {
  let doc: Value = serde_json::from_str(text).map_err(|error| format!("invalid_json: {error}"))?;
  let input_file = doc
    .get("inputFile")
    .and_then(|value| value.as_str())
    .filter(|value| !value.trim().is_empty())
    .map(|value| value.to_string());
  let delimiter = doc
    .get("defaultDelimiter")
    .and_then(|value| value.as_str())
    .filter(|value| !value.is_empty())
    .map(|value| value.to_string());
  if let Some(graph) = doc.get("nativeGraph").filter(|value| value.is_object()) {
    return Ok(ImportedWorkflow {
      graph: graph.clone(),
      input_file,
      delimiter,
    });
  }
  if doc.get("nodes").and_then(|value| value.as_array()).is_some() {
    return Ok(ImportedWorkflow {
      graph: doc,
      input_file,
      delimiter,
    });
  }
  if let Some(pipeline) = doc.get("pipeline").and_then(|value| value.as_array()) {
    let graph = react_pipeline_to_graph(pipeline)?;
    return Ok(ImportedWorkflow {
      graph,
      input_file,
      delimiter,
    });
  }
  Err("invalid_workflow".to_string())
}

fn needs_quotes(value: &str) -> bool {
  value
    .chars()
    .any(|ch| ch.is_whitespace() || matches!(ch, '"' | '\'' | '|'))
}

fn quote_arg(value: &str) -> String {
  if needs_quotes(value) {
    format!("\"{}\"", value.replace('"', "\\\""))
  } else {
    value.to_string()
  }
}

/// Build one `xan <cmd> …` line for a step.
fn step_cli_line(step: &StepCommand, spec: &CommandSpec, output_path: Option<&str>) -> String {
  let mut parts: Vec<String> = Vec::new();
  for param in &step.command.parameters {
    if param.value.is_empty() {
      continue;
    }
    let Some(param_spec) = spec.param(&param.name) else {
      continue;
    };
    if param_spec.is_flag() {
      if param.value == "true" || param.value == "1" {
        parts.push(format!("--{}", param.name));
      }
      continue;
    }
    let value = quote_arg(&param.value);
    if param.is_positional == Some(true) {
      parts.push(value);
    } else {
      parts.push(format!("--{} {}", param.name, value));
    }
  }
  if let Some(output) = output_path {
    parts.push(format!("--output \"{}\"", output.replace('"', "\\\"")));
  }
  let mut line = format!("xan {}", spec.name);
  for part in parts {
    line.push(' ');
    line.push_str(&part);
  }
  line
}

/// Build the shell pipeline (`xan … | xan …`) for the current graph.
pub fn pipeline_cli_body(commands: &[StepCommand], output_path: &str) -> Option<String> {
  let output_path = output_path.trim();
  let mut executable: Vec<&StepCommand> = Vec::new();
  let mut resolved_output = String::new();
  for step in commands {
    let spec = find_command(&step.command_id)
      .or_else(|| find_command(&step.command.name))
      .or_else(|| {
        easycsv_core::commands::all_commands()
          .iter()
          .find(|spec| spec.name == step.command.name)
      });
    let Some(spec) = spec else {
      continue;
    };
    if spec.id == "output" || spec.name == "output" {
      let path = step
        .command
        .parameters
        .iter()
        .find(|param| param.name == "path")
        .map(|param| param.value.clone())
        .unwrap_or_default();
      if !path.trim().is_empty() {
        resolved_output = path;
      }
      continue;
    }
    if !spec.runnable_via_xan() {
      continue;
    }
    executable.push(step);
  }
  if executable.is_empty() {
    return None;
  }
  let final_output = if resolved_output.trim().is_empty() {
    output_path.to_string()
  } else {
    resolved_output
  };
  let lines: Vec<String> = executable
    .iter()
    .enumerate()
    .filter_map(|(index, step)| {
      let spec = find_command(&step.command_id)
        .or_else(|| find_command(&step.command.name))
        .or_else(|| {
          easycsv_core::commands::all_commands()
            .iter()
            .find(|spec| spec.name == step.command.name)
        })?;
      let output = if index + 1 == executable.len() && !final_output.is_empty() {
        Some(final_output.as_str())
      } else {
        None
      };
      Some(step_cli_line(step, spec, output))
    })
    .collect();
  if lines.is_empty() {
    None
  } else {
    Some(lines.join(" | "))
  }
}

fn replace_placeholders(body: &str, names: &[String], replacement: impl Fn(&str, usize) -> String) -> String {
  let mut out = body.to_string();
  for (index, name) in names.iter().enumerate() {
    out = out.replace(&format!("{{{{{name}}}}}"), &replacement(name, index));
  }
  out
}

/// Render the complete script for File → Save pipeline.
pub fn render_script(
  body: &str,
  variable_names: &[String],
  input_file: &str,
  generated_at: &str,
  powershell: bool,
) -> String {
  if powershell {
    let head = if input_file.is_empty() {
      String::new()
    } else {
      format!(
        "Get-Content -Raw -LiteralPath '{}' | ",
        input_file.replace('\'', "''")
      )
    };
    let mut ps_body = body.replace("xan ", ".\\xan ");
    ps_body = replace_placeholders(&ps_body, variable_names, |_, index| {
      format!("\"$args[{index}]\"")
    });
    let usage_vars = variable_names
      .iter()
      .enumerate()
      .map(|(index, name)| format!("[var:{name} => $args[{index}]]"))
      .collect::<Vec<_>>()
      .join(" ");
    let usage = if variable_names.is_empty() {
      "# Usage: .\\script.ps1 [input.csv]".to_string()
    } else {
      format!("# Usage: .\\script.ps1 {usage_vars}")
    };
    [
      "# Generated by EasyCsv",
      "# Encoding: utf-8",
      &format!("# Generated at: {generated_at}"),
      &usage,
      "$ErrorActionPreference = \"Stop\"",
      "",
      &format!("{head}{ps_body}"),
      "",
    ]
    .join("\r\n")
  } else {
    let default_input = if input_file.is_empty() {
      "/dev/stdin".to_string()
    } else {
      format!("\"{}\"", input_file.replace('\\', "/").replace('"', "\\\""))
    };
    let mut bash_body = body.replace('\\', "/").replace("xan ", "\"$XAN\" ");
    bash_body = replace_placeholders(&bash_body, variable_names, |_, index| {
      format!("${{{}}}", index + 2)
    });
    if let Some(position) = bash_body.find(" | ") {
      bash_body = format!(
        "{} < \"$INPUT\"{}",
        &bash_body[..position],
        &bash_body[position..]
      );
    } else {
      bash_body.push_str(" < \"$INPUT\"");
    }
    let usage_vars = variable_names
      .iter()
      .enumerate()
      .map(|(index, name)| format!("[var:{name} => ${}]", index + 2))
      .collect::<Vec<_>>()
      .join(" ");
    let usage = if variable_names.is_empty() {
      "# Usage: ./script.sh [input.csv]".to_string()
    } else {
      format!("# Usage: ./script.sh [input.csv] {usage_vars}")
    };
    [
      "#!/usr/bin/env bash",
      "# Generated by EasyCsv",
      "# Encoding: utf-8",
      &format!("# Generated at: {generated_at}"),
      &usage,
      "set -euo pipefail",
      "",
      "SCRIPT_DIR=\"$(cd \"$(dirname \"${BASH_SOURCE[0]}\")\" && pwd)\"",
      "XAN=\"$SCRIPT_DIR/xan\"",
      "",
      &format!("INPUT=\"${{1:-{default_input}}}\""),
      &bash_body,
      "",
    ]
    .join("\n")
  }
}

/// Full script for the current graph.
pub fn build_script(
  flow: &FlowState,
  input_file: &str,
  generated_at: &str,
  powershell: bool,
) -> Option<String> {
  let commands = flow.step_commands();
  let body = pipeline_cli_body(&commands, "")?;
  let mut names = Vec::new();
  for (name, _, _, _) in flow.variable_refs() {
    if !names.contains(&name) {
      names.push(name);
    }
  }
  Some(render_script(&body, &names, input_file, generated_at, powershell))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn react_pipeline_import_builds_chain_graph() {
    let doc = json!({
      "name": "demo",
      "pipeline": [
        { "commandId": "search", "parameters": { "pattern": "x", "flag": true } },
        { "commandId": "select", "parameters": { "columns": "a,b" } }
      ],
      "inputFile": "C:/data/a.csv",
      "defaultDelimiter": ","
    });
    let imported = import_workflow_json(&doc.to_string()).unwrap();
    assert_eq!(imported.input_file.as_deref(), Some("C:/data/a.csv"));
    let nodes = imported.graph["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[1]["params"]["flag"], Value::String("true".to_string()));
    assert_eq!(imported.graph["edges"].as_array().unwrap().len(), 2);
  }

  #[test]
  fn native_export_round_trips() {
    let mut flow = FlowState::new();
    flow.load_graph_json(&json!({
      "version": 1,
      "nextId": 4,
      "nodes": [
        { "id": 1, "kind": "input", "pos": [0.0, 0.0], "expression": "", "commandId": "", "params": {} },
        { "id": 2, "kind": "command", "pos": [280.0, 0.0], "expression": "", "commandId": "search", "params": { "pattern": "2026" } }
      ],
      "edges": [{ "from": 1, "to": 2 }]
    }))
    .unwrap();
    let text = export_workflow_json("demo", "a.csv", ",", &flow);
    let imported = import_workflow_json(&text).unwrap();
    assert_eq!(imported.graph["nodes"].as_array().unwrap().len(), 2);
    let mut restored = FlowState::new();
    restored.load_graph_json(&imported.graph).unwrap();
    assert_eq!(restored.nodes.len(), 2);
  }

  #[test]
  fn script_renders_pipeline_and_variables() {
    let body = "xan search --pattern \"{{q}}\" | xan select a";
    let ps = render_script(body, &["q".to_string()], "C:/a b.csv", "now", true);
    assert!(ps.contains(".\\xan search"));
    assert!(ps.contains("\"$args[0]\""));
    assert!(ps.starts_with("# Generated by EasyCsv"));
    let sh = render_script(body, &["q".to_string()], "C:/a.csv", "now", false);
    assert!(sh.contains("\"$XAN\" search"));
    assert!(sh.contains("${2}"));
    assert!(sh.contains("< \"$INPUT\""));
  }

  #[test]
  fn rejects_invalid_documents() {
    assert!(import_workflow_json("not json").is_err());
    assert!(import_workflow_json("{}").is_err());
    assert!(import_workflow_json("{\"pipeline\":[]}").is_err());
  }
}