//! M3 right-side ViewDock (design 076 option A): one active panel from
//! Versions / Profile / Variables / Lineage plus a 40px icon rail.

use std::collections::HashSet;

use cpui::{CursorIcon, IconName, Key, Style, Ui};

use crate::flow::FlowState;
use crate::i18n::{Locale, t};

use super::{
  VersionEntry, ViewPanel, now_local_string, one_line, pipeline_id_for_tab, serialize_versions,
};

/// Deferred background work requested while rendering the dock.
#[derive(Default)]
pub struct ViewDockActions {
  /// `(tab_id, path, delimiter)`
  pub load_profile: Option<(String, String, String)>,
  /// `(tab_id, pipeline_id)`
  pub load_versions: Option<(String, String)>,
  /// `(tab_id, pipeline_id, serialized_versions)`
  pub save_versions: Option<(String, String, String)>,
  /// A version was restored into the active canvas.
  pub graph_changed: bool,
  /// A ViewDock text input has keyboard focus; the canvas should yield editing shortcuts.
  pub text_focused: bool,
  pub ai_load_key: Option<String>,
  pub ai_load_sessions: bool,
  pub ai_load_session: Option<String>,
  pub ai_send: Option<(u64, easycsv_core::ai::AIRequest)>,
  pub ai_save: Option<(String, String, String)>,
  pub ai_rename: Option<(String, String)>,
  pub ai_delete: Option<String>,
  pub ai_feedback: Option<String>,
  pub ai_correction: Option<String>,
  pub open_settings: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColumnLineage {
  pub output: String,
  pub source: String,
  pub steps: Vec<String>,
  pub removed: bool,
}

fn split_selection(raw: &str) -> Vec<String> {
  raw
    .split(|ch| ch == ',' || ch == '|')
    .map(|part| part.trim())
    .filter(|part| !part.is_empty())
    .map(|part| part.to_string())
    .collect()
}

fn param_value(command: &easycsv_core::pipeline::PipelineCommand, name: &str) -> String {
  command
    .parameters
    .iter()
    .find(|param| param.name == name)
    .map(|param| param.value.clone())
    .unwrap_or_default()
}

fn looks_like_selector_pattern(selector: &str) -> bool {
  selector.contains('-')
    || selector.contains("..")
    || selector.contains('*')
    || selector.contains('[')
}

/// Lightweight column lineage for the dock: tracks how each source column is
/// carried through `select`, `drop` and all other steps in pipeline order.
pub fn compute_column_lineage(headers: &[String], flow: &FlowState) -> Vec<ColumnLineage> {
  struct Track {
    output: String,
    source: String,
    steps: Vec<String>,
  }

  let mut tracks: Vec<Track> = headers
    .iter()
    .map(|header| Track {
      output: header.clone(),
      source: header.clone(),
      steps: Vec::new(),
    })
    .collect();
  let mut removed: Vec<ColumnLineage> = Vec::new();

  for step in flow.step_commands() {
    let name = step.command.name.clone();
    match name.as_str() {
      "select" => {
        let selection = param_value(&step.command, "selection");
        let selectors = split_selection(&selection);
        if selectors.is_empty() {
          continue;
        }
        let negatives: Vec<String> = selectors
          .iter()
          .filter_map(|selector| selector.strip_prefix('!').map(|name| name.to_string()))
          .collect();
        let positives: Vec<String> = selectors
          .iter()
          .filter(|selector| !selector.starts_with('!'))
          .cloned()
          .collect();
        let has_pattern = positives
          .iter()
          .any(|selector| looks_like_selector_pattern(selector));
        let mut next: Vec<Track> = Vec::new();
        if positives.is_empty() {
          for mut track in tracks {
            if !negatives
              .iter()
              .any(|neg| neg == &track.output || neg == &track.source)
            {
              track.steps.push(name.clone());
              next.push(track);
            }
          }
        } else if has_pattern {
          for mut track in tracks {
            if !negatives
              .iter()
              .any(|neg| neg == &track.output || neg == &track.source)
            {
              track.steps.push(name.clone());
              next.push(track);
            }
          }
        } else {
          let mut taken: HashSet<usize> = HashSet::new();
          for selector in positives {
            if negatives.iter().any(|neg| neg == &selector) {
              continue;
            }
            if let Some(index) = tracks
              .iter()
              .enumerate()
              .find(|(i, track)| {
                !taken.contains(i) && (track.output == selector || track.source == selector)
              })
              .map(|(i, _)| i)
            {
              taken.insert(index);
              let mut track = Track {
                output: tracks[index].output.clone(),
                source: tracks[index].source.clone(),
                steps: tracks[index].steps.clone(),
              };
              track.steps.push(name.clone());
              next.push(track);
            } else {
              next.push(Track {
                output: selector.clone(),
                source: "?".to_string(),
                steps: vec![name.clone()],
              });
            }
          }
        }
        tracks = next;
      }
      "drop" => {
        let selection = param_value(&step.command, "selection");
        let selectors = split_selection(&selection);
        let mut kept = Vec::new();
        for mut track in tracks {
          if selectors
            .iter()
            .any(|selector| selector == &track.output || selector == &track.source)
          {
            track.steps.push(name.clone());
            removed.push(ColumnLineage {
              output: track.output,
              source: track.source,
              steps: track.steps,
              removed: true,
            });
          } else {
            track.steps.push(name.clone());
            kept.push(track);
          }
        }
        tracks = kept;
      }
      _ => {
        for track in &mut tracks {
          track.steps.push(name.clone());
        }
      }
    }
  }

  let mut out: Vec<ColumnLineage> = tracks
    .into_iter()
    .map(|track| ColumnLineage {
      output: track.output,
      source: track.source,
      steps: track.steps,
      removed: false,
    })
    .collect();
  out.extend(removed);
  out
}

fn short_number(raw: &str) -> String {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return String::new();
  }
  if trimmed.chars().count() > 12 {
    format!("{}…", trimmed.chars().take(12).collect::<String>())
  } else {
    trimmed.to_string()
  }
}

/// Render the right-side ViewDock. When no panel is active nothing is drawn so
/// the caller's main column keeps the full window width.
pub fn render_view_dock(
  ui: &mut Ui<'_>,
  wb: &mut super::Workbench,
  active_idx: usize,
  locale: Locale,
  active_running: bool,
) -> ViewDockActions {
  let mut actions = ViewDockActions::default();
  let Some(panel) = wb.view_panel else {
    return actions;
  };
  let pointer_x = ui.input().pointer.map(|p| p.0);
  if let Some((start_x, start_w)) = wb.view_drag_start {
    if ui.input().down {
      if let Some(px) = pointer_x {
        wb.view_width = (start_w + (start_x - px)).clamp(280.0, 420.0);
        ui.set_cursor(CursorIcon::ResizeHorizontal);
      }
    } else {
      wb.view_drag_start = None;
    }
  }
  wb.view_width = wb.view_width.clamp(280.0, 420.0);
  let panel_width = wb.view_width;
  let theme = ui.theme();
  let is_ai = panel == ViewPanel::Ai;
  let panel_bg = if is_ai {
    crate::theme::canvas(&theme)
  } else {
    theme.surface
  };
  let mut close_panel = false;
  let mut pick_panel: Option<ViewPanel> = None;

  ui.stack().h_fill().children(|ui| {
    ui.row().h_fill().children(|ui| {
      // Left hairline separates the dock from the canvas (border-border-soft).
      ui.container(
        Style::row()
          .w(1.0)
          .h_fill()
          .bg(theme.foreground.alpha(0.08)),
      )
      .children(|_| {});
      // 4px resize grip on the dock's left edge (drag 280..420px).
      let ((), grip) = ui
        .container(Style::column().w(4.0).h_fill().bg(theme.foreground.alpha(0.0)))
        .hover(|s| s.bg(theme.accent.alpha(0.22)))
        .children_with_response(|_| {});
      if grip.hovered() || grip.pressed() {
        ui.set_cursor(CursorIcon::ResizeHorizontal);
      }
      if grip.pressed() {
        if let Some(px) = pointer_x {
          wb.view_drag_start = Some((px, panel_width));
        }
      }
      ui.column()
        .w(panel_width)
        .h_fill()
        .p(if is_ai { 0.0 } else { 12.0 })
        .gap(if is_ai { 0.0 } else { 8.0 })
        .bg(panel_bg)
        .children(|ui| {
          if !is_ai {
            ui.container(
              Style::row()
                .w_fill()
                .h(34.0)
                .gap(6.0)
                .items_center(),
            )
            .children(|ui| {
              ui.text(t(locale, panel.title_key()))
                .text_size(12.5)
                .font_medium()
                .text_color(theme.foreground);
              ui.spacer();
              if ui
                .button(t(locale, "header_close"))
                .icon(IconName::Close)
                .small()
                .ghost()
                .icon_only()
                .tooltip(t(locale, "header_close"))
                .clicked()
              {
                close_panel = true;
              }
            });
            ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.65)))
              .children(|_| {});
          }

          let tab = &mut wb.tabs[active_idx];

          match panel {
            ViewPanel::Profile => {
              if tab.file.is_some() && tab.profile.is_none() && !tab.profile_loading {
                tab.profile_loading = true;
                if let Some(file) = &tab.file {
                  actions.load_profile = Some((
                    tab.id.clone(),
                    file.path.clone(),
                    file.data.delimiter.clone(),
                  ));
                }
              }
              let mut refresh_profile = false;
              ui.scroll()
                .w_fill()
                .h_fill()
                .gap(8.0)
                .children(|ui| match &tab.profile {
                  None => {
                    if tab.profile_loading {
                      ui.row().gap(8).items_center().children(|ui| {
                        let _ = ui.spinner();
                        ui.text(t(locale, "profile_loading")).text_sm().muted();
                      });
                    } else {
                      ui.text(t(locale, "profile_empty")).text_sm().muted();
                    }
                  }
                  Some(Err(error)) => {
                    ui.text(t(locale, "profile_failed"))
                      .text_sm()
                      .text_color(theme.danger);
                    ui.text(one_line(error)).text_sm().muted();
                    if ui
                      .button(t(locale, "profile_refresh"))
                      .small()
                      .outline()
                      .clicked()
                    {
                      refresh_profile = true;
                    }
                  }
                  Some(Ok(rows)) => {
                    if ui
                      .button(t(locale, "profile_refresh"))
                      .small()
                      .outline()
                      .clicked()
                    {
                      refresh_profile = true;
                    }
                    if rows.len() < 2 {
                      ui.text(t(locale, "profile_no_data")).text_sm().muted();
                    } else {
                      let headers = &rows[0];
                      let col = |name: &str| headers.iter().position(|h| h == name);
                      let search_resp = ui
                        .text_input(&mut tab.profile_search)
                        .placeholder(t(locale, "profile_search_placeholder"))
                        .w_fill()
                        .response();
                      if search_resp.focused() {
                        actions.text_focused = true;
                      }
                      let needle = tab.profile_search.trim().to_lowercase();
                      let mut shown_fields = 0usize;
                      for row in &rows[1..] {
                        let cell = |name: &str| {
                          col(name)
                            .and_then(|index| row.get(index))
                            .map(|value| value.trim())
                            .unwrap_or("")
                        };
                        let field = cell("field");
                        if !needle.is_empty() && !field.to_lowercase().contains(&needle) {
                          continue;
                        }
                        shown_fields += 1;
                        let count = cell("count");
                        let empty = cell("count_empty");
                        let kind = cell("type");
                        let sum = cell("sum");
                        let mean = cell("mean");
                        let min = cell("min");
                        let max = cell("max");
                        let lex_first = cell("lex_first");
                        let lex_last = cell("lex_last");
                        let is_open = tab.profile_expanded.contains(field);
                        let ((), card_resp) = ui
                          .column()
                          .w_fill()
                          .gap(2)
                          .p(8)
                          .rounded(8)
                          .border(1.0, theme.border)
                          .hover(|s| s.border(1.0, theme.border.mix(theme.foreground, 0.25)))
                          .children_with_response(|ui| {
                            ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                              ui.text(if is_open { "▾" } else { "▸" })
                                .text_size(10.0)
                                .text_color(theme.muted_foreground);
                              ui.text(field.to_string())
                                .font_medium()
                                .text_color(theme.foreground);
                              ui.spacer();
                              if !kind.is_empty() {
                                ui.badge(kind.to_string());
                              }
                            });
                            ui.text(format!(
                              "{} {} · {} {}",
                              t(locale, "profile_non_empty"),
                              count,
                              t(locale, "profile_empty_count"),
                              empty
                            ))
                            .text_sm()
                            .muted();
                            if is_open {
                              let stats = if !sum.is_empty() && !mean.is_empty() {
                                format!("sum {} · mean {}", short_number(sum), short_number(mean))
                              } else if !min.is_empty() || !max.is_empty() {
                                format!("min {} · max {}", min, max)
                              } else if !lex_first.is_empty() {
                                format!("{} ~ {}", lex_first, lex_last)
                              } else {
                                String::new()
                              };
                              if !stats.is_empty() {
                                ui.text(stats).text_sm().muted();
                              }
                            }
                          });
                        if card_resp.clicked() {
                          if is_open {
                            tab.profile_expanded.remove(field);
                          } else {
                            tab.profile_expanded.insert(field.to_string());
                          }
                        }
                      }
                      if shown_fields == 0 && !needle.is_empty() {
                        ui.text(t(locale, "profile_no_match"))
                          .text_sm()
                          .muted();
                      }
                    }
                  }
                });
              if refresh_profile {
                tab.profile = None;
                tab.profile_loading = false;
              }
            }
            ViewPanel::Versions => {
              let pipeline_id = pipeline_id_for_tab(tab);
              if !tab.versions_loaded && !tab.versions_loading {
                tab.versions_loading = true;
                actions.load_versions = Some((tab.id.clone(), pipeline_id.clone()));
              }
              ui.text(format_args!("id: {}", pipeline_id))
                .text_sm()
                .muted();
              let mut save_clicked = false;
              let name_resp = ui
                .text_input(&mut tab.version_name)
                .placeholder(t(locale, "versions_save_placeholder"))
                .w_fill()
                .disabled(active_running)
                .response();
              if name_resp.focused() {
                actions.text_focused = true;
              }
              if ui
                .button(t(locale, "versions_save"))
                .small()
                .primary()
                .disabled(active_running || tab.versions_loading)
                .clicked()
              {
                save_clicked = true;
              }
              if let Some(message) = &tab.versions_message {
                ui.text(message).text_sm().muted();
              }
              if save_clicked {
                let name = if tab.version_name.trim().is_empty() {
                  format!("v{}", tab.versions.len() + 1)
                } else {
                  tab.version_name.trim().to_string()
                };
                let entry = VersionEntry {
                  id: format!(
                    "v-{}-{}",
                    now_local_string().replace([' ', ':'], "-"),
                    tab.versions.len() + 1
                  ),
                  name,
                  created_at: now_local_string(),
                  steps: tab.flow.step_commands().len(),
                  graph: tab.flow.graph_json(),
                };
                tab.current_version_id = Some(entry.id.clone());
                tab.versions.insert(0, entry);
                tab.version_name.clear();
                tab.versions_loaded = true;
                tab.versions_loading = false;
                tab.versions_message = Some(t(locale, "versions_saved").to_string());
                actions.save_versions = Some((
                  tab.id.clone(),
                  pipeline_id.clone(),
                  serialize_versions(&tab.versions),
                ));
              }
              if tab.versions_loading && !tab.versions_loaded {
                ui.row().gap(8).items_center().children(|ui| {
                  let _ = ui.spinner();
                  ui.text(t(locale, "versions_loading")).text_sm().muted();
                });
              }
              let mut restore_idx: Option<usize> = None;
              let mut delete_idx: Option<usize> = None;
              ui.scroll().w_fill().h_fill().gap(6.0).children(|ui| {
                if tab.versions.is_empty() && tab.versions_loaded {
                  ui.text(t(locale, "versions_empty")).text_sm().muted();
                }
                for (index, entry) in tab.versions.iter().enumerate() {
                  // Timeline rail: accent dot for the newest saved version,
                  // muted dots for older entries.
                  ui.row().w_fill().gap(7.0).items_start().children(|ui| {
                    ui.container(Style::row().w(10.0).pt(11.0).justify_center())
                      .children(|ui| {
                        ui.container(
                          Style::row()
                            .w(8.0)
                            .h(8.0)
                            .rounded(4.0)
                            .bg(if index == 0 {
                              theme.accent
                            } else {
                              theme.border
                            }),
                        )
                        .children(|_| {});
                      });
                    ui.column()
                      .fill()
                      .gap(2)
                      .p(8)
                      .rounded(8)
                      .border(1.0, theme.border)
                      .children(|ui| {
                        ui.text(entry.name.clone())
                          .font_medium()
                          .text_color(theme.foreground);
                        ui.text(format!(
                          "{} · {} {}",
                          entry.created_at,
                          entry.steps,
                          t(locale, "versions_step_count")
                        ))
                        .text_sm()
                        .muted();
                        ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                          if ui
                            .button(t(locale, "versions_restore"))
                            .small()
                            .outline()
                            .disabled(active_running)
                            .clicked()
                          {
                            restore_idx = Some(index);
                          }
                          if ui
                            .button(t(locale, "versions_delete"))
                            .small()
                            .outline()
                            .disabled(active_running)
                            .clicked()
                          {
                            delete_idx = Some(index);
                          }
                        });
                      });
                  });
                }
              });
              if let Some(index) = restore_idx {
                if let Some(entry) = tab.versions.get(index).cloned() {
                  match tab.flow.load_graph_json(&entry.graph) {
                    Ok(()) => {
                      tab.current_version_id = Some(entry.id.clone());
                      tab.clear_run_result();
                      tab.versions_message = Some(t(locale, "versions_restored").to_string());
                      actions.graph_changed = true;
                    }
                    Err(error) => {
                      tab.versions_message = Some(format!(
                        "{}: {}",
                        t(locale, "versions_restore_failed"),
                        one_line(&error)
                      ));
                    }
                  }
                }
              }
              if let Some(index) = delete_idx {
                if index < tab.versions.len() {
                  let removed = tab.versions.remove(index);
                  if tab.current_version_id.as_deref() == Some(removed.id.as_str()) {
                    tab.current_version_id =
                      tab.versions.last().map(|version| version.id.clone());
                  }
                  tab.versions_message = None;
                  actions.save_versions = Some((
                    tab.id.clone(),
                    pipeline_id.clone(),
                    serialize_versions(&tab.versions),
                  ));
                }
              }
            }
            ViewPanel::Lineage => {
              let Some(file) = &tab.file else {
                ui.text(t(locale, "lineage_empty")).text_sm().muted();
                return;
              };
              let lineage = compute_column_lineage(&file.data.headers, &tab.flow);
              let removed_count = lineage.iter().filter(|entry| entry.removed).count();
              let summary = if removed_count > 0 {
                format!(
                  "{} {} · {} {}",
                  file.data.headers.len(),
                  t(locale, "columns"),
                  removed_count,
                  t(locale, "lineage_removed")
                )
              } else {
                format!("{} {}", file.data.headers.len(), t(locale, "columns"))
              };
              ui.text(summary).text_sm().muted();
              ui.scroll().w_fill().h_fill().gap(6.0).children(|ui| {
                for entry in &lineage {
                  ui.column()
                    .w_fill()
                    .gap(2)
                    .p(8)
                    .rounded(8)
                    .border(1.0, theme.border)
                    .children(|ui| {
                      ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                        ui.text(entry.output.clone())
                          .font_medium()
                          .text_color(if entry.removed {
                            theme.muted_foreground
                          } else {
                            theme.foreground
                          });
                        if entry.source != entry.output && entry.source != "?" {
                          ui.text(format!("← {}", entry.source)).text_sm().muted();
                        }
                        ui.spacer();
                        if entry.removed {
                          ui.badge(t(locale, "lineage_removed"));
                        }
                      });
                      let steps = if entry.steps.is_empty() {
                        t(locale, "lineage_unchanged").to_string()
                      } else {
                        entry.steps.join(" → ")
                      };
                      ui.text(steps).text_sm().muted();
                    });
                }
              });
            }
            ViewPanel::Variables => {
              let refs = tab.flow.variable_refs();
              ui.text(t(locale, "variables_hint")).text_sm().muted();
              if refs.is_empty() {
                ui.text(t(locale, "variables_empty")).text_sm().muted();
              }
              ui.scroll().w_fill().h_fill().gap(8.0).children(|ui| {
                for (name, _node_id, command, param) in &refs {
                  ui.column()
                    .w_fill()
                    .gap(3)
                    .p(8)
                    .rounded(8)
                    .border(1.0, theme.border)
                    .children(|ui| {
                      ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                        ui.container(
                          Style::row()
                            .h(20.0)
                            .px(5.0)
                            .items_center()
                            .rounded(4.0)
                            .bg(theme.muted.alpha(0.60)),
                        )
                        .children(|ui| {
                          ui.text(format_args!("{{{{{}}}}}", name))
                            .mono()
                            .text_size(11.5)
                            .font_medium()
                            .text_color(theme.foreground);
                        });
                        ui.spacer();
                        ui.text(format!("{} · {}", command, param))
                          .text_sm()
                          .muted();
                      });
                      let value = tab.variables.entry(name.clone()).or_default();
                      let value_resp = ui
                        .text_input(value)
                        .placeholder(t(locale, "variables_missing"))
                        .w_fill()
                        .response();
                      if value_resp.focused() {
                        actions.text_focused = true;
                      }
                    });
                }
              });
            }
ViewPanel::Ai => {
              let theme = ui.theme().clone();
              wb.sync_ai_config();
              if !wb.ai.key_loaded && !wb.ai.key_loading {
                wb.ai.key_loading = true;
                actions.ai_load_key = Some(wb.ai.provider.clone());
              }
              if !wb.ai.sessions_loaded && !wb.ai.sessions_loading {
                wb.ai.sessions_loading = true;
                actions.ai_load_sessions = true;
              }
              let mut new_session = false;
              let mut toggle_history = false;
              let mut cancel_delete = false;
              let mut confirm_delete_action = false;
              let mut delete_session: Option<String> = None;
              let mut load_session: Option<String> = None;
              let mut begin_rename: Option<(String, String)> = None;
              let mut commit_rename: Option<(String, String)> = None;
              let mut cancel_rename = false;
              let mut do_send = false;
              let mut open_settings = false;
              let mut feedback_click: Option<(usize, i8)> = None;
              let mut feedback_confirm = false;
              let mut feedback_cancel = false;
              let mut clarification_click: Option<String> = None;
              let mut copy_text: Option<String> = None;
              let mut scroll_slot: Option<cpui::Response> = None;
              let mut timeline_consumed = false;
              let focus_now = wb.ai.focus_input;
              wb.ai.focus_input = false;
              let panel_bg = crate::theme::canvas(&theme);

              ui.stack().w_fill().h_fill().children(|ui| {
                // ---- chat column ----
                ui.column().w_fill().h_fill().bg(panel_bg).children(|ui| {
                  let ai = &mut wb.ai;
                  // Header (40px): avatar · session title · used tokens · list /
                  // delete / close icon buttons.
                  ui.row()
                    .w_fill()
                    .h(40.0)
                    .px(12.0)
                    .gap(8.0)
                    .items_center()
                    .children(|ui| {
                      ui.container(
                        Style::row()
                          .w(22.0)
                          .h(22.0)
                          .rounded(6.0)
                          .bg(theme.accent.alpha(0.10))
                          .items_center()
                          .justify_center(),
                      )
                      .children(|ui| {
                        ui.icon(IconName::Cpu)
                          .size(14.0)
                          .text_color(theme.accent);
                      });
                      let title = if ai.session_title.trim().is_empty() {
                        t(locale, "view_ai").to_string()
                      } else {
                        ai.session_title.clone()
                      };
                      ui.text(title)
                        .truncate()
                        .w(96.0)
                        .font_medium()
                        .text_size(12.0)
                        .text_color(theme.foreground);
                      ui.spacer();
                      ui.text(
                        t(locale, "ai_tokens_used").replace(
                          "{tokens}",
                          &crate::history_dialog::format_count(ai.token_total),
                        ),
                      )
                      .mono()
                      .tabular_nums(true)
                      .text_size(9.5)
                      .text_color(theme.muted_foreground.alpha(0.60));
                      let mut list_button = ui
                        .button("")
                        .icon(IconName::List)
                        .small()
                        .icon_only()
                        .tooltip(t(locale, "ai_sessions"));
                      list_button = if ai.history_open {
                        list_button.outline()
                      } else {
                        list_button.ghost()
                      };
                      if list_button.clicked() {
                        toggle_history = true;
                      }
                      if ui
                        .button("")
                        .icon(IconName::Trash)
                        .small()
                        .ghost()
                        .icon_only()
                        .tooltip(t(locale, "ai_delete_session"))
                        .disabled(
                          ai.sending
                            || (ai.messages.is_empty() && ai.active_session.is_none()),
                        )
                        .clicked()
                      {
                        ai.confirm_delete = true;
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
                        close_panel = true;
                      }
                    });
                  ui.container(
                    Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.50)),
                  )
                  .children(|_| {});

                  // Body: optional timeline rail + scrolling message thread.
                  ui.row().w_fill().fill().children(|ui| {
                    let user_indices: Vec<usize> = ai
                      .messages
                      .iter()
                      .enumerate()
                      .filter(|(_, message)| message.role == "user")
                      .map(|(index, _)| index)
                      .collect();
                    let show_timeline = user_indices.len() >= 3;
                    if show_timeline {
                      let active_ts = if ai.active_timeline != 0 {
                        ai.active_timeline
                      } else {
                        user_indices
                          .last()
                          .and_then(|index| ai.messages.get(*index))
                          .map(|message| message.timestamp)
                          .unwrap_or(0)
                      };
                      ui.column()
                        .w(24.0)
                        .h_fill()
                        .items_center()
                        .justify_center()
                        .gap(8.0)
                        .children(|ui| {
                          for index in &user_indices {
                            let Some(message) = ai.messages.get(*index) else {
                              continue;
                            };
                            let active = message.timestamp == active_ts;
                            let ((), dot_resp) = ui
                              .container(
                                Style::row()
                                  .w(16.0)
                                  .h(16.0)
                                  .items_center()
                                  .justify_center(),
                              )
                              .hover(|s| s.bg(theme.muted))
                              .children_with_response(|ui| {
                                ui.container(
                                  Style::row()
                                    .w(if active { 6.0 } else { 4.0 })
                                    .h(if active { 6.0 } else { 4.0 })
                                    .rounded(3.0)
                                    .bg(if active {
                                      theme.accent
                                    } else {
                                      theme.border
                                    }),
                                )
                                .children(|_| {});
                              });
                            let preview: String = message
                              .content
                              .split_whitespace()
                              .collect::<Vec<_>>()
                              .join(" ");
                            let preview: String = preview.chars().take(40).collect();
                            ui.tooltip(
                              &dot_resp,
                              format!("{}: {}", t(locale, "ai_timeline"), preview),
                            );
                            if dot_resp.clicked() {
                              ai.active_timeline = message.timestamp;
                              ai.timeline_target = Some(*index);
                            }
                          }
                        });
                    }

                    let ((), scroll_resp) = ui
                      .scroll()
                      .w_fill()
                      .fill()
                      .children_with_response(|ui| {
                        ui.column()
                          .w_fill()
                          .px(12.0)
                          .py(12.0)
                          .children(|ui| {
                            if ai.messages.is_empty() {
                              ui.column()
                                .w_fill()
                                .items_center()
                                .py(64.0)
                                .gap(8.0)
                                .children(|ui| {
                                  ui.icon(IconName::MessageSquare)
                                    .size(28.0)
                                    .text_color(theme.muted_foreground.alpha(0.40));
                                  ui.text(t(locale, "ai_welcome"))
                                    .text_size(12.0)
                                    .text_color(theme.muted_foreground);
                                });
                            } else {
                              let bubble_max = (panel_width - 88.0).max(120.0);
                              let message_count = ai.messages.len();
                              for (index, message) in ai.messages.iter().enumerate() {
                                let user = message.role == "user";
                                let streaming = ai.sending
                                  && !user
                                  && index + 1 == message_count;
                                let mut row_builder = ui
                                  .row()
                                  .w_fill()
                                  .gap(8.0)
                                  .pb(10.0)
                                  .items_start();
                                if user {
                                  row_builder = row_builder.justify_end();
                                }
                                let ((), row_resp) = row_builder
                                  .children_with_response(|ui| {
                                    if !user {
                                      ui.container(
                                        Style::row()
                                          .w(24.0)
                                          .h(24.0)
                                          .rounded(12.0)
                                          .bg(theme.accent.alpha(0.10))
                                          .items_center()
                                          .justify_center(),
                                      )
                                      .children(|ui| {
                                        ui.icon(IconName::Cpu)
                                          .size(14.0)
                                          .text_color(theme.accent);
                                      });
                                    }
                                    ui.container(
                                      Style::column()
                                        .max_w(bubble_max)
                                        .rounded(8.0)
                                        .px(12.0)
                                        .py(8.0)
                                        .bg(theme.muted),
                                    )
                                    .children(|ui| {
                                      let mut content = message.content.clone();
                                      if streaming {
                                        content.push('▍');
                                      }
                                      if content.is_empty() && streaming {
                                        ui.text("▍")
                                          .text_size(13.0)
                                          .text_color(theme.muted_foreground);
                                      } else {
                                        ui.text(content)
                                          .text_size(13.0)
                                          .line_height(20.0)
                                          .text_color(theme.muted_foreground);
                                      }
                                    });
                                    if user {
                                      let avatar = ui
                                        .container(
                                          Style::row()
                                            .w(24.0)
                                            .h(24.0)
                                            .rounded(12.0)
                                            .bg(theme.muted)
                                            .items_center()
                                            .justify_center(),
                                        )
                                        .children(|ui| {
                                          ui.icon(IconName::User)
                                            .size(14.0)
                                            .text_color(theme.muted_foreground);
                                        });
                                      let _ = avatar;
                                      if !message.content.is_empty()
                                        && ui
                                          .button("")
                                          .icon(IconName::Copy)
                                          .small()
                                          .ghost()
                                          .icon_only()
                                          .tooltip(t(locale, "ai_copy"))
                                          .clicked()
                                      {
                                        copy_text = Some(message.content.clone());
                                      }
                                    } else if !streaming {
                                      let feedback = ai.feedback.get(&index).copied().unwrap_or(0);
                                      let mut up = ui
                                        .button("")
                                        .icon(IconName::ThumbsUp)
                                        .small()
                                        .icon_only()
                                        .tooltip(t(locale, "ai_feedback_positive"));
                                      up = if feedback == 1 {
                                        up.outline()
                                      } else {
                                        up.ghost()
                                      };
                                      if up.clicked() {
                                        feedback_click = Some((index, 1));
                                      }
                                      let mut down = ui
                                        .button("")
                                        .icon(IconName::ThumbsDown)
                                        .small()
                                        .icon_only()
                                        .tooltip(t(locale, "ai_feedback_negative"));
                                      down = if feedback == -1 {
                                        down.outline()
                                      } else {
                                        down.ghost()
                                      };
                                      if down.clicked() {
                                        feedback_click = Some((index, -1));
                                      }
                                      if !message.content.is_empty()
                                        && ui
                                          .button("")
                                          .icon(IconName::Copy)
                                          .small()
                                          .ghost()
                                          .icon_only()
                                          .tooltip(t(locale, "ai_copy"))
                                          .clicked()
                                      {
                                        copy_text = Some(message.content.clone());
                                      }
                                    }
                                  });
                                if ai.timeline_target == Some(index) {
                                  ui.scroll_into_view(&row_resp);
                                  timeline_consumed = true;
                                }
                              }
                              if let Some(clarification) = &ai.clarification {
                                ui.column()
                                  .w_fill()
                                  .pl(32.0)
                                  .pb(10.0)
                                  .gap(8.0)
                                  .children(|ui| {
                                    ui.text(clarification.question.clone())
                                      .text_size(13.0)
                                      .text_color(theme.muted_foreground);
                                    ui.row().w_fill().gap(8.0).children(|ui| {
                                      for option in &clarification.options {
                                        if ui
                                          .button(option.clone())
                                          .small()
                                          .outline()
                                          .clicked()
                                        {
                                          clarification_click = Some(option.clone());
                                        }
                                      }
                                    });
                                  });
                              }
                              if let Some(error) = &ai.error {
                                ui.text(error.clone())
                                  .w_fill()
                                  .text_size(12.0)
                                  .text_color(theme.danger);
                              }
                            }
                          });
                      });
                    scroll_slot = Some(scroll_resp);
                  });

                  // Footer: API-key notice or the message composer.
                  ui.container(
                    Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.50)),
                  )
                  .children(|_| {});
                  if ai.api_key.trim().is_empty() {
                    ui.column()
                      .w_fill()
                      .px(12.0)
                      .py(8.0)
                      .gap(6.0)
                      .items_center()
                      .children(|ui| {
                        let text = if ai.key_loading {
                          t(locale, "settings_ai_key_loading")
                        } else {
                          t(locale, "ai_configure_key")
                        };
                        ui.text(text)
                          .text_size(12.0)
                          .text_color(theme.muted_foreground);
                        if let Some(error) = &ai.key_error {
                          ui.text(one_line(error))
                            .text_size(11.0)
                            .text_color(theme.danger);
                        }
                        if !ai.key_loading
                          && ui
                            .button(t(locale, "ai_open_settings"))
                            .small()
                            .outline()
                            .clicked()
                        {
                          open_settings = true;
                        }
                      });
                  } else {
                    ui.column()
                      .w_fill()
                      .px(12.0)
                      .pt(10.0)
                      .pb(8.0)
                      .children(|ui| {
                        ui.stack().w_fill().h(72.0).children(|ui| {
                          let mut textarea = ui
                            .textarea(&mut ai.input)
                            .placeholder(t(locale, "ai_placeholder"))
                            .w_fill()
                            .h(72.0)
                            .disabled(ai.sending);
                          if focus_now {
                            textarea = textarea.autofocus();
                          }
                          let input_resp = textarea.response();
                          if input_resp.focused() {
                            actions.text_focused = true;
                            let ctrl_enter = ui.input().keys.contains(&Key::Enter)
                              && ui.input().command;
                            if ctrl_enter {
                              do_send = true;
                            }
                          }
                          ui.container(
                            Style::row()
                              .absolute()
                              .right(8.0)
                              .bottom(8.0),
                          )
                          .children(|ui| {
                            if ui
                              .button("")
                              .icon(IconName::Send)
                              .small()
                              .primary()
                              .icon_only()
                              .loading(ai.sending)
                              .disabled(ai.sending || ai.input.trim().is_empty())
                              .tooltip(t(locale, "ai_send"))
                              .clicked()
                            {
                              do_send = true;
                            }
                          });
                        });
                      });
                  }
                });

                // ---- conversation list overlay (left 160px) ----
                if wb.ai.history_open {
                  let ai = &mut wb.ai;
                  let sessions = ai.sessions.clone();
                  let today = {
                    let now = now_local_string();
                    now[..10.min(now.len())].to_string()
                  };
                  let yesterday = previous_date(&today);
                  ui.container(
                    Style::column()
                      .absolute()
                      .left(0.0)
                      .top(0.0)
                      .bottom(0.0)
                      .w(160.0)
                      .bg(theme.muted)
                      .shadow(16.0, 0.0, theme.foreground.alpha(0.12)),
                  )
                  .children(|ui| {
                    ui.row()
                      .w_fill()
                      .h(40.0)
                      .px(12.0)
                      .gap(8.0)
                      .items_center()
                      .children(|ui| {
                        ui.text(t(locale, "ai_sessions"))
                          .font_medium()
                          .text_size(12.0)
                          .text_color(theme.foreground);
                        ui.spacer();
                        ui.text(sessions.len().to_string())
                          .mono()
                          .tabular_nums(true)
                          .text_size(9.0)
                          .text_color(theme.muted_foreground.alpha(0.60));
                      });
                    ui.container(
                      Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.50)),
                    )
                    .children(|_| {});
                    ui.container(Style::column().w_fill().px(8.0).pt(8.0)).children(|ui| {
                      if ui
                        .button(t(locale, "ai_new_session"))
                        .icon(IconName::Plus)
                        .small()
                        .outline()
                        .w_fill()
                        .disabled(ai.sending)
                        .clicked()
                      {
                        new_session = true;
                      }
                    });
                    ui.scroll().w_fill().fill().children(|ui| {
                      ui.column()
                        .w_fill()
                        .px(6.0)
                        .pb(8.0)
                        .pt(4.0)
                        .gap(2.0)
                        .children(|ui| {
                          if sessions.is_empty() {
                            ui.column().w_fill().px(8.0).py(24.0).items_center().children(|ui| {
                              ui.text(t(locale, "ai_history_empty"))
                                .text_size(10.0)
                                .text_color(theme.muted_foreground.alpha(0.70));
                            });
                          }
                          let groups: [(&str, Vec<&super::AiSessionSummary>); 3] = [
                            (t(locale, "ai_history_today"), Vec::new()),
                            (t(locale, "ai_history_yesterday"), Vec::new()),
                            (t(locale, "ai_history_earlier"), Vec::new()),
                          ];
                          let mut buckets = groups;
                          for session in sessions.iter() {
                            let date = session
                              .updated_at
                              .get(0..10)
                              .unwrap_or("")
                              .to_string();
                            let bucket = if date == today {
                              0
                            } else if date == yesterday {
                              1
                            } else {
                              2
                            };
                            buckets[bucket].1.push(session);
                          }
                          for (label, items) in buckets {
                            if items.is_empty() {
                              continue;
                            }
                            ui.container(Style::row().px(6.0).pt(8.0).pb(4.0)).children(|ui| {
                              ui.text(label)
                                .mono()
                                .text_size(8.5)
                                .text_color(theme.muted_foreground.alpha(0.60));
                            });
                            for session in items {
                              let selected = ai
                                .active_session
                                .as_deref()
                                .is_some_and(|id| id == session.id);
                              let renaming = ai
                                .renaming
                                .as_ref()
                                .is_some_and(|(id, _)| id == &session.id);
                              if renaming {
                                ui.container(
                                  Style::row()
                                    .w_fill()
                                    .rounded(6.0)
                                    .bg(theme.accent.alpha(0.10))
                                    .px(8.0)
                                    .py(4.0)
                                    .mb(2.0),
                                )
                                .children(|ui| {
                                  if let Some((_, buffer)) = ai.renaming.as_mut() {
                                    let resp = ui
                                      .text_input(buffer)
                                      .w_fill()
                                      .h(20.0)
                                      .autofocus()
                                      .response();
                                    if resp.submitted() {
                                      commit_rename = ai.renaming.clone();
                                    } else if resp.lost_focus()
                                      && !ui.input().keys.contains(&Key::Escape)
                                    {
                                      commit_rename = ai.renaming.clone();
                                    }
                                  }
                                  if ui.input().keys.contains(&Key::Escape) {
                                    cancel_rename = true;
                                  }
                                });
                              } else {
                                let ((), row_resp) = ui
                                  .container(
                                    Style::row()
                                      .w_fill()
                                      .rounded(6.0)
                                      .px(8.0)
                                      .py(4.0)
                                      .mb(2.0)
                                      .gap(4.0)
                                      .items_center()
                                      .bg(if selected {
                                        theme.accent.alpha(0.10)
                                      } else {
                                        theme.accent.alpha(0.0)
                                      }),
                                  )
                                  .hover(|s| s.bg(theme.muted))
                                  .children_with_response(|ui| {
                                    ui.column()
                                      .w_fill()
                                      .gap(1.0)
                                      .children(|ui| {
                                        {
                                          let mut title = ui.text(session.title.clone())
                                            .w_fill()
                                            .text_size(10.5)
                                            .line_height(15.0)
                                            .text_color(if selected {
                                              theme.accent
                                            } else {
                                              theme.foreground
                                            });
                                          if selected {
                                            title = title.font_medium();
                                          }
                                          drop(title);
                                        }
                                        let time = session
                                          .updated_at
                                          .get(11..16)
                                          .unwrap_or("");
                                        let subtitle = if time.is_empty() {
                                          session.message_count.to_string()
                                        } else {
                                          format!("{} · {}", time, session.message_count)
                                        };
                                        ui.text(subtitle)
                                          .mono()
                                          .tabular_nums(true)
                                          .text_size(8.5)
                                          .text_color(theme.muted_foreground.alpha(0.60));
                                      });
                                    if !ai.sending
                                      && ui
                                        .button("")
                                        .icon(IconName::Edit)
                                        .small()
                                        .ghost()
                                        .icon_only()
                                        .tooltip(t(locale, "ai_rename_session"))
                                        .clicked()
                                    {
                                      begin_rename = Some((
                                        session.id.clone(),
                                        session.title.clone(),
                                      ));
                                    }
                                  });
                                if row_resp.clicked() && begin_rename.is_none() && !ai.sending {
                                  load_session = Some(session.id.clone());
                                }
                              }
                            }
                          }
                        });
                    });
                  });
                }

                // ---- delete confirmation popover ----
                if wb.ai.confirm_delete {
                  ui.container(
                    Style::column()
                      .absolute()
                      .right(12.0)
                      .top(44.0)
                      .w(228.0)
                      .p(12.0)
                      .gap(10.0)
                      .rounded(8.0)
                      .bg(theme.surface)
                      .border(1.0, theme.border)
                      .shadow(18.0, 4.0, theme.foreground.alpha(0.16)),
                  )
                  .children(|ui| {
                    ui.text(t(locale, "ai_delete_confirm"))
                      .w_fill()
                      .text_size(11.0)
                      .line_height(17.0)
                      .text_color(theme.foreground);
                    ui.row().w_fill().gap(6.0).justify_end().children(|ui| {
                      if ui
                        .button(t(locale, "cancel"))
                        .small()
                        .ghost()
                        .clicked()
                      {
                        cancel_delete = true;
                      }
                      if ui
                        .button(t(locale, "ai_delete_session"))
                        .small()
                        .danger()
                        .clicked()
                      {
                        confirm_delete_action = true;
                      }
                    });
                  });
                }

                // ---- negative-feedback dialog ----
                if let Some(_target) = wb.ai.feedback_dialog {
                  let ai = &mut wb.ai;
                  ui.stack().absolute().inset(0.0).children(|ui| {
                    ui.container(
                      Style::column()
                        .w_fill()
                        .h_fill()
                        .bg(theme.foreground.alpha(0.38))
                        .justify_center()
                        .items_center(),
                    )
                    .children(|ui| {
                      ui.container(
                        Style::column()
                          .w(360.0)
                          .p(16.0)
                          .gap(8.0)
                          .rounded(8.0)
                          .bg(theme.surface)
                          .border(1.0, theme.border)
                          .shadow(36.0, 12.0, theme.foreground.alpha(0.22)),
                      )
                      .children(|ui| {
                        ui.text(t(locale, "ai_feedback_negative"))
                          .font_medium()
                          .text_size(16.0)
                          .text_color(theme.foreground);
                        ui.text(t(locale, "ai_feedback_placeholder"))
                          .w_fill()
                          .text_size(12.5)
                          .text_color(theme.muted_foreground);
                        ui.textarea(&mut ai.feedback_text)
                          .placeholder(t(locale, "ai_feedback_placeholder"))
                          .w_fill()
                          .h(84.0);
                        ui.row().w_fill().gap(8.0).justify_end().children(|ui| {
                          if ui
                            .button(t(locale, "cancel"))
                            .small()
                            .outline()
                            .clicked()
                          {
                            feedback_cancel = true;
                          }
                          if ui
                            .button(t(locale, "confirm"))
                            .small()
                            .primary()
                            .clicked()
                          {
                            feedback_confirm = true;
                          }
                        });
                      });
                    });
                  });
                }
              });

              if let Some(resp) = &scroll_slot {
                let marker = (
                  wb.ai.messages.len(),
                  wb.ai
                    .messages
                    .last()
                    .map(|message| message.content.len())
                    .unwrap_or(0),
                );
                if marker != wb.ai.scroll_marker && wb.ai.timeline_target.is_none() {
                  ui.scroll_to_end(resp);
                  wb.ai.scroll_marker = marker;
                }
              }
              if timeline_consumed {
                wb.ai.timeline_target = None;
              }
              if let Some(text) = copy_text {
                ui.copy_text(text);
              }

              // Header/list actions.
              if cancel_delete {
                wb.ai.confirm_delete = false;
              }
              if confirm_delete_action {
                wb.ai.confirm_delete = false;
                if let Some(session_id) = wb.ai.active_session.clone() {
                  wb.ai.reload_first_after_sessions = true;
                  wb.ai.active_session = None;
                  wb.ai.session_title.clear();
                  wb.ai.messages.clear();
                  wb.ai.feedback.clear();
                  wb.ai.feedback_dialog = None;
                  wb.ai.clarification = None;
                  wb.ai.renaming = None;
                  delete_session = Some(session_id);
                } else {
                  wb.new_ai_session();
                }
              }
              if toggle_history {
                wb.ai.history_open = !wb.ai.history_open;
              }
              if new_session {
                wb.new_ai_session();
              }
              if let Some((id, title)) = begin_rename {
                wb.ai.renaming = Some((id, title));
              }
              if cancel_rename {
                wb.ai.renaming = None;
              }
              if let Some((id, title)) = commit_rename {
                wb.ai.renaming = None;
                let title = title.trim().to_string();
                if !title.is_empty() {
                  if wb.ai.active_session.as_deref() == Some(id.as_str()) {
                    wb.ai.session_title = title.clone();
                  }
                  if let Some(session) = wb.ai.sessions.iter_mut().find(|s| s.id == id) {
                    session.title = title.clone();
                  }
                  actions.ai_rename = Some((id, title));
                }
              }
              if let Some(id) = load_session {
                if !wb.ai.sending && wb.ai.active_session.as_deref() != Some(id.as_str()) {
                  wb.ai.active_session = Some(id.clone());
                  wb.ai.session_title = wb
                    .ai
                    .sessions
                    .iter()
                    .find(|session| session.id == id)
                    .map(|session| session.title.clone())
                    .unwrap_or_default();
                  wb.ai.messages.clear();
                  wb.ai.feedback.clear();
                  wb.ai.feedback_dialog = None;
                  wb.ai.clarification = None;
                  wb.ai.error = None;
                  wb.ai.confirm_delete = false;
                  wb.ai.token_total = 0;
                  wb.ai.renaming = None;
                  wb.ai.scroll_marker = (0, 0);
                  wb.ai.active_timeline = 0;
                  wb.ai.timeline_target = None;
                  actions.ai_load_session = Some(id);
                }
              }
              if let Some(session_id) = delete_session {
                actions.ai_delete = Some(session_id);
              }

              // Feedback.
              if let Some((index, kind)) = feedback_click {
                if kind > 0 {
                  if wb.ai.feedback.get(&index) == Some(&1) {
                    wb.ai.feedback.remove(&index);
                  } else {
                    wb.ai.feedback.insert(index, 1);
                    if let Some(payload) =
                      ai_feedback_json(&wb.ai.messages, index, "positive", None)
                    {
                      actions.ai_feedback = Some(payload);
                    }
                  }
                } else if wb.ai.feedback.get(&index) == Some(&-1) {
                  wb.ai.feedback.remove(&index);
                } else {
                  wb.ai.feedback_dialog = Some(index);
                  wb.ai.feedback_text.clear();
                }
              }
              if feedback_cancel {
                wb.ai.feedback_dialog = None;
                wb.ai.feedback_text.clear();
              }
              if feedback_confirm {
                if let Some(index) = wb.ai.feedback_dialog.take() {
                  let correction = wb.ai.feedback_text.trim().to_string();
                  wb.ai.feedback.insert(index, -1);
                  if let Some(payload) =
                    ai_feedback_json(&wb.ai.messages, index, "negative", Some(&correction))
                  {
                    actions.ai_feedback = Some(payload);
                  }
                  if !correction.is_empty() {
                    if let Some(correction_json) =
                      ai_correction_json(&wb.ai.messages, index, &correction)
                    {
                      actions.ai_correction = Some(correction_json);
                    }
                  }
                }
                wb.ai.feedback_text.clear();
              }

              if let Some(option) = clarification_click {
                if let Some(clarification) = wb.ai.clarification.take() {
                  let combined = format!("{} - {}", clarification.original_query, option);
                  wb.ai.input = combined;
                  do_send = true;
                }
              }

              if open_settings {
                actions.open_settings = true;
              }
              if do_send {
                if let Some((request_id, request)) = wb.start_ai_send(None) {
                  actions.ai_send = Some((request_id, request));
                }
              }
            }
          }
                    });

                  // 40px tab rail on the right edge (design 076 A): icon-only 28px buttons,
      // active = accent 12% wash + accent icon, rail tinted muted/40.
      ui.container(
        Style::column()
          .w(40.0)
          .h_fill()
          .p(6.0)
          .gap(2.0)
          .items_center()
          .bg(theme.muted.alpha(0.40)),
      )
      .children(|ui| {
        for candidate in ViewPanel::ALL {
          let active = candidate == panel;
          let ((), resp) = ui
            .container(
              Style::row()
                .w(28.0)
                .h(28.0)
                .items_center()
                .justify_center()
                .rounded(6.0)
                .bg(if active {
                  theme.accent.alpha(0.12)
                } else {
                  theme.muted.alpha(0.0)
                }),
            )
            .hover(|s| {
              if active {
                s
              } else {
                s.bg(theme.muted)
              }
            })
            .children_with_response(|ui| {
              ui.icon(candidate.icon())
                .size(16.0)
                .text_color(if active {
                  theme.accent
                } else {
                  theme.muted_foreground
                });
            });
          ui.tooltip(&resp, t(locale, candidate.title_key()));
          if resp.clicked() {
            pick_panel = Some(candidate);
          }
        }
      });
    });
  });

  if close_panel {
    wb.view_panel = None;
  } else if let Some(next) = pick_panel {
    wb.toggle_view_panel(next);
  }
  actions
}

fn ai_feedback_json(
  messages: &[super::AiChatMessage],
  index: usize,
  kind: &str,
  correction: Option<&str>,
) -> Option<String> {
  let message = messages.get(index)?;
  if message.role != "assistant" {
    return None;
  }
  let user_query = messages[..index]
    .iter()
    .rev()
    .find(|message| message.role == "user")
    .map(|message| message.content.as_str())
    .unwrap_or("");
  let timestamp = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map(|duration| duration.as_millis() as u64)
    .unwrap_or(0);
  let mut feedback = serde_json::json!({
    "userQuery": user_query,
    "aiResponse": message.content,
    "feedbackType": kind,
    "timestamp": timestamp,
  });
  if let Some(correction) = correction.filter(|text| !text.trim().is_empty()) {
    feedback["correction"] = serde_json::Value::String(correction.to_string());
  }
  Some(feedback.to_string())
}

fn ai_correction_json(
  messages: &[super::AiChatMessage],
  index: usize,
  correction: &str,
) -> Option<String> {
  let message = messages.get(index)?;
  if message.role != "assistant" {
    return None;
  }
  let user_query = messages[..index]
    .iter()
    .rev()
    .find(|message| message.role == "user")
    .map(|message| message.content.as_str())
    .unwrap_or("");
  let wrong_command: String = message.content.chars().take(100).collect();
  Some(
    serde_json::json!({
      "pattern": user_query,
      "wrong_command": wrong_command,
      "correct_command": correction.trim(),
      "timesApplied": 0,
    })
    .to_string(),
  )
}

/// `YYYY-MM-DD` → previous calendar day (used for the "Yesterday" bucket).
fn previous_date(date: &str) -> String {
  let mut parts = date.split('-');
  let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
    return String::new();
  };
  let (Ok(mut year), Ok(mut month), Ok(mut day)) = (
    year.parse::<i32>(),
    month.parse::<u32>(),
    day.parse::<u32>(),
  ) else {
    return String::new();
  };
  let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
  let days_in_month = |month: u32, year: i32| -> u32 {
    match month {
      1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
      4 | 6 | 9 | 11 => 30,
      2 => {
        if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
          29
        } else {
          28
        }
      }
      _ => 30,
    }
  };
  let _ = leap;
  if day > 1 {
    day -= 1;
  } else {
    if month == 1 {
      month = 12;
      year -= 1;
    } else {
      month -= 1;
    }
    day = days_in_month(month, year);
  }
  format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::BTreeMap;

  #[test]
  fn lineage_keeps_select_and_marks_dropped_columns() {
    let mut flow = FlowState::new();
    let select = flow.add_command_node("select").unwrap();
    flow.set_command_param(select, "selection", "b".into());
    let headers = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let lineage = compute_column_lineage(&headers, &flow);
    assert_eq!(lineage.len(), 1);
    assert_eq!(lineage[0].output, "b");
    assert_eq!(lineage[0].steps, vec!["select".to_string()]);

    flow.add_command_node("drop").unwrap();
    let drop_id = flow.nodes.last().unwrap().id;
    flow.set_command_param(drop_id, "selection", "b".into());
    let lineage = compute_column_lineage(&headers, &flow);
    let alive: Vec<&ColumnLineage> = lineage.iter().filter(|entry| !entry.removed).collect();
    let removed: Vec<&ColumnLineage> = lineage.iter().filter(|entry| entry.removed).collect();
    assert!(alive.is_empty());
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].output, "b");
  }

  #[test]
  fn lineage_records_generic_steps_for_all_columns() {
    let mut flow = FlowState::new();
    let before: BTreeMap<String, String> = flow
      .variable_refs()
      .into_iter()
      .map(|(name, _, _, _)| (name, String::new()))
      .collect();
    assert!(before.is_empty());
    flow.add_command_node("sort").unwrap();
    let headers = vec!["amount".to_string()];
    let lineage = compute_column_lineage(&headers, &flow);
    assert_eq!(lineage.len(), 1);
    assert_eq!(lineage[0].output, "amount");
    assert_eq!(lineage[0].steps, vec!["sort".to_string()]);
  }
}
