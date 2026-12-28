//! Native expression editor shared logic + dialog (design 056/ExpressionEditor).
//!
//! CPUI's text input supports byte-range background highlights and caret
//! selection; the dialog pairs that with the legacy xan function catalog,
//! prefix completion, function signature strip and column suggestions.

pub mod chrome;
pub mod duckdb;
pub mod duckdb_data;
pub mod editor;
pub mod functions;
pub mod overlay;

pub use duckdb::{
  DUCKDB_SQL_DIALOG_KEY, DuckdbSqlAction, DuckdbSqlEditorState, DuckdbSqlTarget,
  render_duckdb_sql_dialog,
};
pub use editor::{
  EXPRESSION_DIALOG_KEY, ExpressionDialogAction, ExpressionEditorState, ExpressionTarget,
  render_expression_dialog,
};
pub use functions::{FunctionSpec, XAN_FUNCTIONS, XAN_KEYWORDS};
pub use overlay::{EXPR_PAINT_TAG, SQL_PAINT_TAG, paint_expression_overlay, paint_sql_overlay};

use std::ops::Range;

use cpui::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
  Keyword,
  Function,
  String,
  Number,
  Operator,
  Column,
  Comment,
  Whitespace,
  Punctuation,
  Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
  pub kind: TokenKind,
  pub start: usize,
  pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestionKind {
  Function,
  Keyword,
  Column,
  Operator,
}

impl SuggestionKind {
  pub fn code(self) -> &'static str {
    match self {
      SuggestionKind::Function => "fn",
      SuggestionKind::Keyword => "kw",
      SuggestionKind::Column => "col",
      SuggestionKind::Operator => "op",
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
  pub label: String,
  pub value: String,
  pub kind: SuggestionKind,
  pub description: String,
  pub params: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
  pub items: Vec<Suggestion>,
  pub start: usize,
  pub end: usize,
}

pub fn function_by_name(name: &str) -> Option<&'static FunctionSpec> {
  XAN_FUNCTIONS
    .iter()
    .find(|spec| spec.name.eq_ignore_ascii_case(name))
}

#[allow(dead_code)]
pub fn function_signature(spec: &FunctionSpec) -> String {
  format!("{}({})", spec.name, spec.params.join(", "))
}

/// Tokenizes a xan expression into byte ranges covering the whole input.
pub fn tokenize(expression: &str) -> Vec<Token> {
  let bytes = expression.as_bytes();
  let len = bytes.len();
  let mut tokens = Vec::new();
  let mut i = 0;
  while i < len {
    let ch = expression[i..].chars().next().unwrap_or('\0');
    let ch_len = ch.len_utf8();

    if ch.is_whitespace() {
      let start = i;
      while i < len {
        let c = expression[i..].chars().next().unwrap_or('\0');
        if !c.is_whitespace() {
          break;
        }
        i += c.len_utf8();
      }
      tokens.push(Token {
        kind: TokenKind::Whitespace,
        start,
        end: i,
      });
      continue;
    }

    if ch == '#' {
      let start = i;
      while i < len && bytes[i] != b'\n' {
        i += 1;
      }
      tokens.push(Token {
        kind: TokenKind::Comment,
        start,
        end: i,
      });
      continue;
    }

    if ch == '"' || ch == '\'' || ch == '`' {
      let quote = ch;
      let start = i;
      i += ch_len;
      while i < len {
        let c = expression[i..].chars().next().unwrap_or('\0');
        if c == '\\' {
          i += 1;
          if i < len {
            let escaped = expression[i..].chars().next().unwrap_or('\0');
            i += escaped.len_utf8();
          }
          continue;
        }
        i += c.len_utf8();
        if c == quote {
          break;
        }
      }
      tokens.push(Token {
        kind: TokenKind::String,
        start,
        end: i,
      });
      continue;
    }

    if ch == 'b' && i + 1 < len && matches!(bytes[i + 1], b'"' | b'\'' | b'`') {
      let quote = bytes[i + 1] as char;
      let start = i;
      i += 2;
      while i < len {
        let c = expression[i..].chars().next().unwrap_or('\0');
        if c == '\\' {
          i += 1;
          if i < len {
            let escaped = expression[i..].chars().next().unwrap_or('\0');
            i += escaped.len_utf8();
          }
          continue;
        }
        i += c.len_utf8();
        if c == quote {
          break;
        }
      }
      tokens.push(Token {
        kind: TokenKind::String,
        start,
        end: i,
      });
      continue;
    }

    let next_is_digit = expression[i + ch_len..]
      .chars()
      .next()
      .is_some_and(|c| c.is_ascii_digit());
    if ch.is_ascii_digit() || (ch == '.' && next_is_digit) {
      let start = i;
      while i < len && (bytes[i].is_ascii_digit() || matches!(bytes[i], b'_' | b'.')) {
        i += 1;
      }
      if i < len && matches!(bytes[i], b'e' | b'E') {
        let mut look = i + 1;
        if look < len && matches!(bytes[look], b'+' | b'-') {
          look += 1;
        }
        let digits_start = look;
        while look < len && bytes[look].is_ascii_digit() {
          look += 1;
        }
        if look > digits_start {
          i = look;
        }
      }
      tokens.push(Token {
        kind: TokenKind::Number,
        start,
        end: i,
      });
      continue;
    }

    if ch.is_ascii_alphabetic() || matches!(ch, '_' | '$' | '@' | '?') {
      let start = i;
      let has_at = ch == '@';
      if has_at || ch == '?' {
        i += 1;
      }
      while i < len && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'$')) {
        i += 1;
      }
      if i < len && bytes[i] == b'?' && !has_at {
        i += 1;
      }
      let word = &expression[start..i];
      let kind = if has_at || word.ends_with('?') {
        TokenKind::Column
      } else if XAN_KEYWORDS.contains(&word) {
        TokenKind::Keyword
      } else if i < len && bytes[i] == b'(' {
        TokenKind::Function
      } else {
        TokenKind::Column
      };
      tokens.push(Token {
        kind,
        start,
        end: i,
      });
      continue;
    }

    if ch == '/' {
      let start = i;
      i += 1;
      while i < len && bytes[i] != b'/' {
        if bytes[i] == b'\\' {
          i += 1;
        }
        if i < len {
          i += 1;
        }
      }
      if i < len {
        i += 1;
      }
      while i < len && matches!(bytes[i], b'i' | b'm' | b's') {
        i += 1;
      }
      tokens.push(Token {
        kind: TokenKind::String,
        start,
        end: i,
      });
      continue;
    }

    if "+-*%=<>!&|^?:.".contains(ch) {
      let start = i;
      if i + 1 < len {
        let two = &expression[i..i + 2];
        if ["==", "!=", "<=", ">=", "&&", "||", "**", "..", "++", "//"].contains(&two) {
          i += 2;
        } else {
          i += ch_len;
        }
      } else {
        i += ch_len;
      }
      tokens.push(Token {
        kind: TokenKind::Operator,
        start,
        end: i,
      });
      continue;
    }

    let kind = if "()[]{},;".contains(ch) {
      TokenKind::Punctuation
    } else {
      TokenKind::Unknown
    };
    tokens.push(Token {
      kind,
      start: i,
      end: i + ch_len,
    });
    i += ch_len;
  }
  tokens
}

pub fn highlight_ranges(expression: &str, theme: &Theme) -> Vec<(Range<usize>, cpui::Color)> {
  tokenize(expression)
    .into_iter()
    .filter_map(|token| {
      let color = match token.kind {
        TokenKind::Keyword => theme.accent.alpha(0.28),
        TokenKind::Function => theme.success.alpha(0.26),
        TokenKind::String => theme.warning.alpha(0.30),
        TokenKind::Number => theme.warning.alpha(0.22),
        TokenKind::Comment => theme.muted.alpha(0.70),
        TokenKind::Column => theme.selection.alpha(0.90),
        TokenKind::Operator => theme.danger.alpha(0.18),
        TokenKind::Unknown => theme.danger.alpha(0.18),
        TokenKind::Whitespace | TokenKind::Punctuation => return None,
      };
      Some((token.start..token.end, color))
    })
    .collect()
}

fn keyword_suggestions() -> Vec<Suggestion> {
  vec![
    ("true", "true", "Boolean true"),
    ("false", "false", "Boolean false"),
    ("null", "null", "Null value"),
    ("as", "as ", "Alias expression"),
    ("if", "if ", "Conditional"),
    ("else", "else ", "Else branch"),
    ("and", "and ", "Logical AND"),
    ("or", "or ", "Logical OR"),
    ("not", "not ", "Logical NOT"),
    ("in", "in ", "Membership test"),
    ("is", "is ", "Identity test"),
  ]
  .into_iter()
  .map(|(label, value, description)| Suggestion {
    label: label.to_string(),
    value: value.to_string(),
    kind: SuggestionKind::Keyword,
    description: description.to_string(),
    params: &[],
  })
  .collect()
}

fn operator_suggestions() -> Vec<Suggestion> {
  [
    ("==", "== ", "Equal"),
    ("!=", "!= ", "Not equal"),
    ("<", "< ", "Less than"),
    (">", "> ", "Greater than"),
    ("<=", "<= ", "Less than or equal"),
    (">=", ">= ", "Greater than or equal"),
    ("&&", "&& ", "Logical AND"),
    ("||", "|| ", "Logical OR"),
    ("++", "++ ", "String concatenation"),
    ("..", ".. ", "Range"),
    ("|", "| ", "Pipeline"),
    ("?", "?", "Unsure identifier"),
  ]
  .into_iter()
  .map(|(label, value, description)| Suggestion {
    label: label.to_string(),
    value: value.to_string(),
    kind: SuggestionKind::Operator,
    description: description.to_string(),
    params: &[],
  })
  .collect()
}

/// Prefix completion for the word under `position` (byte offset). Empty word
/// yields no suggestions, matching the legacy ExpressionEditor component.
pub fn completion(expression: &str, position: usize, columns: &[String]) -> Completion {
  let position = position.min(expression.len());
  let mut start = position;
  while start > 0 {
    let ch = expression[..start].chars().next_back().unwrap_or('\0');
    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$' | '@') {
      start -= ch.len_utf8();
    } else {
      break;
    }
  }
  let end = position;
  let word = expression[start..end].to_ascii_lowercase();
  if word.is_empty() || word.starts_with(|ch: char| ch.is_ascii_digit()) {
    return Completion {
      items: Vec::new(),
      start,
      end,
    };
  }

  let mut items: Vec<Suggestion> = Vec::new();
  for spec in XAN_FUNCTIONS {
    if spec.name.to_ascii_lowercase().starts_with(&word) {
      items.push(Suggestion {
        label: spec.name.to_string(),
        value: format!("{}(", spec.name),
        kind: SuggestionKind::Function,
        description: spec.description.to_string(),
        params: spec.params,
      });
    }
  }
  items.extend(
    keyword_suggestions()
      .into_iter()
      .filter(|item| item.label.starts_with(&word)),
  );
  items.extend(
    operator_suggestions()
      .into_iter()
      .filter(|item| item.label.starts_with(&word)),
  );
  for column in columns {
    if column.to_ascii_lowercase().starts_with(&word) {
      items.push(Suggestion {
        label: column.clone(),
        value: column.clone(),
        kind: SuggestionKind::Column,
        description: String::new(),
        params: &[],
      });
    }
  }
  items.sort_by(|a, b| {
    let rank = |kind: SuggestionKind| match kind {
      SuggestionKind::Function => 0,
      SuggestionKind::Keyword => 1,
      SuggestionKind::Column => 2,
      SuggestionKind::Operator => 3,
    };
    rank(a.kind)
      .cmp(&rank(b.kind))
      .then_with(|| a.label.cmp(&b.label))
  });
  let mut seen = std::collections::HashSet::new();
  items.retain(|item| seen.insert(item.label.clone()));
  items.truncate(20);
  Completion { items, start, end }
}

pub fn insert_completion(expression: &str, start: usize, end: usize, value: &str) -> String {
  let mut next = String::with_capacity(expression.len() + value.len());
  next.push_str(&expression[..start.min(expression.len())]);
  next.push_str(value);
  next.push_str(&expression[end.min(expression.len())..]);
  next
}

/// Returns `(function_name, parameter_index)` for an unmatched call before the
/// cursor, so the dialog can show the signature and highlight the argument.
pub fn detect_function_context(expression: &str, cursor: usize) -> Option<(String, usize)> {
  let upto = &expression[..cursor.min(expression.len())];
  let mut stack: Vec<(String, usize)> = Vec::new();
  let mut word = String::new();
  for ch in upto.chars() {
    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$') {
      word.push(ch);
      continue;
    }
    match ch {
      '(' => {
        let name = std::mem::take(&mut word);
        stack.push((name, 0));
      }
      ',' => {
        if let Some((_, index)) = stack.last_mut() {
          *index += 1;
        }
        word.clear();
      }
      ')' => {
        stack.pop();
        word.clear();
      }
      _ => word.clear(),
    }
  }
  stack.last().filter(|(name, _)| !name.is_empty()).cloned()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn kinds(expr: &str) -> Vec<(TokenKind, String)> {
    tokenize(expr)
      .into_iter()
      .filter(|token| token.kind != TokenKind::Whitespace)
      .map(|token| (token.kind, expr[token.start..token.end].to_string()))
      .collect()
  }

  #[test]
  fn tokenizer_classifies_expression_parts_and_covers_input() {
    let expr = r#"amount > 100 and region == "West" # note"#;
    let tokens = tokenize(expr);
    assert_eq!(tokens.first().unwrap().start, 0);
    assert_eq!(tokens.last().unwrap().end, expr.len());
    let kinds = kinds(expr);
    assert_eq!(kinds[0], (TokenKind::Column, "amount".into()));
    assert_eq!(kinds[1], (TokenKind::Operator, ">".into()));
    assert_eq!(kinds[2], (TokenKind::Number, "100".into()));
    assert_eq!(kinds[3], (TokenKind::Keyword, "and".into()));
    assert_eq!(kinds[4], (TokenKind::Column, "region".into()));
    assert_eq!(kinds[6], (TokenKind::String, "\"West\"".into()));
    assert_eq!(kinds.last().unwrap().0, TokenKind::Comment);
  }

  #[test]
  fn tokenizer_recognizes_functions_columns_binary_and_regex() {
    let expr = r#"lower(name) ++ "@x" b"raw" /ab+c/i"#;
    let kinds = kinds(expr);
    assert_eq!(kinds[0], (TokenKind::Function, "lower".into()));
    assert_eq!(kinds[1], (TokenKind::Punctuation, "(".into()));
    assert_eq!(kinds[2], (TokenKind::Column, "name".into()));
    assert!(kinds.contains(&(TokenKind::Operator, "++".into())));
    assert!(kinds.contains(&(TokenKind::String, "\"@x\"".into())));
    assert!(kinds.contains(&(TokenKind::String, "b\"raw\"".into())));
    assert!(kinds.contains(&(TokenKind::String, "/ab+c/i".into())));
  }

  #[test]
  fn completion_matches_prefix_and_orders_functions_before_keywords_columns() {
    let columns = vec!["amount".to_string(), "concat_col".to_string()];
    let expr = "con";
    let done = completion(expr, expr.len(), &columns);
    assert_eq!((done.start, done.end), (0, 3));
    assert!(
      done
        .items
        .iter()
        .any(|item| item.label == "concat" && item.kind == SuggestionKind::Function)
    );
    assert!(
      done
        .items
        .iter()
        .any(|item| item.label == "concat_col" && item.kind == SuggestionKind::Column)
    );
    let pos_fn = done
      .items
      .iter()
      .position(|item| item.kind == SuggestionKind::Function)
      .unwrap();
    let pos_col = done
      .items
      .iter()
      .position(|item| item.kind == SuggestionKind::Column)
      .unwrap();
    assert!(pos_fn < pos_col);
    assert_eq!(done.items.len(), {
      let mut labels: Vec<_> = done.items.iter().map(|item| &item.label).collect();
      labels.sort();
      labels.dedup();
      labels.len()
    });
  }

  #[test]
  fn completion_ignores_empty_word_and_inserts_at_range() {
    assert!(completion("amount > ", 9, &[]).items.is_empty());
    assert!(completion("123", 3, &[]).items.is_empty());
    assert!(completion("a1", 2, &[]).items.is_empty());
    assert_eq!(insert_completion("lo", 0, 2, "lower("), "lower(");
    assert_eq!(insert_completion("low + 1", 0, 3, "lower("), "lower( + 1");
  }

  #[test]
  fn function_context_tracks_innermost_call_and_argument_index() {
    assert_eq!(
      detect_function_context("lower(name", 10),
      Some(("lower".into(), 0))
    );
    assert_eq!(
      detect_function_context("if(amount > 1, lower(region", 26),
      Some(("lower".into(), 0))
    );
    assert_eq!(
      detect_function_context("if(amount > 1, name", 18),
      Some(("if".into(), 1))
    );
    assert_eq!(detect_function_context("lower(name)", 11), None);
  }

  #[test]
  fn catalog_has_legacy_functions_and_signature() {
    assert!(XAN_FUNCTIONS.len() > 150);
    let lower = function_by_name("lower").unwrap();
    assert_eq!(lower.params, &["s"]);
    assert_eq!(function_signature(lower), "lower(s)");
  }
}
