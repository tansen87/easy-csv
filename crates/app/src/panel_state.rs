//! Remembered dock layout (bottom dock open/height/maximized and the active
//! right-side view panel), stored in `data/panel-state.json`.

use serde_json::{Value, json};

use crate::workbench::ViewPanel;

#[derive(Clone, Debug, PartialEq)]
pub struct PanelState {
  pub dock_open: bool,
  pub dock_height: f32,
  pub dock_maximized: bool,
  pub view_panel: Option<ViewPanel>,
  pub view_width: f32,
}

impl Default for PanelState {
  fn default() -> Self {
    PanelState {
      dock_open: true,
      dock_height: 260.0,
      dock_maximized: false,
      view_panel: None,
      view_width: 320.0,
    }
  }
}

fn view_panel_id(panel: ViewPanel) -> &'static str {
  match panel {
    ViewPanel::Profile => "profile",
    ViewPanel::Versions => "versions",
    ViewPanel::Lineage => "lineage",
    ViewPanel::Variables => "variables",
    ViewPanel::Ai => "ai",
  }
}

fn parse_view_panel(value: &str) -> Option<ViewPanel> {
  match value {
    "profile" => Some(ViewPanel::Profile),
    "versions" => Some(ViewPanel::Versions),
    "lineage" => Some(ViewPanel::Lineage),
    "variables" => Some(ViewPanel::Variables),
    "ai" => Some(ViewPanel::Ai),
    _ => None,
  }
}

fn store_path() -> std::path::PathBuf {
  easycsv_core::config::get_resources_dir()
    .join("data")
    .join("panel-state.json")
}

pub fn parse(text: &str) -> PanelState {
  let mut state = PanelState::default();
  let Ok(value) = serde_json::from_str::<Value>(text) else {
    return state;
  };
  if let Some(bottom) = value.get("bottomDock") {
    if let Some(open) = bottom.get("open").and_then(Value::as_bool) {
      state.dock_open = open;
    }
    if let Some(height) = bottom.get("height").and_then(Value::as_f64) {
      state.dock_height = (height as f32).clamp(160.0, 900.0);
    }
    if let Some(maximized) = bottom.get("maximized").and_then(Value::as_bool) {
      state.dock_maximized = maximized;
    }
  }
  if let Some(panel) = value
    .get("viewDock")
    .and_then(|dock| dock.get("panel"))
    .and_then(Value::as_str)
  {
    state.view_panel = parse_view_panel(panel);
  }
  if let Some(width) = value
    .get("viewDock")
    .and_then(|dock| dock.get("width"))
    .and_then(Value::as_f64)
  {
    state.view_width = (width as f32).clamp(280.0, 420.0);
  }
  state
}

pub fn serialize(state: &PanelState) -> String {
  let value = json!({
    "bottomDock": {
      "open": state.dock_open,
      "height": state.dock_height.round(),
      "maximized": state.dock_maximized,
    },
    "viewDock": {
      "panel": state.view_panel.map(view_panel_id),
      "width": state.view_width.round(),
    },
  });
  serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
}

pub fn load() -> PanelState {
  let Ok(text) = std::fs::read_to_string(store_path()) else {
    return PanelState::default();
  };
  parse(&text)
}

pub fn save(state: &PanelState) {
  let path = store_path();
  if let Some(parent) = path.parent() {
    let _ = std::fs::create_dir_all(parent);
  }
  let _ = std::fs::write(path, serialize(state));
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn round_trip_panel_state() {
    let state = PanelState {
      dock_open: false,
      dock_height: 340.0,
      dock_maximized: true,
      view_panel: Some(ViewPanel::Variables),
      view_width: 384.0,
    };
    let text = serialize(&state);
    let parsed = parse(&text);
    assert!(!parsed.dock_open);
    assert_eq!(parsed.dock_height, 340.0);
    assert!(parsed.dock_maximized);
    assert_eq!(parsed.view_panel, Some(ViewPanel::Variables));
    assert_eq!(parsed.view_width, 384.0);
  }

  #[test]
  fn malformed_json_falls_back_to_defaults() {
    let parsed = parse("not-json");
    assert_eq!(parsed, PanelState::default());
  }
}