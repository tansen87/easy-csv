//! Standalone execution-history dialog (React `ExecutionHistoryDialog`):
//! centred draggable modal with a header search box, refresh/close actions,
//! collapsible rows and a compact output summary (duration / version /
//! columns / rows / bytes / first preview lines).

use cpui::{Align, CursorIcon, IconName, Key, Style, Ui};

use crate::i18n::{Locale, t};
use crate::workbench::{HistoryRecord, OutputSummary, Workbench, now_local_string};

pub const HISTORY_DIALOG_KEY: &str = "execution-history";

#[derive(Default)]
pub struct HistoryDialogState {
  pub open: bool,
  pub search: String,
  /// Expanded record key (database id, or a negative fallback for legacy rows).
  pub expanded: Option<i64>,
  pub loading: bool,
  /// Header drag: `(pointer_x, pointer_y, offset_x, offset_y)` at press.
  pub dragging: Option<(f32, f32, f32, f32)>,
  pub offset: (f32, f32),
}

pub enum HistoryDialogAction {
  None,
  Refresh,
  Close,
}

fn status_label(locale: Locale, status: &str) -> String {
  match status {
    "success" => t(locale, "history_status_success").to_string(),
    "error" => t(locale, "history_status_error").to_string(),
    "cancelled" => t(locale, "history_status_cancelled").to_string(),
    other => other.to_string(),
  }
}

fn format_duration(ms: u64) -> String {
  if ms >= 1000 {
    format!("{:.1} s", ms as f64 / 1000.0)
  } else {
    format!("{ms} ms")
  }
}

fn format_bytes(bytes: u64) -> String {
  if bytes < 1024 {
    format!("{bytes} B")
  } else if bytes < 1024 * 1024 {
    format!("{:.1} KB", bytes as f64 / 1024.0)
  } else {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
  }
}

/// Thousands separator (`16` → `16`, `12345` → `12,345`).
pub(crate) fn format_count(value: u64) -> String {
  let digits = value.to_string();
  let mut out = String::with_capacity(digits.len() + digits.len() / 3);
  for (index, ch) in digits.chars().enumerate() {
    if index > 0 && (digits.len() - index) % 3 == 0 {
      out.push(',');
    }
    out.push(ch);
  }
  out
}

/// `MM-DD HH:mm:ss` for the current year, `YY-MM-DD HH:mm` otherwise.
fn format_started_at(value: &str, current_year: &str) -> String {
  if value.len() < 19 {
    return value.to_string();
  }
  let date = &value[0..10];
  let time = &value[11..19];
  let year = &date[0..4];
  let month_day = &date[5..10];
  if year == current_year {
    format!("{month_day} {time}")
  } else {
    format!("{}-{month_day} {}", &date[2..4], &time[0..5])
  }
}

fn record_key(entry: &HistoryRecord, index: usize) -> i64 {
  entry.id.unwrap_or(-(index as i64) - 1)
}

pub fn render_history_dialog(
  ui: &mut Ui<'_>,
  wb: &Workbench,
  state: &mut HistoryDialogState,
  locale: Locale,
) -> HistoryDialogAction {
  if !state.open {
    return HistoryDialogAction::None;
  }
  let mut action = HistoryDialogAction::None;
  let theme = ui.theme().clone();
  let window = ui.window_size();
  let panel_w = (window.0 - 32.0).clamp(300.0, 672.0);
  let panel_h = (window.1 * 0.80).clamp(220.0, (window.1 - 16.0).max(220.0));
  let base_x = ((window.0 - panel_w) / 2.0).max(0.0);
  let base_y = ((window.1 - panel_h) / 2.0).max(0.0);
  let pointer = ui.input().pointer;

  // Drag the dialog by its header (never from the search box or the two icon
  // buttons at the right end).
  if let Some((start_x, start_y, offset_x, offset_y)) = state.dragging {
    if ui.input().down {
      if let Some((px, py)) = pointer {
        state.offset = (offset_x + (px - start_x), offset_y + (py - start_y));
      }
      ui.set_cursor(CursorIcon::Grabbing);
    } else {
      state.dragging = None;
    }
  }
  // Keep at least 80px of the dialog reachable on every side.
  let min_x = -(base_x + panel_w - 80.0);
  let max_x = (window.0 - base_x - 80.0).max(min_x);
  let min_y = -(base_y + 52.0 - 36.0);
  let max_y = (window.1 - base_y - 52.0).max(min_y);
  state.offset.0 = state.offset.0.clamp(min_x, max_x);
  state.offset.1 = state.offset.1.clamp(min_y, max_y);
  let x = base_x + state.offset.0;
  let y = base_y + state.offset.1;

  let current_year = {
    let now = now_local_string();
    now.get(0..4).unwrap_or("").to_string()
  };

  let query = state.search.trim().to_lowercase();
  let indexed: Vec<(usize, &HistoryRecord)> = wb
    .history
    .iter()
    .enumerate()
    .filter(|(_, entry)| {
      if query.is_empty() {
        return true;
      }
      let hay = [
        entry.tab_name.as_str(),
        entry.tab_id.as_str(),
        entry.version_id.as_deref().unwrap_or(""),
        &status_label(locale, &entry.status),
        entry.started_at.as_str(),
      ]
      .join(" ")
      .to_lowercase();
      hay.contains(&query)
    })
    .collect();
  let displayed_count = indexed.len();
  let unit = t(locale, "history_count_unit");
  let count_text = if unit.is_empty() {
    displayed_count.to_string()
  } else {
    format!("{displayed_count} {unit}")
  };

  // Start a drag when the primary button goes down inside the header strip.
  if state.dragging.is_none() && ui.input().down {
    if let Some((px, py)) = pointer {
      let search_left = x + (panel_w - 240.0) / 2.0;
      let in_search = !wb.history.is_empty()
        && px >= search_left
        && px <= search_left + 240.0
        && py <= y + 52.0;
      let in_buttons = px >= x + panel_w - 72.0;
      if px >= x && px <= x + panel_w && py >= y && py <= y + 52.0 && !in_search && !in_buttons {
        state.dragging = Some((px, py, state.offset.0, state.offset.1));
      }
    }
  }
  if state.dragging.is_some() {
    ui.set_cursor(CursorIcon::Grabbing);
  } else if pointer.is_some_and(|(px, py)| {
    px >= x && px <= x + panel_w && py >= y && py <= y + 52.0
  }) {
    ui.set_cursor(CursorIcon::Grab);
  }

  ui.stack().absolute().inset(0.0).children(|ui| {
    let ((), backdrop) = ui
      .container(Style::row().w_fill().h_fill().bg(theme.foreground.alpha(0.20)))
      .children_with_response(|ui| {
        ui.container(
          Style::column()
            .absolute()
            .left(x.max(0.0))
            .top(y.max(0.0))
            .w(panel_w)
            .h(panel_h)
            .rounded(8.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(40.0, 16.0, theme.foreground.alpha(0.22)),
        )
        .children(|ui| {
          // Header: hand glyph · title · count · centred search · refresh/close.
          ui.stack().w_fill().h(52.0).children(|ui| {
            ui.row()
              .w_fill()
              .h_fill()
              .px(20.0)
              .gap(10.0)
              .items_center()
              .children(|ui| {
                ui.icon(IconName::GripHorizontal)
                  .size(14.0)
                  .text_color(theme.muted_foreground);
                ui.text(t(locale, "execution_history"))
                  .font_medium()
                  .text_size(15.0)
                  .text_color(theme.foreground);
                ui.text(count_text.clone())
                  .mono()
                  .tabular_nums(true)
                  .text_size(10.5)
                  .text_color(theme.muted_foreground);
                ui.spacer();
                if ui
                  .button("")
                  .icon(IconName::Refresh)
                  .small()
                  .ghost()
                  .icon_only()
                  .tooltip(t(locale, "history_refresh"))
                  .loading(state.loading)
                  .clicked()
                {
                  action = HistoryDialogAction::Refresh;
                }
                if ui
                  .button("")
                  .icon(IconName::Close)
                  .small()
                  .ghost()
                  .icon_only()
                  .tooltip(t(locale, "header_close"))
                  .clicked()
                {
                  action = HistoryDialogAction::Close;
                }
              });
            if !wb.history.is_empty() {
              ui.container(
                Style::row()
                  .absolute()
                  .left((panel_w - 240.0) / 2.0)
                  .top(12.0)
                  .w(240.0)
                  .h(28.0)
                  .px(10.0)
                  .gap(6.0)
                  .items_center()
                  .rounded(6.0)
                  .bg(theme.muted),
              )
              .children(|ui| {
                ui.icon(IconName::Search)
                  .size(13.0)
                  .text_color(theme.muted_foreground);
                ui.text_input(&mut state.search)
                  .placeholder(t(locale, "history_search_placeholder"))
                  .unframed()
                  .w_fill()
                  .response();
              });
            }
          });
          ui.container(Style::row().w_fill().h(1.0).bg(theme.border))
            .children(|_| {});

          ui.scroll().w_fill().fill().gap(0.0).children(|ui| {
            ui.column().w_fill().py(4.0).children(|ui| {
              if state.loading && wb.history.is_empty() {
                ui.container(Style::row().w_fill().px(20.0).py(24.0)).children(|ui| {
                  ui.text(t(locale, "history_loading"))
                    .text_size(12.5)
                    .text_color(theme.muted_foreground);
                });
              } else if wb.history.is_empty() {
                ui.container(
                  Style::column().w_fill().px(20.0).py(24.0).gap(2.0),
                )
                .children(|ui| {
                  ui.text(t(locale, "no_history_yet"))
                    .font_medium()
                    .text_size(12.5)
                    .text_color(theme.muted_foreground);
                  ui.text(t(locale, "history_empty_hint"))
                    .text_size(11.5)
                    .text_color(theme.muted_foreground.alpha(0.70));
                });
              } else if indexed.is_empty() {
                ui.container(Style::row().w_fill().px(20.0).py(24.0)).children(|ui| {
                  ui.text(t(locale, "history_no_matches"))
                    .font_medium()
                    .text_size(12.5)
                    .text_color(theme.muted_foreground);
                });
              } else {
                let row_count = indexed.len();
                for (position, (source_index, entry)) in indexed.into_iter().enumerate() {
                  let key = record_key(entry, source_index);
                  let expanded = state.expanded == Some(key);
                  ui.stack().w_fill().children(|ui| {
                    ui.column().w_fill().children(|ui| {
                      let ((), row) = ui
                        .container(
                          Style::row()
                            .w_fill()
                            .h(56.0)
                            .px(20.0)
                            .gap(8.0)
                            .items_center(),
                        )
                        .hover(|s| s.bg(theme.muted.alpha(0.30)))
                        .children_with_response(|ui| {
                          let id_text = entry
                            .id
                            .map(|id| format!("{id:03}"))
                            .unwrap_or_else(|| "—".to_string());
                          ui.text(id_text)
                            .w(28.0)
                            .mono()
                            .tabular_nums(true)
                            .text_size(10.5)
                            .text_color(theme.muted_foreground);
                          let dot_color = match entry.status.as_str() {
                            "success" => theme.success,
                            "error" => theme.danger,
                            _ => theme.warning,
                          };
                          ui.container(
                            Style::row().w(6.0).h(6.0).rounded(3.0).bg(dot_color),
                          )
                          .children(|_| {});
                          ui.text(status_label(locale, &entry.status))
                            .w(64.0)
                            .text_size(11.0)
                            .text_color(theme.muted_foreground);
                          let name = if entry.tab_name.trim().is_empty() {
                            entry.tab_id.clone()
                          } else {
                            entry.tab_name.clone()
                          };
                          ui.text(name)
                            .truncate()
                            .w_fill()
                            .font_medium()
                            .text_size(13.0)
                            .text_color(theme.foreground);
                          ui.text(format_started_at(&entry.started_at, &current_year))
                            .w(92.0)
                            .mono()
                            .tabular_nums(true)
                            .text_size(10.5)
                            .text_color(theme.muted_foreground);
                          ui.text(format_duration(entry.duration_ms))
                            .w(48.0)
                            .text_align(Align::End)
                            .mono()
                            .tabular_nums(true)
                            .text_size(10.5)
                            .text_color(theme.muted_foreground);
                          ui.text(format!(
                            "{} {}",
                            format_count(entry.rows),
                            t(locale, "history_rows_unit")
                          ))
                          .w(72.0)
                          .text_align(Align::End)
                          .mono()
                          .tabular_nums(true)
                          .text_size(10.5)
                          .text_color(theme.muted_foreground);
                          ui.container(
                            Style::row().w(20.0).items_center().justify_center(),
                          )
                          .children(|ui| {
                            ui.icon(if expanded {
                              IconName::ChevronDown
                            } else {
                              IconName::ChevronRight
                            })
                            .size(14.0)
                            .text_color(theme.muted_foreground);
                          });
                        });
                      if row.clicked() {
                        state.expanded = if expanded { None } else { Some(key) };
                      }
                      if expanded {
                        let parsed = OutputSummary::parse(&entry.output_summary);
                        let legacy_raw = if parsed.is_none()
                          && !entry.output_summary.trim().is_empty()
                        {
                          Some(entry.output_summary.trim().to_string())
                        } else {
                          None
                        };
                        let columns = parsed.as_ref().map(|s| s.columns).unwrap_or(0);
                        let rows = parsed
                          .as_ref()
                          .map(|s| s.rows)
                          .unwrap_or(entry.rows);
                        let bytes = parsed.as_ref().map(|s| s.bytes).unwrap_or(0);
                        let preview = parsed
                          .as_ref()
                          .map(|s| s.preview.clone())
                          .unwrap_or_else(|| legacy_raw.into_iter().collect());
                        let version = entry
                          .version_id
                          .as_deref()
                          .filter(|value| !value.is_empty())
                          .map(|value| value.chars().take(6).collect::<String>())
                          .unwrap_or_else(|| "—".to_string());
                        ui.column()
                          .w_fill()
                          .bg(theme.muted.alpha(0.20))
                          .children(|ui| {
                            ui.container(
                              Style::row().w_fill().h(1.0).bg(theme.border),
                            )
                            .children(|_| {});
                            ui.container(
                              Style::column()
                                .w_fill()
                                .px(20.0)
                                .pl(48.0)
                                .pt(12.0)
                                .pb(16.0)
                                .gap(10.0),
                            )
                            .children(|ui| {
                              ui.row().w_fill().gap(28.0).children(|ui| {
                                for (label, value) in [
                                  (
                                    t(locale, "history_duration"),
                                    format_duration(entry.duration_ms),
                                  ),
                                  (t(locale, "history_version"), version),
                                  (t(locale, "history_columns"), columns.to_string()),
                                  (
                                    t(locale, "history_rows"),
                                    format_count(rows),
                                  ),
                                  (
                                    t(locale, "history_bytes"),
                                    format_bytes(bytes),
                                  ),
                                ] {
                                  ui.column().gap(2.0).children(|ui| {
                                    ui.text(label)
                                      .text_size(10.5)
                                      .text_color(theme.muted_foreground);
                                    ui.text(value)
                                      .mono()
                                      .tabular_nums(true)
                                      .text_size(12.5)
                                      .text_color(theme.foreground);
                                  });
                                }
                              });
                              if !preview.is_empty() {
                                ui.column().w_fill().gap(4.0).children(|ui| {
                                  ui.text(
                                    t(locale, "history_output_preview")
                                      .replace("{n}", &preview.len().to_string()),
                                  )
                                  .text_size(10.5)
                                  .text_color(theme.muted_foreground);
                                  ui.container(
                                    Style::column()
                                      .w_fill()
                                      .p(8.0)
                                      .rounded(6.0)
                                      .bg(theme.surface)
                                      .border(1.0, theme.border),
                                  )
                                  .children(|ui| {
                                    ui.text(preview.join("\n"))
                                      .w_fill()
                                      .mono()
                                      .text_size(11.0)
                                      .line_height(18.0)
                                      .text_color(theme.foreground);
                                  });
                                });
                              }
                            });
                          });
                      }
                      if position + 1 < row_count {
                        ui.container(
                          Style::row().w_fill().h(1.0).bg(theme.border),
                        )
                        .children(|_| {});
                      }
                    });
                    if expanded {
                      ui.container(
                        Style::column()
                          .absolute()
                          .left(0.0)
                          .top(0.0)
                          .bottom(0.0)
                          .w(2.0)
                          .bg(theme.accent),
                      )
                      .children(|_| {});
                    }
                  });
                }
              }
            });
          });
        });
      });
    if backdrop.clicked() {
      action = HistoryDialogAction::Close;
    }
  });
  if ui.input().keys.contains(&Key::Escape) {
    action = HistoryDialogAction::Close;
  }
  action
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn count_and_duration_formatting_matches_react_helpers() {
    assert_eq!(format_count(0), "0");
    assert_eq!(format_count(999), "999");
    assert_eq!(format_count(1000), "1,000");
    assert_eq!(format_count(1234567), "1,234,567");
    assert_eq!(format_duration(320), "320 ms");
    assert_eq!(format_duration(1260), "1.3 s");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(2048), "2.0 KB");
    assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
  }

  #[test]
  fn started_at_uses_current_year_without_year_prefix() {
    assert_eq!(
      format_started_at("2026-12-28 09:41:07", "2026"),
      "12-28 09:41:07"
    );
    assert_eq!(
      format_started_at("2025-03-05 18:02:59", "2026"),
      "25-03-05 18:02"
    );
    assert_eq!(format_started_at("bad", "2026"), "bad");
  }
}