//! Design 083 native port: one registry for rebindable app shortcuts.
//!
//! Combos are platform-neutral strings such as `Mod+O` / `Alt+Q`. The JSON
//! blob lives in `AppConfig.shortcuts`; unknown ids are dropped, missing ids
//! fall back to defaults and malformed values fall back to the whole default
//! table (mirrors the legacy `mergeShortcuts` contract).

use cpui::{Key, KeyCode, Shortcut};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShortcutAction {
  OpenFile,
  OpenNewTab,
  SavePipeline,
  ImportPipeline,
  ExportPipeline,
  Undo,
  Redo,
  Execute,
  OpenTemplates,
  CommandPalette,
  ToggleLogs,
  ToggleResults,
  ToggleAi,
}

impl ShortcutAction {
  pub const ALL: [ShortcutAction; 13] = [
    ShortcutAction::OpenFile,
    ShortcutAction::OpenNewTab,
    ShortcutAction::SavePipeline,
    ShortcutAction::ImportPipeline,
    ShortcutAction::ExportPipeline,
    ShortcutAction::Undo,
    ShortcutAction::Redo,
    ShortcutAction::Execute,
    ShortcutAction::OpenTemplates,
    ShortcutAction::CommandPalette,
    ShortcutAction::ToggleLogs,
    ShortcutAction::ToggleResults,
    ShortcutAction::ToggleAi,
  ];

  pub const COUNT: usize = 13;

  pub fn index(self) -> usize {
    ShortcutAction::ALL
      .iter()
      .position(|action| *action == self)
      .unwrap_or(0)
  }

  pub fn id(self) -> &'static str {
    match self {
      ShortcutAction::OpenFile => "openFile",
      ShortcutAction::OpenNewTab => "openNewTab",
      ShortcutAction::SavePipeline => "savePipeline",
      ShortcutAction::ImportPipeline => "importPipeline",
      ShortcutAction::ExportPipeline => "exportPipeline",
      ShortcutAction::Undo => "undo",
      ShortcutAction::Redo => "redo",
      ShortcutAction::Execute => "execute",
      ShortcutAction::OpenTemplates => "openTemplates",
      ShortcutAction::CommandPalette => "commandPalette",
      ShortcutAction::ToggleLogs => "toggleLogs",
      ShortcutAction::ToggleResults => "toggleResults",
      ShortcutAction::ToggleAi => "toggleAI",
    }
  }

  pub fn default_combo(self) -> &'static str {
    match self {
      ShortcutAction::OpenFile => "Mod+O",
      ShortcutAction::OpenNewTab => "Mod+N",
      ShortcutAction::SavePipeline => "Mod+S",
      ShortcutAction::ImportPipeline => "Mod+I",
      ShortcutAction::ExportPipeline => "Mod+E",
      ShortcutAction::Undo => "Mod+Z",
      ShortcutAction::Redo => "Mod+Y",
      ShortcutAction::Execute => "Mod+R",
      ShortcutAction::OpenTemplates => "Mod+T",
      ShortcutAction::CommandPalette => "Mod+F",
      ShortcutAction::ToggleLogs => "Alt+Q",
      ShortcutAction::ToggleResults => "Alt+R",
      ShortcutAction::ToggleAi => "Alt+A",
    }
  }

  pub fn title_key(self) -> &'static str {
    match self {
      ShortcutAction::OpenFile => "shortcut_action_open_file",
      ShortcutAction::OpenNewTab => "shortcut_action_open_new_tab",
      ShortcutAction::SavePipeline => "shortcut_action_save_pipeline",
      ShortcutAction::ImportPipeline => "shortcut_action_import_pipeline",
      ShortcutAction::ExportPipeline => "shortcut_action_export_pipeline",
      ShortcutAction::Undo => "shortcut_action_undo",
      ShortcutAction::Redo => "shortcut_action_redo",
      ShortcutAction::Execute => "shortcut_action_execute",
      ShortcutAction::OpenTemplates => "shortcut_action_open_templates",
      ShortcutAction::CommandPalette => "shortcut_action_command_palette",
      ShortcutAction::ToggleLogs => "shortcut_action_toggle_logs",
      ShortcutAction::ToggleResults => "shortcut_action_toggle_results",
      ShortcutAction::ToggleAi => "shortcut_action_toggle_ai",
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutMap {
  values: [String; ShortcutAction::COUNT],
}

impl Default for ShortcutMap {
  fn default() -> Self {
    ShortcutMap {
      values: std::array::from_fn(|index| ShortcutAction::ALL[index].default_combo().to_string()),
    }
  }
}

impl ShortcutMap {
  pub fn from_json(raw: Option<&str>) -> Self {
    let mut map = ShortcutMap::default();
    let Some(raw) = raw.filter(|text| !text.trim().is_empty()) else {
      return map;
    };
    let Ok(serde_json::Value::Object(object)) = serde_json::from_str::<serde_json::Value>(raw)
    else {
      return map;
    };
    for action in ShortcutAction::ALL {
      if let Some(value) = object.get(action.id()).and_then(|v| v.as_str()) {
        if !value.is_empty() {
          map.values[action.index()] = value.to_string();
        }
      }
    }
    map
  }

  pub fn to_json(&self) -> String {
    let mut object = serde_json::Map::new();
    for action in ShortcutAction::ALL {
      object.insert(
        action.id().to_string(),
        serde_json::Value::String(self.get(action).to_string()),
      );
    }
    serde_json::Value::Object(object).to_string()
  }

  pub fn get(&self, action: ShortcutAction) -> &str {
    &self.values[action.index()]
  }

  pub fn set(&mut self, action: ShortcutAction, combo: String) {
    self.values[action.index()] = combo;
  }

  pub fn reset_defaults(&mut self) {
    *self = ShortcutMap::default();
  }

  pub fn differs_from_default(&self) -> bool {
    ShortcutAction::ALL.iter().any(|action| {
      !self
        .get(*action)
        .eq_ignore_ascii_case(action.default_combo())
    })
  }

  pub fn conflict(&self, combo: &str, exclude: ShortcutAction) -> Option<ShortcutAction> {
    ShortcutAction::ALL
      .into_iter()
      .find(|action| *action != exclude && self.get(*action).eq_ignore_ascii_case(combo))
  }
}

fn named_key_combo(key: Key) -> &'static str {
  match key {
    Key::Backspace => "Backspace",
    Key::Delete => "Delete",
    Key::Insert => "Insert",
    Key::Left => "ArrowLeft",
    Key::Right => "ArrowRight",
    Key::Up => "ArrowUp",
    Key::Down => "ArrowDown",
    Key::Home => "Home",
    Key::End => "End",
    Key::PageUp => "PageUp",
    Key::PageDown => "PageDown",
    Key::Enter => "Enter",
    Key::Tab => "Tab",
    Key::Space => "Space",
    Key::Escape => "Escape",
    Key::F1 => "F1",
    Key::F2 => "F2",
    Key::F3 => "F3",
    Key::F4 => "F4",
    Key::F5 => "F5",
    Key::F6 => "F6",
    Key::F7 => "F7",
    Key::F8 => "F8",
    Key::F9 => "F9",
    Key::F10 => "F10",
    Key::F11 => "F11",
    Key::F12 => "F12",
    _ => "",
  }
}

/// Converts a CPUI key press into the stored combo format, or `None` for keys
/// the registry cannot express (editing pseudo-keys, unknown named keys).
pub fn combo_from_shortcut(shortcut: Shortcut) -> Option<String> {
  let key = match shortcut.key {
    KeyCode::Char(ch) => ch.to_ascii_uppercase().to_string(),
    KeyCode::Named(named) => {
      let label = named_key_combo(named);
      if label.is_empty() {
        return None;
      }
      label.to_string()
    }
  };
  let mut parts: Vec<String> = Vec::new();
  if shortcut.mods.cmd || shortcut.mods.ctrl {
    parts.push("Mod".to_string());
  }
  if shortcut.mods.alt {
    parts.push("Alt".to_string());
  }
  if shortcut.mods.shift {
    parts.push("Shift".to_string());
  }
  parts.push(key);
  Some(parts.join("+"))
}

/// Parses a stored combo into the CPUI shortcut used by `ui.shortcut_pressed`.
pub fn combo_to_shortcut(combo: &str) -> Option<Shortcut> {
  let mut parts: Vec<&str> = combo.split('+').filter(|part| !part.is_empty()).collect();
  let key = parts.pop()?;
  let mut parse = Vec::new();
  for modifier in parts {
    match modifier.to_ascii_lowercase().as_str() {
      "mod" => parse.push("mod".to_string()),
      "alt" => parse.push("alt".to_string()),
      "shift" => parse.push("shift".to_string()),
      _ => return None,
    }
  }
  let key_lower = key.to_ascii_lowercase();
  let parsed_key = match key_lower.as_str() {
    "arrowup" => "up".to_string(),
    "arrowdown" => "down".to_string(),
    "arrowleft" => "left".to_string(),
    "arrowright" => "right".to_string(),
    "delete" | "del" => "delete".to_string(),
    "insert" => "insert".to_string(),
    "escape" | "esc" => "escape".to_string(),
    "space" | " " => "space".to_string(),
    "enter" | "return" => "enter".to_string(),
    "tab" => "tab".to_string(),
    "backspace" => "backspace".to_string(),
    "home" => "home".to_string(),
    "end" => "end".to_string(),
    "pageup" => "pageup".to_string(),
    "pagedown" => "pagedown".to_string(),
    other if other.starts_with('f') && other.len() <= 3 => other.to_string(),
    other if other.chars().count() == 1 => other.to_string(),
    _ => return None,
  };
  parse.push(parsed_key);
  Shortcut::parse(&parse.join("-"))
}

/// A binding must contain Mod or Alt, or be a bare F1–F12 key.
pub fn is_usable_combo(combo: &str) -> bool {
  let mut parts: Vec<&str> = combo.split('+').filter(|part| !part.is_empty()).collect();
  let Some(key) = parts.pop() else {
    return false;
  };
  if key.len() >= 2 && key.starts_with('F') && key[1..].chars().all(|ch| ch.is_ascii_digit()) {
    return true;
  }
  parts
    .iter()
    .any(|part| part.eq_ignore_ascii_case("Mod") || part.eq_ignore_ascii_case("Alt"))
}

/// Readable keycap tokens (`Mod+O` → `["Ctrl", "O"]`).
pub fn combo_tokens(combo: &str) -> Vec<String> {
  let mod_label = if cfg!(target_os = "macos") {
    "Cmd"
  } else {
    "Ctrl"
  };
  combo
    .split('+')
    .map(|part| match part {
      "Mod" => mod_label.to_string(),
      "ArrowUp" => "↑".to_string(),
      "ArrowDown" => "↓".to_string(),
      "ArrowLeft" => "←".to_string(),
      "ArrowRight" => "→".to_string(),
      "Escape" => "Esc".to_string(),
      "Delete" => "Del".to_string(),
      other => other.to_string(),
    })
    .collect()
}

pub fn combo_label(combo: &str) -> String {
  combo_tokens(combo).join("+")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn defaults_match_design_083() {
    assert_eq!(ShortcutAction::ALL.len(), 13);
    assert_eq!(
      ShortcutMap::default().get(ShortcutAction::OpenFile),
      "Mod+O"
    );
    assert_eq!(
      ShortcutMap::default().get(ShortcutAction::CommandPalette),
      "Mod+F"
    );
    assert!(!ShortcutMap::default().differs_from_default());
  }

  #[test]
  fn merge_drops_unknown_ids_and_falls_back_for_bad_blobs() {
    let map = ShortcutMap::from_json(Some(r#"{"openFile":"Mod+Shift+O","unknown":"X","undo":5}"#));
    assert_eq!(map.get(ShortcutAction::OpenFile), "Mod+Shift+O");
    assert_eq!(map.get(ShortcutAction::Undo), "Mod+Z");
    let broken = ShortcutMap::from_json(Some("not json"));
    assert_eq!(broken, ShortcutMap::default());
  }

  #[test]
  fn json_round_trip_preserves_custom_bindings() {
    let mut map = ShortcutMap::default();
    map.set(ShortcutAction::ToggleLogs, "Alt+L".to_string());
    let parsed = ShortcutMap::from_json(Some(&map.to_json()));
    assert_eq!(parsed.get(ShortcutAction::ToggleLogs), "Alt+L");
    assert!(parsed.differs_from_default());
  }

  #[test]
  fn validation_rejects_bare_letters_and_finds_conflicts() {
    assert!(!is_usable_combo("A"));
    assert!(!is_usable_combo("Shift+A"));
    assert!(is_usable_combo("Mod+A"));
    assert!(is_usable_combo("Alt+Q"));
    assert!(is_usable_combo("F5"));
    let map = ShortcutMap::default();
    assert_eq!(
      map.conflict("Mod+O", ShortcutAction::Undo),
      Some(ShortcutAction::OpenFile)
    );
    assert_eq!(map.conflict("Mod+O", ShortcutAction::OpenFile), None);
  }

  #[test]
  fn combo_and_cpui_shortcut_round_trip() {
    for action in ShortcutAction::ALL {
      let combo = action.default_combo();
      let parsed = combo_to_shortcut(combo).unwrap_or_else(|| panic!("parse {combo}"));
      let back = combo_from_shortcut(parsed).unwrap_or_else(|| panic!("format {combo}"));
      assert_eq!(back, combo);
    }
    let esc = combo_to_shortcut("Mod+ArrowUp").unwrap();
    assert_eq!(esc, Shortcut::command(Key::Up));
  }
}
