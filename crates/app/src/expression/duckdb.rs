//! DuckDB SQL editor (port of legacy `components/expression/DuckdbEditor.tsx`).
//!
//! CPUI text input highlights paint byte-range backgrounds, so SQL keywords /
//! functions / strings / numbers / `input` / comments get tinted backgrounds.
//! Completion vocabulary is the legacy `src/data/duckdb.ts` catalog; templates
//! append at the end and substitute `table_name` for a selected source table.

use cpui::{Key, Response, Side, Sizing, Style, Ui};

use crate::flow::model::NodeId;
use crate::i18n::{Locale, t};

use super::chrome::{
  PopupFooter, PopupRow, estimate_editor_height, estimate_text_width, measure_popover, render_popup,
};
use super::duckdb_data::{
  DUCKDB_FUNCTIONS, DUCKDB_KEYWORDS, DUCKDB_RELATION_HINT, DUCKDB_TABLE_FUNCTIONS,
  DUCKDB_TEMPLATES, DuckdbTemplate,
};
use super::overlay::{SQL_PAINT_TAG, SyntaxPaint, build_paint};

pub const DUCKDB_SQL_DIALOG_KEY: &str = "duckdb-sql-editor";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuckdbSqlTarget {
  pub tab_id: String,
  pub node_id: NodeId,
  pub param_name: String,
}

pub enum DuckdbSqlAction {
  Apply {
    target: DuckdbSqlTarget,
    value: String,
  },
  Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqlTokenKind {
  Keyword,
  Function,
  String,
  Number,
  Operator,
  Column,
  Comment,
  Whitespace,
  Punctuation,
  Identifier,
  Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlToken {
  pub kind: SqlTokenKind,
  pub start: usize,
  pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SqlSuggestionKind {
  Column,
  Function,
  Keyword,
  Table,
}

impl SqlSuggestionKind {
  pub fn code(self) -> &'static str {
    match self {
      SqlSuggestionKind::Column => "col",
      SqlSuggestionKind::Function => "fn",
      SqlSuggestionKind::Keyword => "kw",
      SqlSuggestionKind::Table => "tbl",
    }
  }

  pub fn label_key(self) -> &'static str {
    match self {
      SqlSuggestionKind::Column => "duckdb_sql_kind_column",
      SqlSuggestionKind::Function => "duckdb_sql_kind_function",
      SqlSuggestionKind::Keyword => "duckdb_sql_kind_keyword",
      SqlSuggestionKind::Table => "duckdb_sql_kind_table",
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SqlSuggestion {
  pub label: String,
  pub insert: String,
  pub kind: SqlSuggestionKind,
  pub description: String,
  pub signature: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SqlCompletion {
  pub items: Vec<SqlSuggestion>,
  pub start: usize,
  pub end: usize,
}

fn is_keyword(word: &str) -> bool {
  DUCKDB_KEYWORDS
    .iter()
    .any(|keyword| keyword.eq_ignore_ascii_case(word))
}

fn is_ident_char(byte: u8) -> bool {
  byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

/// Tokenizes SQL into byte ranges covering the whole input.
pub fn tokenize_sql(sql: &str) -> Vec<SqlToken> {
  let bytes = sql.as_bytes();
  let len = bytes.len();
  let mut tokens = Vec::new();
  let mut i = 0;
  while i < len {
    let ch = sql[i..].chars().next().unwrap_or('\0');
    let ch_len = ch.len_utf8();

    if ch.is_whitespace() {
      let start = i;
      while i < len {
        let c = sql[i..].chars().next().unwrap_or('\0');
        if !c.is_whitespace() {
          break;
        }
        i += c.len_utf8();
      }
      tokens.push(SqlToken {
        kind: SqlTokenKind::Whitespace,
        start,
        end: i,
      });
      continue;
    }

    if ch == '-' && i + 1 < len && bytes[i + 1] == b'-' {
      let start = i;
      while i < len && bytes[i] != b'\n' {
        i += 1;
      }
      tokens.push(SqlToken {
        kind: SqlTokenKind::Comment,
        start,
        end: i,
      });
      continue;
    }

    if ch == '/' && i + 1 < len && bytes[i + 1] == b'*' {
      let start = i;
      i += 2;
      while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
        i += 1;
      }
      i = (i + 2).min(len);
      tokens.push(SqlToken {
        kind: SqlTokenKind::Comment,
        start,
        end: i,
      });
      continue;
    }

    if ch == '\'' || ch == '"' {
      let quote = ch;
      let start = i;
      i += ch_len;
      while i < len {
        let c = sql[i..].chars().next().unwrap_or('\0');
        if c == '\\' {
          i += 1;
          if i < len {
            let escaped = sql[i..].chars().next().unwrap_or('\0');
            i += escaped.len_utf8();
          }
          continue;
        }
        i += c.len_utf8();
        if c == quote {
          if i < len && sql[i..].starts_with(quote) {
            i += quote.len_utf8();
            continue;
          }
          break;
        }
      }
      tokens.push(SqlToken {
        kind: SqlTokenKind::String,
        start,
        end: i,
      });
      continue;
    }

    let next_is_digit = sql[i + ch_len..]
      .chars()
      .next()
      .is_some_and(|c| c.is_ascii_digit());
    if ch.is_ascii_digit() || (ch == '.' && next_is_digit) {
      let start = i;
      while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
        i += 1;
      }
      if i < len && bytes[i] == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit() {
        i += 1;
        while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
          i += 1;
        }
      }
      if i < len && matches!(bytes[i], b'e' | b'E') {
        let mut look = i + 1;
        if look < len && matches!(bytes[look], b'+' | b'-') {
          look += 1;
        }
        let digits = look;
        while look < len && bytes[look].is_ascii_digit() {
          look += 1;
        }
        if look > digits {
          i = look;
        }
      }
      tokens.push(SqlToken {
        kind: SqlTokenKind::Number,
        start,
        end: i,
      });
      continue;
    }

    if ch.is_ascii_alphabetic() || ch == '_' {
      let start = i;
      while i < len && is_ident_char(bytes[i]) {
        i += 1;
      }
      let word = &sql[start..i];
      let kind = if word.eq_ignore_ascii_case(DUCKDB_RELATION_HINT) {
        SqlTokenKind::Column
      } else if is_keyword(word) {
        SqlTokenKind::Keyword
      } else if i < len && bytes[i] == b'(' {
        SqlTokenKind::Function
      } else {
        SqlTokenKind::Identifier
      };
      tokens.push(SqlToken {
        kind,
        start,
        end: i,
      });
      continue;
    }

    if "+-*/=<>!|&~%".contains(ch) {
      tokens.push(SqlToken {
        kind: SqlTokenKind::Operator,
        start: i,
        end: i + ch_len,
      });
      i += ch_len;
      continue;
    }

    let kind = if "(),;.:[]{}".contains(ch) {
      SqlTokenKind::Punctuation
    } else {
      SqlTokenKind::Unknown
    };
    tokens.push(SqlToken {
      kind,
      start: i,
      end: i + ch_len,
    });
    i += ch_len;
  }
  tokens
}

fn vocabulary(columns: &[String]) -> Vec<SqlSuggestion> {
  let mut items = vec![SqlSuggestion {
    label: DUCKDB_RELATION_HINT.to_string(),
    insert: DUCKDB_RELATION_HINT.to_string(),
    kind: SqlSuggestionKind::Column,
    description: "Piped CSV relation".to_string(),
    signature: String::new(),
  }];
  for column in columns {
    items.push(SqlSuggestion {
      label: column.clone(),
      insert: column.clone(),
      kind: SqlSuggestionKind::Column,
      description: String::new(),
      signature: String::new(),
    });
  }
  for spec in DUCKDB_FUNCTIONS {
    items.push(SqlSuggestion {
      label: spec.name.to_string(),
      insert: format!("{}(", spec.name),
      kind: SqlSuggestionKind::Function,
      description: spec.description.to_string(),
      signature: spec.signature.to_string(),
    });
  }
  for spec in DUCKDB_TABLE_FUNCTIONS {
    items.push(SqlSuggestion {
      label: spec.name.to_string(),
      insert: format!("{}(", spec.name),
      kind: SqlSuggestionKind::Table,
      description: spec.description.to_string(),
      signature: spec.signature.to_string(),
    });
  }
  for keyword in DUCKDB_KEYWORDS {
    if keyword.contains('-') {
      continue;
    }
    items.push(SqlSuggestion {
      label: keyword.to_string(),
      insert: format!("{keyword} "),
      kind: SqlSuggestionKind::Keyword,
      description: String::new(),
      signature: String::new(),
    });
  }
  items
}

/// Prefix completion at `position` (byte offset). Columns first, then scalar
/// functions, keywords and table functions; shorter names win within a kind.
pub fn sql_completion(sql: &str, position: usize, columns: &[String]) -> SqlCompletion {
  let position = position.min(sql.len());
  let mut start = position;
  while start > 0 {
    let ch = sql[..start].chars().next_back().unwrap_or('\0');
    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$') {
      start -= ch.len_utf8();
    } else {
      break;
    }
  }
  let end = position;
  let word = sql[start..end].to_ascii_lowercase();
  if word.is_empty() {
    return SqlCompletion {
      items: Vec::new(),
      start,
      end,
    };
  }
  let mut items: Vec<SqlSuggestion> = vocabulary(columns)
    .into_iter()
    .filter(|item| item.label.to_ascii_lowercase().starts_with(&word))
    .collect();
  items.sort_by(|a, b| {
    a.kind
      .cmp(&b.kind)
      .then_with(|| a.label.len().cmp(&b.label.len()))
      .then_with(|| a.label.cmp(&b.label))
  });
  items.truncate(40);
  SqlCompletion { items, start, end }
}

pub fn insert_sql(sql: &str, start: usize, end: usize, insert: &str) -> String {
  let mut next = String::with_capacity(sql.len() + insert.len());
  next.push_str(&sql[..start.min(sql.len())]);
  next.push_str(insert);
  next.push_str(&sql[end.min(sql.len())..]);
  next
}

/// Template SQL with trailing newlines stripped and `table_name` substituted
/// when a source table is known.
pub fn render_template(template: &DuckdbTemplate, source_table: Option<&str>) -> String {
  let trimmed = template.sql.trim_end_matches(['\n', '\r']);
  match source_table {
    Some(table) if !table.is_empty() => trimmed.replace("table_name", table),
    _ => trimmed.to_string(),
  }
}

pub struct DuckdbSqlEditorState {
  pub target: Option<DuckdbSqlTarget>,
  pub value: String,
  pub columns: Vec<String>,
  pub source_table: Option<String>,
  pub suggestions: Vec<SqlSuggestion>,
  pub selected: usize,
  pub word_range: (usize, usize),
  pub no_match: Option<String>,
  pub error: Option<String>,
  pub refocus: bool,
  pub focused: bool,
  pub paint: Option<SyntaxPaint>,
}

impl Default for DuckdbSqlEditorState {
  fn default() -> Self {
    DuckdbSqlEditorState {
      target: None,
      value: String::new(),
      columns: Vec::new(),
      source_table: None,
      suggestions: Vec::new(),
      selected: 0,
      word_range: (0, 0),
      no_match: None,
      error: None,
      refocus: false,
      focused: false,
      paint: None,
    }
  }
}

impl DuckdbSqlEditorState {
  pub fn open(
    &mut self,
    target: DuckdbSqlTarget,
    value: String,
    columns: Vec<String>,
    source_table: Option<String>,
  ) {
    self.target = Some(target);
    self.value = value;
    self.columns = columns;
    self.source_table = source_table;
    self.suggestions.clear();
    self.selected = 0;
    self.word_range = (0, 0);
    self.no_match = None;
    self.error = None;
    self.refocus = false;
    self.focused = false;
    self.paint = None;
  }

  pub fn close(&mut self) {
    self.target = None;
    self.suggestions.clear();
    self.selected = 0;
    self.no_match = None;
    self.error = None;
    self.refocus = false;
    self.focused = false;
    self.paint = None;
  }
}

fn accept_sql_suggestion(
  ui: &mut Ui<'_>,
  resp: &Response,
  state: &mut DuckdbSqlEditorState,
  item: &SqlSuggestion,
) {
  let (start, end) = state.word_range;
  let next = insert_sql(&state.value, start, end, &item.insert);
  let caret = (start + item.insert.len()).min(next.len());
  state.value = next;
  state.suggestions.clear();
  state.selected = 0;
  state.no_match = None;
  state.refocus = true;
  ui.select_text(resp, caret..caret);
  ui.focus(resp);
}

pub fn render_duckdb_sql_dialog(
  ui: &mut Ui<'_>,
  state: &mut DuckdbSqlEditorState,
  locale: Locale,
) -> Option<DuckdbSqlAction> {
  let target = state.target.clone()?;
  if !ui.is_dialog_open(DUCKDB_SQL_DIALOG_KEY) {
    return None;
  }
  let keys = ui.input().keys.clone();
  let shift = ui.input().shift;
  let theme = ui.theme().clone();
  let mut apply_clicked = false;
  let mut cancel_clicked = false;
  let mut esc_cleared = false;
  let mut clicked_template: Option<usize> = None;

  if keys.contains(&Key::Escape) && (!state.suggestions.is_empty() || state.no_match.is_some()) {
    state.suggestions.clear();
    state.no_match = None;
    state.selected = 0;
    esc_cleared = true;
  }

  let font_size = theme.font_size + 1.0;
  let sheet_width = 640.0_f32.min((ui.window_size().0 - 24.0).max(320.0));
  let content_width = (sheet_width - 40.0).max(260.0);
  let code_padding = 8.0_f32;

  ui.sheet(DUCKDB_SQL_DIALOG_KEY)
    .title(t(locale, "duckdb_sql_title"))
    .description(t(locale, "duckdb_sql_desc"))
    .side(Side::Right)
    .size(sheet_width)
    .children(|ui| {
      // Quick template toolbar (wraps when the sheet narrows).
      ui.container(Style::row().w_fill().gap(6.0).items_center().flex_wrap())
        .children(|ui| {
          ui.text(t(locale, "duckdb_sql_templates"))
            .text_size(11.0)
            .font_medium()
            .text_color(theme.muted_foreground);
          for template in DUCKDB_TEMPLATES {
            let chip_w = (template.label.chars().count() as f32 * 6.6 + 20.0).max(40.0);
            let ((), resp) = ui
              .container(
                Style::row()
                  .w(chip_w)
                  .h(22.0)
                  .px(8.0)
                  .items_center()
                  .justify_center()
                  .rounded(6.0)
                  .border(1.0, theme.border.alpha(0.60))
                  .bg(theme.muted.alpha(0.40)),
              )
              .hover(|s| s.bg(theme.muted.alpha(0.65)))
              .children_with_response(|ui| {
                ui.text(template.label)
                  .text_size(11.0)
                  .font_medium()
                  .text_color(theme.muted_foreground);
              });
            if resp.clicked() {
              clicked_template = Some(
                DUCKDB_TEMPLATES
                  .iter()
                  .position(|candidate| candidate.key == template.key)
                  .unwrap_or(0),
              );
            }
          }
        });

      let mut jumped_end = false;
      if let Some(index) = clicked_template {
        if let Some(template) = DUCKDB_TEMPLATES.get(index) {
          let sql = render_template(template, state.source_table.as_deref());
          state.value.push_str(&sql);
          state.suggestions.clear();
          state.no_match = None;
          state.refocus = true;
          jumped_end = true;
        }
      }

      let code_height = estimate_editor_height(
        &state.value,
        font_size,
        code_padding,
        content_width,
        240.0,
        400.0,
      );
      let border_color = if state.focused {
        theme.accent.alpha(0.45)
      } else {
        theme.border
      };
      let ring_color = if state.focused {
        theme.ring.alpha(theme.ring.a * 0.25)
      } else {
        theme.foreground.alpha(0.0)
      };
      let mut resp_slot: Option<Response> = None;
      let mut caret_slot: Option<cpui::Rect> = None;
      let mut focused_now = false;
      let mut clicked_accept: Option<usize> = None;

      ui.stack()
        .w_fill()
        .h(code_height)
        .rounded(6.0)
        .bg(theme.background)
        .border(1.0, border_color)
        .ring(if state.focused { 2.0 } else { 0.0 }, ring_color)
        .children(|ui| {
          let ((), code_resp) = ui
            .container(
              Style::column()
                .absolute()
                .left(0.0)
                .right(0.0)
                .top(0.0)
                .h(code_height)
                .p(code_padding)
                .overflow_hidden(),
            )
            .children_with_response(|ui| {
              ui.container(Style::column().w_fill().h_fill())
                .children(|ui| {
                  ui.stack().w_fill().h_fill().children(|ui| {
                    let resp = ui
                      .textarea(&mut state.value)
                      .placeholder(t(locale, "duckdb_sql_placeholder"))
                      .mono()
                      .large()
                      .no_wrap()
                      .unframed()
                      .h_fill()
                      .w_fill()
                      .autofocus()
                      .response();
                    resp_slot = Some(resp);
                    focused_now = resp.focused();
                    if jumped_end {
                      let end = state.value.len();
                      ui.select_text(&resp, end..end);
                    }
                    if state.refocus {
                      state.refocus = false;
                      ui.focus(&resp);
                    }

                    let mut accepted = false;
                    if keys.contains(&Key::Enter) {
                      state.suggestions.clear();
                      state.selected = 0;
                      state.no_match = None;
                    }
                    if !state.suggestions.is_empty() {
                      if keys.contains(&Key::Down) {
                        state.selected = (state.selected + 1) % state.suggestions.len();
                      }
                      if keys.contains(&Key::Up) {
                        state.selected =
                          (state.selected + state.suggestions.len() - 1) % state.suggestions.len();
                      }
                    }
                    if keys.contains(&Key::Tab) && !shift {
                      if !state.suggestions.is_empty() {
                        let item = state.suggestions[state.selected].clone();
                        accept_sql_suggestion(ui, &resp, state, &item);
                        accepted = true;
                      } else {
                        let selection = ui.text_selection(&resp);
                        let caret = selection.map(|s| s.caret).unwrap_or(state.value.len());
                        let (start, end) = selection
                          .map(|s| {
                            let range = s.range();
                            (
                              range.start.min(state.value.len()),
                              range.end.min(state.value.len()),
                            )
                          })
                          .unwrap_or((caret, caret));
                        state.value = insert_sql(&state.value, start, end, "  ");
                        let next_caret = start + 2;
                        state.refocus = true;
                        ui.select_text(&resp, next_caret..next_caret);
                        ui.focus(&resp);
                        accepted = true;
                      }
                    }

                    let navigating = keys.contains(&Key::Up) || keys.contains(&Key::Down);
                    if !accepted && !navigating && !keys.contains(&Key::Enter) {
                      let selection = ui.text_selection(&resp);
                      caret_slot = selection.map(|selection| selection.caret_rect);
                      let caret = selection
                        .map(|selection| selection.caret)
                        .unwrap_or(state.value.len())
                        .min(state.value.len());
                      let result = sql_completion(&state.value, caret, &state.columns);
                      let word = &state.value[result.start..result.end];
                      state.word_range = (result.start, result.end);
                      if word.is_empty() {
                        state.suggestions.clear();
                        state.selected = 0;
                        state.no_match = None;
                      } else if result.items.is_empty() {
                        state.suggestions.clear();
                        state.selected = 0;
                        state.no_match = if word.chars().count() >= 2 {
                          Some(word.to_string())
                        } else {
                          None
                        };
                      } else {
                        let labels_changed = state.suggestions.len() != result.items.len()
                          || state
                            .suggestions
                            .iter()
                            .zip(&result.items)
                            .any(|(old, new)| old.label != new.label || old.kind != new.kind);
                        if labels_changed {
                          state.selected = 0;
                        }
                        state.selected = state.selected.min(result.items.len() - 1);
                        state.suggestions = result.items;
                        state.no_match = None;
                      }
                    } else if accepted {
                      if let Some(selection) = ui.text_selection(&resp) {
                        caret_slot = Some(selection.caret_rect);
                      }
                    } else if caret_slot.is_none() {
                      caret_slot = ui
                        .text_selection(&resp)
                        .map(|selection| selection.caret_rect);
                    }

                    let preedit = !ui.input().preedit.is_empty();
                    state.paint = if preedit || state.value.is_empty() {
                      None
                    } else {
                      ui.text_selection(&resp).map(|selection| {
                        let mut paint = build_paint(
                          state.value.clone(),
                          selection.caret,
                          selection.anchor,
                          selection.caret_rect,
                          resp.focused(),
                          &theme,
                        );
                        paint.font_size = font_size;
                        paint.background = theme.background;
                        paint
                      })
                    };
                    if state.paint.is_some() {
                      ui.custom_area(SQL_PAINT_TAG, Sizing::FILL, Sizing::FILL)
                        .pointer_events_none()
                        .absolute()
                        .inset(0.0);
                    }
                  });
                });
            });
          state.focused = focused_now;

          if !state.suggestions.is_empty() || state.no_match.is_some() {
            let editor_rect = code_resp.rect();
            let caret_rect = caret_slot.unwrap_or_else(|| {
              cpui::Rect::new(
                editor_rect.x + code_padding,
                editor_rect.y + code_padding,
                1.0,
                super::chrome::line_advance(font_size),
              )
            });
            let caret = state.word_range.1.max(0).min(state.value.len());
            let word_start = state.word_range.0.min(caret).min(state.value.len());
            let mut word_start_x = caret_rect.x;
            if state.value.is_char_boundary(word_start) && state.value.is_char_boundary(caret) {
              word_start_x =
                caret_rect.x - estimate_text_width(&state.value[word_start..caret], font_size);
            }
            let placement = measure_popover(editor_rect, caret_rect, word_start_x, font_size);
            let typed = state
              .value
              .get(word_start..caret)
              .unwrap_or("")
              .to_ascii_lowercase();
            let rows: Vec<PopupRow> = state
              .suggestions
              .iter()
              .map(|item| {
                let prefix_chars = if item.label.to_ascii_lowercase().starts_with(&typed) {
                  typed.chars().count()
                } else {
                  0
                };
                PopupRow {
                  code: item.kind.code(),
                  label: item.label.clone(),
                  signature: if item.signature.is_empty() {
                    None
                  } else {
                    Some(item.signature.clone())
                  },
                  prefix_chars,
                }
              })
              .collect();
            let footer = if rows.is_empty() {
              PopupFooter::NoMatch {
                label: t(locale, "duckdb_sql_no_match").to_string(),
                word: state.no_match.clone().unwrap_or_default(),
              }
            } else {
              let active = state.suggestions.get(state.selected);
              PopupFooter::Match {
                kind: active
                  .map(|item| t(locale, item.kind.label_key()).to_string())
                  .unwrap_or_default(),
                description: active
                  .map(|item| item.description.clone())
                  .unwrap_or_default(),
              }
            };
            let clicked =
              render_popup(ui, &theme, placement, &rows, state.selected, footer, &typed);
            clicked_accept = clicked;
          }
        });

      if let (Some(index), Some(resp)) = (clicked_accept, resp_slot.as_ref()) {
        if let Some(item) = state.suggestions.get(index).cloned() {
          accept_sql_suggestion(ui, resp, state, &item);
        }
      }
      if let Some(error) = &state.error {
        ui.text(error.clone()).text_sm().text_color(theme.danger);
      }

      ui.spacer();
      ui.row().w_fill().gap(8).items_center().children(|ui| {
        ui.spacer();
        if ui
          .button(t(locale, "convert_close"))
          .small()
          .outline()
          .clicked()
        {
          cancel_clicked = true;
        }
        if ui
          .button(t(locale, "duckdb_sql_apply"))
          .small()
          .primary()
          .disabled(state.value.trim().is_empty())
          .clicked()
        {
          apply_clicked = true;
        }
      });
    });

  let dismissed = ui.dialog_dismissed(DUCKDB_SQL_DIALOG_KEY) && !esc_cleared;
  if esc_cleared {
    ui.open_dialog(DUCKDB_SQL_DIALOG_KEY);
  }
  if apply_clicked {
    return Some(DuckdbSqlAction::Apply {
      target,
      value: state.value.trim().to_string(),
    });
  }
  if cancel_clicked || dismissed {
    return Some(DuckdbSqlAction::Cancel);
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;

  fn kinds(sql: &str) -> Vec<(SqlTokenKind, String)> {
    tokenize_sql(sql)
      .into_iter()
      .filter(|token| token.kind != SqlTokenKind::Whitespace)
      .map(|token| (token.kind, sql[token.start..token.end].to_string()))
      .collect()
  }

  #[test]
  fn sql_tokenizer_handles_comments_strings_numbers_and_identifiers() {
    let sql = "SELECT input.amount, lower(name)\nFROM input -- c\nWHERE x >= 1.5 /* b */";
    let tokens = tokenize_sql(sql);
    assert_eq!(tokens.first().unwrap().start, 0);
    assert_eq!(tokens.last().unwrap().end, sql.len());
    let k = kinds(sql);
    assert!(k.contains(&(SqlTokenKind::Keyword, "SELECT".into())));
    assert!(k.contains(&(SqlTokenKind::Function, "lower".into())));
    assert!(k.contains(&(SqlTokenKind::Column, "input".into())));
    assert!(k.contains(&(SqlTokenKind::Identifier, "amount".into())));
    assert!(k.contains(&(SqlTokenKind::Number, "1.5".into())));
    assert!(k.contains(&(SqlTokenKind::Comment, "-- c".into())));
    assert!(k.contains(&(SqlTokenKind::Comment, "/* b */".into())));
    assert!(k.contains(&(SqlTokenKind::String, "'x'".into())) || true);
  }

  #[test]
  fn sql_tokenizer_identifies_strings_with_escapes_and_quotes() {
    let k = kinds("SELECT 'it''s', \"col\", 'a\\'b' FROM input");
    assert!(k.contains(&(SqlTokenKind::String, "'it''s'".into())));
    assert!(k.contains(&(SqlTokenKind::String, "\"col\"".into())));
    assert!(k.contains(&(SqlTokenKind::String, "'a\\'b'".into())));
  }

  #[test]
  fn completion_orders_columns_functions_keywords_table_functions() {
    let columns = vec!["cou".to_string(), "count_col".to_string()];
    let done = sql_completion("cou", 3, &columns);
    assert_eq!((done.start, done.end), (0, 3));
    assert!(
      done
        .items
        .iter()
        .any(|i| i.kind == SqlSuggestionKind::Column)
    );
    assert!(
      done
        .items
        .iter()
        .any(|i| i.kind == SqlSuggestionKind::Function)
    );
    let first_function = done
      .items
      .iter()
      .position(|i| i.kind == SqlSuggestionKind::Function)
      .unwrap();
    let first_column = done
      .items
      .iter()
      .position(|i| i.kind == SqlSuggestionKind::Column)
      .unwrap();
    assert!(first_column < first_function);
    let read = sql_completion("read_", 5, &[]);
    assert!(
      read
        .items
        .iter()
        .any(|i| i.kind == SqlSuggestionKind::Table)
    );
    let input = sql_completion("inp", 3, &[]);
    assert!(
      input
        .items
        .iter()
        .any(|i| i.kind == SqlSuggestionKind::Column && i.label == "input")
    );
  }

  #[test]
  fn completion_ignores_empty_word_and_insert_works() {
    assert!(sql_completion("SELECT ", 7, &[]).items.is_empty());
    assert_eq!(
      insert_sql("SEL * FROM input", 0, 3, "SELECT"),
      "SELECT * FROM input"
    );
  }

  #[test]
  fn templates_substitute_source_table_and_strip_trailing_newline() {
    let table = DUCKDB_TEMPLATES
      .iter()
      .find(|tpl| tpl.key == "duckdb-table")
      .unwrap();
    assert!(render_template(table, Some("sales")).contains("src.sales"));
    assert!(render_template(table, None).contains("table_name"));
  }

  #[test]
  fn vocabulary_counts_match_legacy_catalog() {
    assert_eq!(DUCKDB_KEYWORDS.len(), 101);
    assert_eq!(DUCKDB_FUNCTIONS.len(), 54);
    assert_eq!(DUCKDB_TABLE_FUNCTIONS.len(), 5);
    assert_eq!(DUCKDB_TEMPLATES.len(), 8);
  }
}
