//! Native expression editor sheet (replaces the old ExpressionEditor in dialogs
//! and param controls). Opened from a filter card's `ƒx` button or a simple-mode
//! filter row; edits apply back to the flow node.

use cpui::{Key, Response, Side, Sizing, Style, Ui};

use crate::flow::model::NodeId;
use crate::i18n::{Locale, t};

use super::overlay::{EXPR_PAINT_TAG, SyntaxPaint, build_paint};
use super::{
  Suggestion, completion, detect_function_context, function_by_name, function_signature,
  insert_completion,
};

pub const EXPRESSION_DIALOG_KEY: &str = "expression-editor";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionTarget {
  pub tab_id: String,
  pub node_id: NodeId,
}

pub enum ExpressionDialogAction {
  Apply {
    target: ExpressionTarget,
    value: String,
  },
  Cancel,
}

pub struct ExpressionEditorState {
  pub target: Option<ExpressionTarget>,
  pub value: String,
  pub columns: Vec<String>,
  pub suggestions: Vec<Suggestion>,
  pub selected: usize,
  pub word_range: (usize, usize),
  pub no_match: Option<String>,
  pub error: Option<String>,
  pub refocus: bool,
  pub paint: Option<SyntaxPaint>,
}

impl Default for ExpressionEditorState {
  fn default() -> Self {
    ExpressionEditorState {
      target: None,
      value: String::new(),
      columns: Vec::new(),
      suggestions: Vec::new(),
      selected: 0,
      word_range: (0, 0),
      no_match: None,
      error: None,
      refocus: false,
      paint: None,
    }
  }
}

impl ExpressionEditorState {
  pub fn open(&mut self, target: ExpressionTarget, value: String, columns: Vec<String>) {
    self.target = Some(target);
    self.value = value;
    self.columns = columns;
    self.suggestions.clear();
    self.selected = 0;
    self.word_range = (0, 0);
    self.no_match = None;
    self.error = None;
    self.refocus = false;
    self.paint = None;
  }

  pub fn close(&mut self) {
    self.target = None;
    self.suggestions.clear();
    self.selected = 0;
    self.no_match = None;
    self.error = None;
    self.refocus = false;
    self.paint = None;
  }
}

fn accept_suggestion(
  ui: &mut Ui<'_>,
  resp: &Response,
  state: &mut ExpressionEditorState,
  item: &Suggestion,
) {
  let (start, end) = state.word_range;
  let next = insert_completion(&state.value, start, end, &item.value);
  let caret = (start + item.value.len()).min(next.len());
  state.value = next;
  state.suggestions.clear();
  state.selected = 0;
  state.no_match = None;
  state.refocus = true;
  ui.select_text(resp, caret..caret);
  ui.focus(resp);
}

pub fn render_expression_dialog(
  ui: &mut Ui<'_>,
  state: &mut ExpressionEditorState,
  locale: Locale,
) -> Option<ExpressionDialogAction> {
  let target = state.target.clone()?;
  if !ui.is_dialog_open(EXPRESSION_DIALOG_KEY) {
    return None;
  }
  let keys = ui.input().keys.clone();
  let shift = ui.input().shift;
  let theme = ui.theme();
  let mut apply_clicked = false;
  let mut cancel_clicked = false;
  let mut esc_cleared_suggestions = false;

  if keys.contains(&Key::Escape) && (!state.suggestions.is_empty() || state.no_match.is_some()) {
    state.suggestions.clear();
    state.no_match = None;
    state.selected = 0;
    esc_cleared_suggestions = true;
  }

  let columns_summary = if state.columns.is_empty() {
    t(locale, "expression_no_columns").to_string()
  } else {
    let shown: Vec<&str> = state.columns.iter().take(12).map(|c| c.as_str()).collect();
    let mut text = shown.join(", ");
    if state.columns.len() > shown.len() {
      text.push_str(" …");
    }
    text
  };

  ui.sheet(EXPRESSION_DIALOG_KEY)
    .title(t(locale, "expression_title"))
    .description(t(locale, "expression_desc"))
    .side(Side::Right)
    .size(600.0)
    .children(|ui| {
      let mut resp_slot: Option<Response> = None;
      ui.container(
        Style::column()
          .w_fill()
          .h(230.0)
          .p(10.0)
          .bg(theme.surface)
          .rounded(8.0)
          .border(1.0, theme.border)
          .overflow_hidden(),
      )
      .children(|ui| {
        ui.container(Style::column().w_fill().h_fill())
          .children(|ui| {
            let resp = ui
              .textarea(&mut state.value)
              .placeholder(t(locale, "filter_placeholder"))
              .mono()
              .no_wrap()
              .unframed()
              .h_fill()
              .w_fill()
              .autofocus()
              .response();
            resp_slot = Some(resp);
            if state.refocus {
              // Tab accepted a completion; CPUI's focus traversal also handles Tab
              // after this pass, so reclaim focus on the following frame as well.
              state.refocus = false;
              ui.focus(&resp);
            }

            let mut accepted = false;
            if !state.suggestions.is_empty() {
              if keys.contains(&Key::Down) {
                state.selected = (state.selected + 1) % state.suggestions.len();
              }
              if keys.contains(&Key::Up) {
                state.selected =
                  (state.selected + state.suggestions.len() - 1) % state.suggestions.len();
              }
              if keys.contains(&Key::Tab) && !shift {
                let item = state.suggestions[state.selected].clone();
                accept_suggestion(ui, &resp, state, &item);
                accepted = true;
              }
            }
            let navigating = keys.contains(&Key::Up) || keys.contains(&Key::Down);
            if !accepted && !navigating {
              let caret = ui
                .text_selection(&resp)
                .map(|selection| selection.caret)
                .unwrap_or(state.value.len())
                .min(state.value.len());
              let result = completion(&state.value, caret, &state.columns);
              let word = &state.value[result.start..result.end];
              state.word_range = (result.start, result.end);
              if word.is_empty() {
                state.suggestions.clear();
                state.selected = 0;
                state.no_match = None;
              } else if result.items.is_empty() {
                state.suggestions.clear();
                state.selected = 0;
                state.no_match = Some(word.to_string());
              } else {
                let labels_changed = state.suggestions.len() != result.items.len()
                  || state
                    .suggestions
                    .iter()
                    .zip(&result.items)
                    .any(|(old, new)| old.label != new.label);
                if labels_changed {
                  state.selected = 0;
                }
                state.selected = state.selected.min(result.items.len() - 1);
                state.suggestions = result.items;
                state.no_match = None;
              }
            }

            let preedit = !ui.input().preedit.is_empty();
            state.paint = if preedit {
              None
            } else {
              ui.text_selection(&resp).map(|selection| {
                build_paint(
                  state.value.clone(),
                  selection.caret,
                  selection.anchor,
                  selection.caret_rect,
                  resp.focused(),
                  &theme,
                )
              })
            };
            if state.paint.is_some() {
              ui.custom_area(EXPR_PAINT_TAG, Sizing::FILL, Sizing::FILL)
                .pointer_events_none()
                .absolute()
                .inset(0.0);
            }
          });
      });
      let resp = resp_slot;

      ui.row().w_fill().gap(8).items_start().children(|ui| {
        ui.text(t(locale, "expression_columns")).text_sm().muted();
        ui.text(columns_summary.clone())
          .text_sm()
          .text_color(theme.foreground);
      });

      let caret = resp
        .and_then(|resp| ui.text_selection(&resp))
        .map(|selection| selection.caret)
        .unwrap_or(state.value.len());
      if let Some((name, index)) = detect_function_context(&state.value, caret) {
        if let Some(spec) = function_by_name(&name) {
          ui.text(format!(
            "{} · {} · {} · {} {}",
            function_signature(spec),
            spec.description,
            spec.category,
            t(locale, "expression_param"),
            index + 1
          ))
          .text_sm()
          .text_color(theme.accent);
        } else {
          ui.text(format!("{name}(")).text_sm().muted();
        }
      } else {
        ui.text(t(locale, "expression_hint")).text_sm().muted();
      }

      if let Some(word) = &state.no_match {
        ui.text(format!("{}: {word}", t(locale, "expression_no_match")))
          .text_sm()
          .muted();
      }
      if !state.suggestions.is_empty() {
        ui.text(t(locale, "expression_suggest_hint"))
          .text_sm()
          .muted();
        let mut clicked_item: Option<Suggestion> = None;
        ui.scroll().w_fill().h(190.0).gap(2.0).children(|ui| {
          for (index, item) in state.suggestions.iter().enumerate() {
            let detail = if item.kind == super::SuggestionKind::Function {
              format!(
                "{}  {}({}) — {}",
                item.kind.code(),
                item.label,
                item.params.join(", "),
                item.description
              )
            } else if item.description.is_empty() {
              format!("{}  {}", item.kind.code(), item.label)
            } else {
              format!(
                "{}  {} — {}",
                item.kind.code(),
                item.label,
                item.description
              )
            };
            let selected = index == state.selected;
            let clicked = if selected {
              ui.button(detail).small().primary().w_fill().clicked()
            } else {
              ui.button(detail).small().outline().w_fill().clicked()
            };
            if clicked {
              clicked_item = Some(item.clone());
            }
          }
        });
        if let (Some(item), Some(resp)) = (clicked_item, resp) {
          accept_suggestion(ui, &resp, state, &item);
        }
      }

      if let Some(error) = &state.error {
        ui.text(error.clone()).text_sm().text_color(theme.danger);
      }

      ui.spacer();
      ui.row().w_fill().gap(8).items_center().children(|ui| {
        ui.text(t(locale, "expression_highlight_legend"))
          .text_sm()
          .muted();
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
          .button(t(locale, "expression_apply"))
          .small()
          .primary()
          .disabled(state.value.trim().is_empty())
          .clicked()
        {
          apply_clicked = true;
        }
      });
    });

  let dismissed = ui.dialog_dismissed(EXPRESSION_DIALOG_KEY) && !esc_cleared_suggestions;
  if esc_cleared_suggestions {
    ui.open_dialog(EXPRESSION_DIALOG_KEY);
  }
  if apply_clicked {
    return Some(ExpressionDialogAction::Apply {
      target,
      value: state.value.trim().to_string(),
    });
  }
  if cancel_clicked || dismissed {
    return Some(ExpressionDialogAction::Cancel);
  }
  None
}
