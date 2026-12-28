//! Shared chrome for the wide file-tool dialogs (Tauri v0.8.10
//! `max-w-3xl` / `max-w-4xl` sheets): a centred custom overlay with a muted
//! header, scrollable body, footer strip and rounded `border-border/50`
//! section cards. CPUI's built-in `dialog` is capped around 480px, so these
//! sheets are drawn like the settings modal and refresh their dialog key each
//! frame to stay open.

use cpui::{IconName, Key, Style, Theme, Ui};

use crate::i18n::{Locale, t};

/// Open the dialog state (kept alive for the lifetime of the sheet).
pub fn hold_modal(ui: &mut Ui<'_>, key: &str) {
  ui.open_dialog(key);
}

/// Draw the modal shell. Returns `true` when the request was dismissed (close
/// button / scrim / Escape) and `dismissable` was true; callers then skip any
/// actions collected during the frame.
pub fn tool_modal(
  ui: &mut Ui<'_>,
  key: &str,
  locale: Locale,
  title: &str,
  width: f32,
  height_frac: f32,
  max_height: f32,
  dismissable: bool,
  scroll_to_end: bool,
  body: impl FnOnce(&mut Ui<'_>),
  footer: impl FnOnce(&mut Ui<'_>),
) -> bool {
  if !ui.is_dialog_open(key) {
    return false;
  }
  hold_modal(ui, key);
  let theme = ui.theme().clone();
  let window = ui.window_size();
  let panel_w = width.min((window.0 - 32.0).max(320.0));
  let panel_h = (window.1 * height_frac)
    .min(max_height)
    .min((window.1 - 16.0).max(220.0))
    .max(220.0);
  let panel_x = ((window.0 - panel_w) / 2.0).max(0.0);
  let panel_y = ((window.1 - panel_h) / 2.0).max(0.0);
  let mut close_clicked = false;
  let mut scrim_clicked = false;

  ui.stack().absolute().inset(0.0).children(|ui| {
    let ((), backdrop) = ui
      .container(Style::row().w_fill().h_fill().bg(theme.foreground.alpha(0.20)))
      .children_with_response(|ui| {
        ui.container(
          Style::column()
            .absolute()
            .left(panel_x)
            .top(panel_y)
            .w(panel_w)
            .h(panel_h)
            .rounded(8.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(40.0, 16.0, theme.foreground.alpha(0.22)),
        )
        .children(|ui| {
          ui.container(
            Style::row()
              .w_fill()
              .h(46.0)
              .px(16.0)
              .gap(8.0)
              .items_center()
              .bg(theme.muted.alpha(0.18)),
          )
          .children(|ui| {
            ui.text(title)
              .font_medium()
              .text_size(14.0)
              .text_color(theme.foreground);
            ui.spacer();
            if ui
              .button("")
              .icon(IconName::Close)
              .small()
              .ghost()
              .icon_only()
              .tooltip(t(locale, "header_close"))
              .clicked()
            {
              close_clicked = true;
            }
          });
          hairline(ui, &theme);
          let ((), body_area) = ui
            .scroll()
            .w_fill()
            .fill()
            .p(16.0)
            .gap(12.0)
            .children_with_response(body);
          if scroll_to_end {
            ui.scroll_to_end(&body_area);
          }
          hairline(ui, &theme);
          ui.container(
            Style::column()
              .w_fill()
              .px(16.0)
              .py(10.0)
              .bg(theme.muted.alpha(0.18)),
          )
          .children(footer);
        });
      });
    if backdrop.clicked() {
      scrim_clicked = true;
    }
  });

  let escape = ui.input().keys.contains(&Key::Escape);
  let dismissed = close_clicked || scrim_clicked || escape;
  if dismissed && dismissable {
    ui.close_dialog(key);
    return true;
  }
  false
}

pub fn hairline(ui: &mut Ui<'_>, theme: &Theme) {
  ui.container(
    Style::row()
      .w_fill()
      .h(1.0)
      .bg(theme.border.alpha(0.50)),
  )
  .children(|_| {});
}

/// Rounded `rounded-lg border border-border/50 p-3` section card with an
/// optional numbered heading (`StepSection`).
pub fn tool_section(
  ui: &mut Ui<'_>,
  theme: &Theme,
  index: Option<usize>,
  title: &str,
  body: impl FnOnce(&mut Ui<'_>),
) {
  ui.container(
    Style::column()
      .w_fill()
      .p(12.0)
      .gap(10.0)
      .rounded(8.0)
      .border(1.0, theme.border.alpha(0.50)),
  )
  .children(|ui| {
    if !title.is_empty() || index.is_some() {
      ui.row().w_fill().gap(8.0).items_center().children(|ui| {
        if let Some(number) = index {
          ui.container(
            Style::row()
              .w(20.0)
              .h(20.0)
              .rounded(10.0)
              .items_center()
              .justify_center()
              .bg(theme.accent.alpha(0.10)),
          )
          .children(|ui| {
            ui.text(number.to_string())
              .mono()
              .tabular_nums(true)
              .text_size(10.5)
              .text_color(theme.accent);
          });
        }
        ui.text(title)
          .font_medium()
          .text_size(12.5)
          .text_color(theme.foreground);
      });
    }
    body(ui);
  });
}

/// `grid grid-cols-4 gap-2` stat cells (rounded muted tiles, 11px label,
/// 14px medium value).
pub fn stat_cells(ui: &mut Ui<'_>, theme: &Theme, stats: &[(String, String)]) {
  for chunk in stats.chunks(4) {
    ui.row().w_fill().gap(8.0).items_stretch().children(|ui| {
      for (label, value) in chunk {
        ui.container(
          Style::column()
            .w_fill()
            .gap(2.0)
            .p(8.0)
            .rounded(6.0)
            .bg(theme.muted.alpha(0.55)),
        )
        .children(|ui| {
          ui.text(label.clone())
            .text_size(11.0)
            .text_color(theme.muted_foreground);
          ui.text(value.clone())
            .font_medium()
            .text_size(14.0)
            .text_color(theme.foreground);
        });
      }
      for _ in chunk.len()..4 {
        ui.container(Style::row().w_fill()).children(|_| {});
      }
    });
  }
}

pub fn format_elapsed(ms: u64) -> String {
  if ms < 1000 {
    format!("{ms} ms")
  } else {
    format!("{:.2}s", ms as f64 / 1000.0)
  }
}

pub fn format_bytes(bytes: usize) -> String {
  const KB: f64 = 1024.0;
  const MB: f64 = KB * 1024.0;
  let value = bytes as f64;
  if value >= MB {
    format!("{:.1} MB", value / MB)
  } else if value >= KB {
    format!("{:.1} KB", value / KB)
  } else {
    format!("{bytes} B")
  }
}

pub fn format_count(value: usize) -> String {
  // Thousands separators for large counts, matching `toLocaleString()`.
  let digits = value.to_string();
  let mut out = String::new();
  for (index, ch) in digits.chars().enumerate() {
    if index > 0 && (digits.len() - index) % 3 == 0 {
      out.push(',');
    }
    out.push(ch);
  }
  out
}