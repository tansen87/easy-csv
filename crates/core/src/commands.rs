//! Embedded command catalog migrated from the legacy React command table
//! (`src/data/commands/*`). Keeping it in core makes it available to both
//! shells and lets tests pin the command/parameter counts.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const COMMANDS_JSON: &str = include_str!("../assets/commands.json");

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParamSpec {
  pub name: String,
  #[serde(rename = "type")]
  pub kind: String,
  #[serde(default)]
  pub description: String,
  #[serde(default)]
  pub description_cn: Option<String>,
  #[serde(default)]
  pub required: bool,
  #[serde(default)]
  pub default: Option<Value>,
  #[serde(default)]
  pub options: Vec<String>,
  #[serde(default)]
  pub is_positional: Option<bool>,
}

impl ParamSpec {
  pub fn is_flag(&self) -> bool {
    self.kind == "flag"
  }

  pub fn is_positional(&self) -> bool {
    self.is_positional.unwrap_or(false)
  }

  pub fn is_select(&self) -> bool {
    self.kind == "select"
  }

  /// Default value as stored in step parameters (flags use `"true"` / `""`).
  pub fn default_value(&self) -> String {
    if self.is_flag() {
      return match &self.default {
        Some(Value::Bool(true)) => "true".to_string(),
        _ => String::new(),
      };
    }
    match &self.default {
      Some(Value::String(value)) => value.clone(),
      Some(Value::Number(value)) => value.to_string(),
      Some(Value::Bool(value)) if *value => "true".to_string(),
      _ => String::new(),
    }
  }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommandSpec {
  pub id: String,
  pub name: String,
  #[serde(default)]
  pub description: String,
  #[serde(default)]
  pub description_cn: Option<String>,
  #[serde(default)]
  pub category: String,
  #[serde(default)]
  pub native: Option<bool>,
  #[serde(default)]
  pub plugin: Option<bool>,
  #[serde(default)]
  pub parameters: Vec<ParamSpec>,
}

impl CommandSpec {
  /// Native-app commands (chart/duckdb/batch flows) have no xan CLI equivalent.
  pub fn runnable_via_xan(&self) -> bool {
    !self.native.unwrap_or(false)
  }

  pub fn is_plugin(&self) -> bool {
    self.plugin.unwrap_or(false)
  }

  pub fn description_for(&self, zh: bool) -> &str {
    if zh {
      self
        .description_cn
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or(&self.description)
    } else {
      &self.description
    }
  }

  pub fn param(&self, name: &str) -> Option<&ParamSpec> {
    self.parameters.iter().find(|param| param.name == name)
  }

  /// Initial parameter map when a step is created from the palette.
  pub fn default_params(&self) -> BTreeMap<String, String> {
    self
      .parameters
      .iter()
      .map(|param| (param.name.clone(), param.default_value()))
      .collect()
  }

  /// Required parameters missing from `params` (flags never report missing).
  pub fn missing_required(&self, params: &BTreeMap<String, String>) -> Vec<String> {
    self
      .parameters
      .iter()
      .filter(|param| param.required && !param.is_flag())
      .filter(|param| {
        params
          .get(&param.name)
          .map(|value| value.trim().is_empty())
          .unwrap_or(true)
      })
      .map(|param| param.name.clone())
      .collect()
  }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct CommandCatalog {
  #[serde(default)]
  pub categories: Vec<String>,
  pub commands: Vec<CommandSpec>,
}

fn catalog() -> &'static CommandCatalog {
  static CATALOG: OnceLock<CommandCatalog> = OnceLock::new();
  CATALOG.get_or_init(|| {
    serde_json::from_str(COMMANDS_JSON).expect("embedded command catalog must be valid JSON")
  })
}

pub fn all_commands() -> &'static [CommandSpec] {
  &catalog().commands
}

pub fn categories() -> &'static [String] {
  &catalog().categories
}

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
  all_commands().iter().find(|command| command.id == id)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn embedded_catalog_keeps_expected_command_and_parameter_counts() {
    let commands = all_commands();
    assert_eq!(commands.len(), 61);
    let params: usize = commands
      .iter()
      .map(|command| command.parameters.len())
      .sum();
    assert_eq!(params, 446);
    assert!(categories().len() >= 10);
    let unique: std::collections::HashSet<&str> =
      commands.iter().map(|command| command.id.as_str()).collect();
    assert_eq!(unique.len(), commands.len());
  }

  #[test]
  fn filter_command_is_positional_and_defaults_are_typed() {
    let filter = find_command("filter").expect("filter command");
    let expression = filter.param("expression").expect("expression param");
    assert!(expression.is_positional());
    assert!(expression.required);
    assert_eq!(expression.default_value(), "");

    let sort = find_command("sort").expect("sort command");
    let reverse = sort.param("reverse").expect("reverse flag");
    assert!(reverse.is_flag());
    assert_eq!(reverse.default_value(), "");
    let select = sort.param("select").expect("select param");
    assert!(!select.is_positional());
    assert!(
      sort
        .missing_required(&sort.default_params())
        .contains(&"select".to_string())
    );
  }

  #[test]
  fn native_commands_are_marked_not_xan_runnable() {
    let chart = find_command("chart").expect("chart");
    assert!(!chart.runnable_via_xan());
    assert!(find_command("select").unwrap().runnable_via_xan());
  }
}
