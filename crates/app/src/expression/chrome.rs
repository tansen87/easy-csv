//! Shared visual chrome for the CPUI expression and DuckDB SQL editors. The
//! measurements follow the v0.8.10 React `ExpressionEditor` / `DuckdbEditor`
//! components and their `measurePopover` helper: 420px popover, 28px rows,
//! 3–6 visible rows, 4px gap and a 32px footer.

use cpui::{Align, Rect, Style, Theme, Ui};

pub const POPUP_WIDTH: f32 = 420.0;
pub const POPUP_ROW_HEIGHT: f32 = 28.0;
pub const POPUP_MIN_ROWS: f32 = 3.0;
pub const POPUP_MAX_ROWS: f32 = 6.0;
/// List padding (4px top + 4px bottom) plus the 32px footer.
pub const POPUP_CHROME: f32 = 40.0;
pub const POPUP_FOOTER_HEIGHT: f32 = 32.0;
pub const POPUP_GAP: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct PopoverPlacement {
  pub left: f32,
  pub top: f32,
  pub width: f32,
  pub list_height: f32,
}

/// CPUI lays out multiline text at `(font_size * 1.5).max(line).round()`;
/// the monospace font's natural line height stays below that multiple.
pub fn line_advance(font_size: f32) -> f32 {
  (font_size * 1.5).round().max(1.0)
}

/// Estimate a mono text width in logical pixels (ASCII ~0.6em, CJK ~1em).
pub fn estimate_text_width(text: &str, font_size: f32) -> f32 {
  text
    .chars()
    .map(|ch| {
      if ch.is_ascii() {
        font_size * 0.6
      } else {
        font_size
      }
    })
    .sum()
}

/// Approximate the number of visual lines in an editor of `width` px, used
/// for the reference's auto-grow height (expression 210–330, SQL 240–400).
pub fn estimate_editor_height(
  text: &str,
  font_size: f32,
  padding: f32,
  width: f32,
  min_height: f32,
  max_height: f32,
) -> f32 {
  let content_width = (width - padding * 2.0).max(font_size * 4.0);
  let chars_per_line = (content_width / (font_size * 0.6)).max(8.0);
  let mut rows = 0.0_f32;
  for line in text.split('\n') {
    let units: f32 = line
      .chars()
      .map(|ch| if ch.is_ascii() { 1.0 } else { 1.7 })
      .sum();
    rows += (units / chars_per_line).ceil().max(1.0);
  }
  let height = padding * 2.0 + rows * line_advance(font_size);
  height.clamp(min_height, max_height)
}

/// Port of `measurePopover`: anchor the popover under the word being typed,
/// flip above when the bottom is tight, and keep it inside the editor box.
/// `caret_rect` and `editor` are in screen coordinates; the returned left/top
/// are relative to the editor's border box.
pub fn measure_popover(
  editor: Rect,
  caret_rect: Rect,
  word_start_x: f32,
  font_size: f32,
) -> PopoverPlacement {
  let line_h = line_advance(font_size);
  let visible_top = caret_rect.y - editor.y;
  let below = editor.h - visible_top - line_h - POPUP_GAP;
  let above = visible_top - POPUP_GAP;
  let width = POPUP_WIDTH.min((editor.w - 8.0).max(180.0));
  let left = (word_start_x - editor.x - 2.0).clamp(0.0, (editor.w - width).max(0.0));

  let min_popup = POPUP_MIN_ROWS * POPUP_ROW_HEIGHT + POPUP_CHROME;
  let above_caret = !(below >= min_popup || below >= above);
  let available = if above_caret { above } else { below };
  let rows = ((available - POPUP_CHROME) / POPUP_ROW_HEIGHT)
    .floor()
    .clamp(POPUP_MIN_ROWS, POPUP_MAX_ROWS);
  let list_height = rows * POPUP_ROW_HEIGHT + 8.0;
  let total = list_height + POPUP_FOOTER_HEIGHT;
  let raw_top = if above_caret {
    visible_top - POPUP_GAP - total
  } else {
    visible_top + line_h + POPUP_GAP
  };
  let top = raw_top.clamp(0.0, (editor.h - total).max(0.0));
  PopoverPlacement {
    left,
    top,
    width,
    list_height,
  }
}

#[derive(Clone, Debug)]
pub struct PopupRow {
  pub code: &'static str,
  pub label: String,
  pub signature: Option<String>,
  pub prefix_chars: usize,
}

#[derive(Clone, Debug)]
pub enum PopupFooter {
  Match { kind: String, description: String },
  NoMatch { label: String, word: String },
}

fn kbd(ui: &mut Ui<'_>, theme: &Theme, label: &str) {
  ui.container(
    Style::row()
      .h(18.0)
      .px(4.0)
      .items_center()
      .rounded(4.0)
      .border(1.0, theme.border)
      .bg(theme.surface),
  )
  .children(|ui| {
    ui.text(label.to_string())
      .mono()
      .text_size(10.0)
      .text_color(theme.muted_foreground);
  });
}

fn hyphen(ui: &mut Ui<'_>, theme: &Theme) {
  ui.container(Style::row().w_fill().h(1.0).bg(theme.foreground.alpha(
    if crate::theme::is_dark(theme) {
      0.09
    } else {
      0.08
    },
  )))
  .children(|_| {});
}

/// Draw the autocomplete popover at the placement computed above. Returns the
/// index of a clicked suggestion, if any. `typed_word` is the lowercase word
/// already matched, used to tint the prefix in primary color.
pub fn render_popup(
  ui: &mut Ui<'_>,
  theme: &Theme,
  placement: PopoverPlacement,
  rows: &[PopupRow],
  selected: usize,
  footer: PopupFooter,
  _typed_word: &str,
) -> Option<usize> {
  let mut clicked_row = None;
  let no_match = rows.is_empty();
  let list_height = if no_match { 0.0 } else { placement.list_height };
  let height = list_height + POPUP_FOOTER_HEIGHT;
  let popover_bg = crate::theme::popover(theme);
  let active_bg = theme.accent.alpha(if crate::theme::is_dark(theme) {
    0.14
  } else {
    0.10
  });

  ui.container(
    Style::column()
      .absolute()
      .left(placement.left)
      .top(placement.top)
      .w(placement.width)
      .h(height)
      .rounded(8.0)
      .bg(popover_bg)
      .border(1.0, theme.border)
      .shadow(24.0, 8.0, theme.foreground.alpha(0.16)),
  )
  .children(|ui| {
    if !rows.is_empty() {
      ui.scroll().w_fill().h(list_height).p(4.0).children(|ui| {
        for (index, row) in rows.iter().enumerate() {
          let active = index == selected;
          let ((), resp) = ui
            .container(
              Style::row()
                .w_fill()
                .h(POPUP_ROW_HEIGHT)
                .px(8.0)
                .gap(10.0)
                .items_center()
                .rounded(4.0)
                .bg(if active {
                  active_bg
                } else {
                  popover_bg.alpha(0.0)
                }),
            )
            .hover(|s| {
              s.bg(if active {
                active_bg
              } else {
                theme.muted.alpha(0.55)
              })
            })
            .children_with_response(|ui| {
              if active {
                ui.container(
                  Style::row()
                    .absolute()
                    .left(0.0)
                    .top(4.0)
                    .bottom(4.0)
                    .w(2.0)
                    .rounded(1.0)
                    .bg(theme.accent),
                )
                .children(|_| {});
              }
              ui.text(row.code)
                .w(24.0)
                .mono()
                .text_size(10.0)
                .text_color(if active {
                  theme.accent
                } else {
                  theme.muted_foreground.alpha(0.70)
                });
              let prefix_chars = row.prefix_chars.min(row.label.chars().count());
              let prefix: String = row.label.chars().take(prefix_chars).collect();
              let rest: String = row.label.chars().skip(prefix_chars).collect();
              let has_prefix = !prefix.is_empty();
              ui.row().w_fill().gap(0.0).items_center().children(|ui| {
                if has_prefix {
                  ui.text(prefix)
                    .mono()
                    .font_medium()
                    .text_size(13.0)
                    .text_color(theme.accent);
                }
                if !rest.is_empty() {
                  ui.text(rest)
                    .mono()
                    .font_medium()
                    .text_size(13.0)
                    .text_color(theme.foreground);
                }
              });
              if let Some(signature) = &row.signature {
                ui.text(signature.clone())
                  .w(170.0)
                  .truncate()
                  .text_align(Align::End)
                  .mono()
                  .text_size(11.0)
                  .text_color(theme.muted_foreground);
              }
            });
          if resp.clicked() {
            clicked_row = Some(index);
          }
        }
      });
      hyphen(ui, theme);
    } else {
      hyphen(ui, theme);
    }
    ui.container(
      Style::row()
        .w_fill()
        .h(POPUP_FOOTER_HEIGHT)
        .px(10.0)
        .gap(8.0)
        .items_center(),
    )
    .children(|ui| match &footer {
      PopupFooter::Match { kind, description } => {
        ui.row().w_fill().gap(0.0).items_center().children(|ui| {
          ui.text(kind.clone())
            .font_medium()
            .text_size(11.5)
            .text_color(theme.foreground);
          if !description.is_empty() {
            ui.text(format!(" · {description}"))
              .text_size(11.5)
              .text_color(theme.muted_foreground)
              .truncate();
          }
        });
        ui.row().gap(4.0).items_center().children(|ui| {
          kbd(ui, theme, "↑↓");
          kbd(ui, theme, "Tab");
          kbd(ui, theme, "Esc");
        });
      }
      PopupFooter::NoMatch { label, word } => {
        ui.row().w_fill().gap(4.0).items_center().children(|ui| {
          ui.text(label.clone())
            .text_size(11.5)
            .text_color(theme.muted_foreground);
          ui.text(format!("“{word}”"))
            .mono()
            .text_size(11.5)
            .text_color(theme.foreground);
        });
        kbd(ui, theme, "Esc");
      }
    });
  });
  clicked_row
}
