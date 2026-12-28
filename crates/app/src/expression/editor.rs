//! Native expression editor (right sheet). The code area, focus ring,
//! signature strip and caret-anchored completion popover mirror the v0.8.10
//! React `ExpressionEditor` component.

use cpui::{Key, Response, Side, Sizing, Style, Theme, Ui};

use crate::flow::model::NodeId;
use crate::i18n::{Locale, t, tr};

use super::chrome::{
  PopupFooter, PopupRow, estimate_editor_height, estimate_text_width, measure_popover,
  render_popup,
};
use super::overlay::{EXPR_PAINT_TAG, SyntaxPaint, build_paint};
use super::{
  Suggestion, SuggestionKind, completion, detect_function_context, function_by_name,
  insert_completion,
};

pub const EXPRESSION_DIALOG_KEY: &str = "expression-editor";
const CODE_PADDING: f32 = 12.0;
const SIGNATURE_STRIP_HEIGHT: f32 = 28.0;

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
  pub focused: bool,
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
      focused: false,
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

fn indent_at_caret(
  ui: &mut Ui<'_>,
  resp: &Response,
  state: &mut ExpressionEditorState,
) {
  let selection = ui.text_selection(resp);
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
  let next = insert_completion(&state.value, start, end, "  ");
  let next_caret = start + 2;
  state.value = next;
  state.suggestions.clear();
  state.selected = 0;
  state.no_match = None;
  state.refocus = true;
  ui.select_text(resp, next_caret..next_caret);
  ui.focus(resp);
}

fn kind_label(locale: Locale, kind: SuggestionKind) -> String {
  match kind {
    SuggestionKind::Column => tr(locale, "列", "Column").to_string(),
    SuggestionKind::Function => tr(locale, "函数", "Function").to_string(),
    SuggestionKind::Keyword => tr(locale, "关键字", "Keyword").to_string(),
    SuggestionKind::Operator => tr(locale, "运算符", "Operator").to_string(),
  }
}

fn render_signature_content(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  state: &ExpressionEditorState,
  caret: usize,
) {
  let context = detect_function_context(&state.value, caret).and_then(|(name, index)| {
    let spec = function_by_name(&name)?;
    if spec.params.is_empty() {
      None
    } else {
      Some((spec.name, spec.params, index.min(spec.params.len() - 1)))
    }
  });
  ui.container(
    Style::row()
      .w_fill()
      .h_fill()
      .px(12.0)
      .gap(12.0)
      .items_center(),
  )
  .children(|ui| {
    if let Some((name, params, active)) = context {
      ui.row().gap(0.0).items_center().children(|ui| {
        let open = format!("{name}(");
        ui.rich_text::<()>(|t| {
          t.text(open).mono().text_color(theme.muted_foreground);
          for (index, param) in params.iter().enumerate() {
            if index > 0 {
              t.text(", ").mono().text_color(theme.muted_foreground);
            }
            let run = t.text(*param).mono();
            if index == active {
              run.text_color(theme.accent).underline();
            } else {
              run.text_color(theme.muted_foreground);
            }
          }
          t.text(")").mono().text_color(theme.muted_foreground);
        })
        .text_size(11.5);
      });
      ui.spacer();
      ui.text(format!("{} / {}", active + 1, params.len()))
        .mono()
        .text_size(10.0)
        .text_color(theme.muted_foreground.alpha(0.60));
    } else {
      let hint = if locale == Locale::Zh {
        "输入列名、函数或运算符"
      } else {
        "Type a column, function, or operator"
      };
      ui.text(hint)
        .text_size(11.5)
        .text_color(theme.muted_foreground.alpha(0.70));
    }
  });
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
  let theme = ui.theme().clone();
  let mut apply_clicked = false;
  let mut cancel_clicked = false;
  let mut esc_cleared_suggestions = false;

  if keys.contains(&Key::Escape) && (!state.suggestions.is_empty() || state.no_match.is_some()) {
    state.suggestions.clear();
    state.no_match = None;
    state.selected = 0;
    esc_cleared_suggestions = true;
  }

  let font_size = theme.font_size;
  let sheet_width = 600.0_f32.min((ui.window_size().0 - 24.0).max(320.0));
  let content_width = (sheet_width - 40.0).max(260.0);
  let code_height = estimate_editor_height(
    &state.value,
    font_size,
    CODE_PADDING,
    content_width,
    210.0,
    330.0,
  );
  let total_height = code_height + SIGNATURE_STRIP_HEIGHT;

  ui.sheet(EXPRESSION_DIALOG_KEY)
    .title(t(locale, "expression_title"))
    .description(t(locale, "expression_desc"))
    .side(Side::Right)
    .size(sheet_width)
    .children(|ui| {
      let border_color = if state.focused {
        theme.accent.alpha(0.40)
      } else {
        theme.border
      };
      let ring_color = if state.focused {
        theme.ring.alpha(theme.ring.a * 0.20)
      } else {
        theme.foreground.alpha(0.0)
      };
      ui.stack()
        .w_fill()
        .h(total_height)
        .rounded(6.0)
        .bg(theme.background)
        .border(1.0, border_color)
        .ring(if state.focused { 2.0 } else { 0.0 }, ring_color)
        .children(|ui| {
          let mut resp_slot: Option<Response> = None;
          let mut caret_slot: Option<cpui::Rect> = None;
          let mut focused_now = false;

          let ((), code_resp) = ui
            .container(
              Style::column()
                .absolute()
                .left(0.0)
                .right(0.0)
                .top(0.0)
                .h(code_height)
                .p(CODE_PADDING)
                .overflow_hidden(),
            )
            .children_with_response(|ui| {
              ui.container(Style::column().w_fill().h_fill())
                .children(|ui| {
                  ui.stack().w_fill().h_fill().children(|ui| {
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
                    focused_now = resp.focused();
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
                        state.selected = (state.selected + state.suggestions.len() - 1)
                          % state.suggestions.len();
                      }
                      if keys.contains(&Key::Tab) && !shift {
                        let item = state.suggestions[state.selected].clone();
                        accept_suggestion(ui, &resp, state, &item);
                        accepted = true;
                      }
                    } else if keys.contains(&Key::Tab) && !shift {
                      indent_at_caret(ui, &resp, state);
                      accepted = true;
                    }
                    let navigating = keys.contains(&Key::Up) || keys.contains(&Key::Down);
                    if !accepted && !navigating && !keys.contains(&Key::Enter) {
                      let selection = ui.text_selection(&resp);
                      caret_slot = selection.map(|selection| selection.caret_rect);
                      let caret = selection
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
                      caret_slot = ui.text_selection(&resp).map(|selection| selection.caret_rect);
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
                      ui.custom_area(EXPR_PAINT_TAG, Sizing::FILL, Sizing::FILL)
                        .pointer_events_none()
                        .absolute()
                        .inset(0.0);
                    }
                  });
                });
            });
          state.focused = focused_now;

          // Signature strip: active function params, or the quiet hint.
          ui.container(
            Style::row()
              .absolute()
              .left(0.0)
              .right(0.0)
              .top(code_height)
              .h(1.0)
              .bg(theme.foreground.alpha(if crate::theme::is_dark(&theme) {
                0.09
              } else {
                0.08
              })),
          )
          .children(|_| {});
          let resp = resp_slot;
          let caret = resp
            .as_ref()
            .and_then(|resp| ui.text_selection(resp))
            .map(|selection| selection.caret)
            .unwrap_or(state.value.len());
          ui.stack()
            .absolute()
            .left(0.0)
            .right(0.0)
            .top(code_height + 1.0)
            .h(SIGNATURE_STRIP_HEIGHT - 1.0)
            .children(|ui| {
              render_signature_content(ui, &theme, locale, state, caret);
            });

          // Caret-anchored completion popover (420px, 28px rows, 3–6 rows).
          if !state.suggestions.is_empty() || state.no_match.is_some() {
            let editor_rect = code_resp.rect();
            let caret_rect = caret_slot.unwrap_or_else(|| {
              cpui::Rect::new(
                editor_rect.x + CODE_PADDING,
                editor_rect.y + CODE_PADDING,
                1.0,
                super::chrome::line_advance(font_size),
              )
            });
            let caret = caret.max(state.word_range.0).min(state.value.len());
            let word_start = state.word_range.0.min(caret).min(state.value.len());
            let mut word_start_x = caret_rect.x;
            if state.value.is_char_boundary(word_start) && state.value.is_char_boundary(caret) {
              word_start_x = caret_rect.x
                - estimate_text_width(&state.value[word_start..caret], font_size);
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
                let signature = if item.kind == SuggestionKind::Function && !item.params.is_empty()
                {
                  Some(format!("({})", item.params.join(", ")))
                } else {
                  None
                };
                PopupRow {
                  code: item.kind.code(),
                  label: item.label.clone(),
                  signature,
                  prefix_chars,
                }
              })
              .collect();
            let footer = if rows.is_empty() {
              PopupFooter::NoMatch {
                label: t(locale, "expression_no_match").to_string(),
                word: state.no_match.clone().unwrap_or_default(),
              }
            } else {
              let active = state.suggestions.get(state.selected);
              PopupFooter::Match {
                kind: active
                  .map(|item| kind_label(locale, item.kind))
                  .unwrap_or_default(),
                description: active
                  .map(|item| item.description.clone())
                  .unwrap_or_default(),
              }
            };
            let clicked = render_popup(
              ui,
              &theme,
              placement,
              &rows,
              state.selected,
              footer,
              &typed,
            );
            if let (Some(index), Some(resp)) = (clicked, resp.as_ref()) {
              if let Some(item) = state.suggestions.get(index).cloned() {
                accept_suggestion(ui, resp, state, &item);
              }
            }
          }
        });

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