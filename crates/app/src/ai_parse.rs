//! Parse the assistant's reply into display text plus structured xan command
//! calls. Mirrors the tolerant parser in `src/services/ai/api.ts`: valid JSON
//! code fences, numbered one-object-per-step blocks, plain arrays and objects
//! are all accepted, and malformed fences fall back to brace matching.

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AiCommandCall {
  pub command: String,
  pub parameters: BTreeMap<String, Value>,
  pub explanation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedAiResponse {
  /// Text shown in the chat bubble (content outside the command block).
  pub content: String,
  pub commands: Vec<AiCommandCall>,
  pub suggestion: Option<String>,
  pub clarification: Option<(String, Vec<String>)>,
}

#[derive(Default)]
struct ParsedParts {
  commands: Vec<AiCommandCall>,
  suggestion: Option<String>,
  clarification: Option<(String, Vec<String>)>,
}

impl ParsedParts {
  fn is_empty(&self) -> bool {
    self.commands.is_empty() && self.suggestion.is_none() && self.clarification.is_none()
  }
}

fn push_command(value: &Value, out: &mut ParsedParts) {
  let Some(command) = value.get("command").and_then(Value::as_str) else {
    return;
  };
  let command = command.trim();
  if command.is_empty() {
    return;
  }
  let parameters = value
    .get("parameters")
    .and_then(Value::as_object)
    .map(|map| {
      map
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
    })
    .unwrap_or_default();
  let explanation = value
    .get("explanation")
    .and_then(Value::as_str)
    .map(|text| text.trim().to_string())
    .filter(|text| !text.is_empty());
  out.commands.push(AiCommandCall {
    command: command.to_string(),
    parameters,
    explanation,
  });
}

fn absorb_commands(value: &Value, out: &mut ParsedParts) {
  match value {
    Value::Array(items) => {
      for item in items {
        absorb_commands(item, out);
      }
    }
    Value::Object(map) => {
      if let Some(suggestion) = map.get("suggestion").and_then(Value::as_str) {
        if !suggestion.trim().is_empty() {
          out.suggestion = Some(suggestion.trim().to_string());
        }
      }
      if let Some(clarification) = map.get("clarification").and_then(Value::as_str) {
        if !clarification.trim().is_empty() {
          let options = map
            .get("clarificationOptions")
            .and_then(Value::as_array)
            .map(|items| {
              items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
            })
            .unwrap_or_default();
          out.clarification = Some((clarification.trim().to_string(), options));
        }
      }
      if let Some(commands) = map.get("commands") {
        absorb_commands(commands, out);
      } else if map.contains_key("command") {
        push_command(value, out);
      }
    }
    _ => {}
  }
}

fn absorb_json(text: &str, out: &mut ParsedParts) -> bool {
  let Ok(value) = serde_json::from_str::<Value>(text.trim()) else {
    return false;
  };
  absorb_commands(&value, out);
  true
}

/// Parse every balanced top-level `{...}` object in `text`, tolerating the
/// numbered list format (`1. {...}\n2. {...}`). Returns the byte offset just
/// after the last parsed object.
fn scan_objects(text: &str, out: &mut ParsedParts) -> Option<usize> {
  let bytes = text.as_bytes();
  let mut cursor = 0usize;
  let mut last_end = None;
  while cursor < bytes.len() {
    let Some(rel) = text[cursor..].find('{') else {
      break;
    };
    let start = cursor + rel;
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut end = None;
    for (offset, ch) in text[start..].char_indices() {
      if in_string {
        if escaped {
          escaped = false;
        } else if ch == '\\' {
          escaped = true;
        } else if ch == '"' {
          in_string = false;
        }
        continue;
      }
      match ch {
        '"' => in_string = true,
        '{' => depth += 1,
        '}' => {
          depth -= 1;
          if depth == 0 {
            end = Some(start + offset + 1);
            break;
          }
        }
        _ => {}
      }
    }
    let Some(end) = end else {
      break;
    };
    if let Ok(value) = serde_json::from_str::<Value>(&text[start..end]) {
      absorb_commands(&value, out);
      last_end = Some(end);
    }
    cursor = end;
  }
  last_end
}

fn parse_json_block(block: &str, out: &mut ParsedParts) -> bool {
  let before = out.commands.len();
  let had_suggestion = out.suggestion.is_some();
  let had_clarification = out.clarification.is_some();
  if !absorb_json(block, out) {
    scan_objects(block, out);
  }
  out.commands.len() != before
    || out.suggestion.is_some() != had_suggestion
    || out.clarification.is_some() != had_clarification
}

pub fn parse_ai_response(content: &str) -> ParsedAiResponse {
  let mut parts = ParsedParts::default();
  let mut cursor = 0usize;
  let mut last_fence_end = 0usize;
  let mut saw_fence = false;
  while let Some(rel) = content[cursor..].find("```json") {
    let marker_start = cursor + rel;
    let body_start = content[marker_start + "```json".len()..]
      .find('\n')
      .map(|offset| marker_start + "```json".len() + offset + 1)
      .unwrap_or(marker_start + "```json".len());
    let Some(close_rel) = content[body_start..].find("```") else {
      break;
    };
    let body_end = body_start + close_rel;
    parse_json_block(&content[body_start..body_end], &mut parts);
    last_fence_end = body_end + 3;
    saw_fence = true;
    cursor = last_fence_end;
  }

  if !parts.commands.is_empty() || parts.suggestion.is_some() || parts.clarification.is_some() {
    let remaining = content[last_fence_end.min(content.len())..].trim().to_string();
    return ParsedAiResponse {
      content: remaining,
      commands: parts.commands,
      suggestion: parts.suggestion,
      clarification: parts.clarification,
    };
  }

  // No fenced commands: accept plain numbered JSON steps outside fences, but
  // never strip a fence that only carried something else.
  let search_from = if saw_fence { last_fence_end } else { 0 };
  let rest = &content[search_from.min(content.len())..];
  let mut numbered = ParsedParts::default();
  if let Some(end) = scan_objects(rest, &mut numbered) {
    if !numbered.commands.is_empty() {
      let remaining = rest[end.min(rest.len())..].trim().to_string();
      return ParsedAiResponse {
        content: remaining,
        commands: numbered.commands,
        suggestion: numbered.suggestion,
        clarification: numbered.clarification,
      };
    }
  }
  if !numbered.is_empty() {
    return ParsedAiResponse {
      content: content[..search_from.min(content.len())].trim().to_string(),
      commands: numbered.commands,
      suggestion: numbered.suggestion,
      clarification: numbered.clarification,
    };
  }

  ParsedAiResponse {
    content: content.trim().to_string(),
    ..Default::default()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parses_single_fenced_command_and_keeps_trailing_text() {
    let raw = "先筛选销售额\n```json\n{\"command\":\"search\",\"parameters\":{\"select\":\"地区\",\"exact\":true,\"pattern\":\"华东\"},\"explanation\":\"筛选华东\"}\n```\n完成";
    let parsed = parse_ai_response(raw);
    assert_eq!(parsed.commands.len(), 1);
    assert_eq!(parsed.commands[0].command, "search");
    assert_eq!(
      parsed.commands[0].parameters.get("pattern"),
      Some(&Value::String("华东".into()))
    );
    assert_eq!(parsed.commands[0].explanation.as_deref(), Some("筛选华东"));
    assert_eq!(parsed.content, "完成");
  }

  #[test]
  fn parses_numbered_objects_inside_one_fence() {
    let raw = "```json\n1. {\n  \"command\": \"dedup\",\n  \"parameters\": {\"select\": \"id\"},\n  \"explanation\": \"去重\"\n}\n2. {\n  \"command\": \"sort\",\n  \"parameters\": {\"select\": \"amount\", \"reverse\": true},\n  \"explanation\": \"降序\"\n}\n```";
    let parsed = parse_ai_response(raw);
    assert_eq!(parsed.commands.len(), 2);
    assert_eq!(parsed.commands[0].command, "dedup");
    assert_eq!(parsed.commands[1].command, "sort");
    assert_eq!(parsed.content, "");
  }

  #[test]
  fn reads_suggestion_commands_and_clarification() {
    let raw = "```json\n{\"suggestion\":\"将 date 按 - 拆分取第 2 个\",\"commands\":[{\"command\":\"map\",\"parameters\":{\"expression\":\"col(\\\"date\\\").split(\\\"-\\\")[1]\"}}]}\n```";
    let parsed = parse_ai_response(raw);
    assert_eq!(parsed.suggestion.as_deref(), Some("将 date 按 - 拆分取第 2 个"));
    assert_eq!(parsed.commands.len(), 1);
    assert_eq!(parsed.commands[0].command, "map");

    let clarify = parse_ai_response(
      "```json\n{\"clarification\":\"您想统计什么?\",\"clarificationOptions\":[\"计数\",\"求和\"]}\n```",
    );
    assert_eq!(
      clarify.clarification,
      Some(("您想统计什么?".to_string(), vec!["计数".to_string(), "求和".to_string()]))
    );

    let plain = parse_ai_response("这是一段普通回答");
    assert!(plain.commands.is_empty());
    assert_eq!(plain.content, "这是一段普通回答");
  }

  #[test]
  fn malformed_fence_falls_back_to_brace_matching() {
    let raw = "```json\n1. {\"command\":\"filter\",\"parameters\":{\"expression\":\"col(\\\"age\\\") > 30\"}} trailing\n```";
    let parsed = parse_ai_response(raw);
    assert_eq!(parsed.commands.len(), 1);
    assert_eq!(parsed.commands[0].command, "filter");
  }

  #[test]
  fn plain_numbered_objects_without_fence_are_parsed() {
    let raw = "1. {\"command\":\"select\",\"parameters\":{\"select\":\"id,name\"}}\n2. {\"command\":\"head\",\"parameters\":{\"limit\":10}}\n说明文字";
    let parsed = parse_ai_response(raw);
    assert_eq!(parsed.commands.len(), 2);
    assert_eq!(parsed.commands[1].command, "head");
    assert_eq!(parsed.content, "说明文字");
  }
}