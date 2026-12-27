//! M3 right-side ViewDock (design 076 option A): one active panel from
//! Versions / Profile / Variables / Lineage plus a 40px icon rail.

use std::collections::HashSet;

use cpui::{CursorIcon, IconName, Style, Ui};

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
        .p(12)
        .gap(8)
        .bg(theme.surface)
        .children(|ui| {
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
                      tab.result = None;
                      tab.run_error = None;
                      tab.show_result = false;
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
                  tab.versions.remove(index);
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
