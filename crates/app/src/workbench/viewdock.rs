//! M3 right-side ViewDock (design 076 option A): one active panel from
//! Versions / Profile / Variables / AI plus a 40px icon rail.

use cpui::{CursorIcon, IconName, Key, Style, Theme, Ui};

use crate::i18n::{Locale, t};

use super::{
  VersionEditor, VersionEditorKind, VersionEntry, VersionPendingAction, ViewPanel,
  now_local_string, one_line, pipeline_id_for_tab, serialize_versions,
};

const VERSION_RESTORE_DIALOG_KEY: &str = "version-restore-confirm";
const VERSION_DELETE_DIALOG_KEY: &str = "version-delete-confirm";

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

/// Shared dock panel header (React `DockHeader`): 36px row with a 13px medium
/// title, optional actions + 26px close button, an optional 24px meta row and
/// a soft bottom border. Returns true when the close button was clicked.
fn dock_header(
  ui: &mut Ui<'_>,
  locale: Locale,
  title: &str,
  meta: Option<String>,
  actions: impl FnOnce(&mut Ui<'_>),
) -> bool {
  let theme = ui.theme().clone();
  let mut close = false;
  ui.container(Style::column().w_fill().gap(0.0)).children(|ui| {
    ui.container(
      Style::row()
        .w_fill()
        .h(36.0)
        .gap(8.0)
        .items_center(),
    )
    .children(|ui| {
      ui.text(title.to_string())
        .text_size(13.0)
        .font_medium()
        .text_color(theme.foreground);
      ui.spacer();
      ui.container(Style::row().gap(2.0).items_center()).children(|ui| {
        actions(ui);
        if ui
          .button(t(locale, "header_close"))
          .icon(IconName::Close)
          .small()
          .ghost()
          .icon_only()
          .tooltip(t(locale, "header_close"))
          .clicked()
        {
          close = true;
        }
      });
    });
    if let Some(meta) = meta {
      ui.container(Style::row().w_fill().h(24.0).items_center())
        .children(|ui| {
          ui.text(meta)
            .text_size(10.5)
            .text_color(theme.muted_foreground);
        });
    }
    ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.60)))
      .children(|_| {});
  });
  close
}

/// Soft primary action (React version panel's "Save Version": primary text on
/// primary/10 fill, hover primary/15).
fn soft_primary_button(ui: &mut Ui<'_>, label: &str) -> bool {
  let theme = ui.theme().clone();
  let ((), resp) = ui
    .container(
      Style::row()
        .h(26.0)
        .px(8.0)
        .items_center()
        .rounded(7.0)
        .bg(theme.accent.alpha(0.10)),
    )
    .hover(|s| s.bg(theme.accent.alpha(0.15)))
    .children_with_response(|ui| {
      ui.text(label.to_string())
        .text_size(11.5)
        .font_medium()
        .text_color(theme.accent);
    });
  resp.clicked()
}

fn parse_f64(raw: &str) -> Option<f64> {
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return None;
  }
  trimmed.parse::<f64>().ok()
}

fn parse_count(raw: &str) -> u64 {
  parse_f64(raw)
    .map(|value| value.max(0.0).round() as u64)
    .unwrap_or(0)
}

fn profile_kind_key(types: &str) -> &'static str {
  let first = types
    .split('|')
    .next()
    .unwrap_or("")
    .trim()
    .to_lowercase();
  match first.as_str() {
    "integer" | "int" => "profile_type_int",
    "float" | "number" => "profile_type_float",
    "mixed" => "profile_type_mixed",
    "empty" => "profile_type_empty",
    _ => "profile_type_text",
  }
}

fn fmt_stat(raw: &str, decimals: usize) -> String {
  match parse_f64(raw) {
    Some(value) => format!("{:.*}", decimals, value),
    None => {
      let trimmed = raw.trim();
      if trimmed.is_empty() {
        "—".to_string()
      } else {
        trimmed.to_string()
      }
    }
  }
}

struct ProfileRowData {
  field: String,
  filled: u64,
  missing: u64,
  total: u64,
  percent: f32,
  kind_key: &'static str,
  sum: String,
  mean: String,
  min: String,
  max: String,
  min_length: String,
  max_length: String,
  lex_first: String,
  lex_last: String,
}

fn profile_rows(rows: &[Vec<String>]) -> Vec<ProfileRowData> {
  if rows.len() < 2 {
    return Vec::new();
  }
  let headers = &rows[0];
  let col = |name: &str| headers.iter().position(|header| header == name);
  let mut out = Vec::new();
  for row in &rows[1..] {
    let cell = |name: &str| {
      col(name)
        .and_then(|index| row.get(index))
        .map(|value| value.trim().to_string())
        .unwrap_or_default()
    };
    let field = cell("field");
    if field.is_empty() {
      continue;
    }
    let filled = parse_count(&cell("count"));
    let missing = parse_count(&cell("count_empty"));
    let total = filled + missing;
    let types = {
      let singular = cell("type");
      if singular.is_empty() {
        cell("types")
      } else {
        singular
      }
    };
    out.push(ProfileRowData {
      field,
      filled,
      missing,
      total,
      percent: if total > 0 {
        (filled as f32 / total as f32) * 100.0
      } else {
        0.0
      },
      kind_key: profile_kind_key(&types),
      sum: cell("sum"),
      mean: cell("mean"),
      min: cell("min"),
      max: cell("max"),
      min_length: cell("min_length"),
      max_length: cell("max_length"),
      lex_first: cell("lex_first"),
      lex_last: cell("lex_last"),
    });
  }
  out
}

fn profile_meta(tab: &super::TabState, locale: Locale) -> Option<String> {
  let rows = match &tab.profile {
    Some(Ok(rows)) if rows.len() >= 2 => rows,
    _ => return None,
  };
  let parsed = profile_rows(rows);
  if parsed.is_empty() {
    return None;
  }
  let total = parsed.iter().map(|row| row.total).max().unwrap_or(0);
  let missing_columns = parsed.iter().filter(|row| row.missing > 0).count();
  Some(format!(
    "{} {} · {} {} · {}",
    total,
    t(locale, "profile_row_unit"),
    parsed.len(),
    t(locale, "profile_column_unit"),
    t(locale, "profile_missing_columns").replace("{count}", &missing_columns.to_string())
  ))
}

fn versions_dirty(tab: &super::TabState) -> bool {
  let Some(current) = tab
    .current_version_id
    .as_deref()
    .and_then(|id| tab.versions.iter().find(|entry| entry.id == id))
  else {
    return false;
  };
  current.graph != tab.flow.graph_json()
}

fn valid_variable_name(name: &str) -> bool {
  let mut chars = name.chars();
  let Some(first) = chars.next() else {
    return false;
  };
  (first.is_ascii_alphabetic() || first == '_')
    && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

#[derive(Default)]
struct VariableRowEvents {
  toggle: bool,
  start_edit: bool,
  commit: bool,
  cancel_edit: bool,
  delete: bool,
  declare: bool,
  toggle_menu: bool,
  copy: bool,
  set_type: Option<String>,
}

struct VariableRowState<'a> {
  name: &'a str,
  value: &'a str,
  declared: bool,
  refs: &'a [(usize, String, String)],
  open: bool,
  editing: bool,
  menu_open: bool,
  value_type: &'a str,
  draft: &'a mut String,
}

fn variable_row(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  row: VariableRowState<'_>,
  text_focused: &mut bool,
) -> VariableRowEvents {
  let mut events = VariableRowEvents::default();
  let pending = row.declared && row.value.trim().is_empty();
  let unused = row.refs.is_empty();
  let bg = if row.open || row.editing {
    theme.muted
  } else {
    theme.muted.alpha(0.0)
  };
  ui.container(
    Style::column()
      .w_fill()
      .bg(bg)
      .pt(6.0)
      .pb(6.0)
      .pl(12.0)
      .pr(10.0)
      .gap(2.0),
  )
  .children(|ui| {
    ui.row().w_fill().gap(6.0).items_center().children(|ui| {
      if pending {
        ui.container(Style::row().w(2.0).h(14.0).rounded(1.0).bg(theme.warning))
          .children(|_| {});
      }
      let ((), name_resp) = ui
        .container(Style::row().gap(1.0).items_center())
        .children_with_response(|ui| {
          ui.text("{{")
            .mono()
            .text_size(11.5)
            .text_color(theme.muted_foreground.alpha(0.60));
          ui.text(row.name.to_string())
            .mono()
            .text_size(11.5)
            .text_color(if row.declared {
              theme.foreground
            } else {
              theme.muted_foreground
            });
          ui.text("}}")
            .mono()
            .text_size(11.5)
            .text_color(theme.muted_foreground.alpha(0.60));
        });
      if name_resp.clicked() {
        events.toggle = true;
      }
      ui.spacer();
      if unused {
        ui.text(t(locale, "variable_unused"))
          .text_size(9.5)
          .text_color(theme.muted_foreground.alpha(0.60));
      } else {
        let refs_label = t(locale, "variable_refs_count")
          .replace("{count}", &row.refs.len().to_string());
        let ((), refs_resp) = ui
          .container(Style::row().gap(2.0).items_center())
          .children_with_response(|ui| {
            ui.text(refs_label)
              .mono()
              .text_size(9.5)
              .text_color(theme.muted_foreground.alpha(0.70));
            ui.text(if row.open { "▾" } else { "▸" })
              .text_size(10.0)
              .text_color(if row.open {
                theme.accent
              } else {
                theme.muted_foreground.alpha(0.70)
              });
          });
        if refs_resp.clicked() {
          events.toggle = true;
        }
      }
      if row.declared
        && ui
          .button("")
          .icon(IconName::More)
          .small()
          .ghost()
          .icon_only()
          .tooltip(t(locale, "variable_menu"))
          .clicked()
      {
        events.toggle_menu = true;
      }
    });
    if row.declared {
      if row.editing {
        let resp = ui
          .text_input(row.draft)
          .placeholder(t(locale, "variable_not_set"))
          .w_fill()
          .response();
        if resp.focused() {
          *text_focused = true;
        }
        if ui.input().keys.contains(&Key::Escape) {
          events.cancel_edit = true;
        } else if resp.submitted() || resp.lost_focus() {
          events.commit = true;
        }
      } else {
        let ((), value_resp) = ui
          .container(Style::row().w_fill().gap(6.0).items_center())
          .children_with_response(|ui| {
            ui.container(Style::row().w(22.0)).children(|ui| {
              ui.text(t(locale, "variable_default"))
                .text_size(10.0)
                .text_color(theme.muted_foreground.alpha(0.70));
            });
            if row.value.trim().is_empty() {
              ui.text(t(locale, "variable_not_set"))
                .text_size(11.5)
                .text_color(theme.warning);
            } else {
              ui.text(row.value.to_string())
                .mono()
                .text_size(10.5)
                .text_color(theme.muted_foreground);
            }
          });
        if value_resp.clicked() {
          events.start_edit = true;
        }
      }
    } else if let Some((step_index, command, param)) = row.refs.first() {
      ui.row().w_fill().gap(6.0).items_center().children(|ui| {
        ui.container(Style::row().w(22.0)).children(|ui| {
          ui.text(t(locale, "variable_used_by"))
            .text_size(10.0)
            .text_color(theme.muted_foreground.alpha(0.70));
        });
        let mut text = t(locale, "variable_used_at")
          .replace("{index}", &step_index.to_string());
        text.push_str(&format!(" · {command} {param}"));
        if row.refs.len() > 1 {
          text.push_str(&format!(" +{}", row.refs.len() - 1));
        }
        ui.text(text)
          .text_size(11.0)
          .text_color(theme.muted_foreground);
        ui.spacer();
        if ui
          .button(t(locale, "variable_declare"))
          .small()
          .ghost()
          .clicked()
        {
          events.declare = true;
        }
      });
    }
    if row.menu_open && row.declared {
      ui.container(Style::row().w_fill().gap(4.0).pt(4.0).items_center()).children(|ui| {
        for (value, label) in [
          ("string", t(locale, "variable_type_string")),
          ("number", t(locale, "variable_type_number")),
          ("path", t(locale, "variable_type_path")),
        ] {
          let active = row.value_type == value;
          let label_btn = if active {
            ui.button(label).small().primary().clicked()
          } else {
            ui.button(label).small().outline().clicked()
          };
          if label_btn {
            events.set_type = Some(value.to_string());
          }
        }
        ui.spacer();
        if ui
          .button(t(locale, "result_copy"))
          .small()
          .ghost()
          .clicked()
        {
          events.copy = true;
        }
        if ui
          .button(t(locale, "versions_delete"))
          .small()
          .ghost()
          .clicked()
        {
          events.delete = true;
        }
      });
    }
    if row.open {
      ui.container(Style::column().w_fill().gap(2.0).pt(4.0)).children(|ui| {
        ui.text(
          t(locale, "variable_refs_caption").replace("{count}", &row.refs.len().to_string()),
        )
        .text_size(10.0)
        .text_color(theme.muted_foreground);
        for (step_index, command, param) in row.refs {
          ui.row().w_fill().gap(8.0).items_center().children(|ui| {
            ui.container(Style::row().w(20.0)).children(|ui| {
              ui.text(format!("{:02}", step_index))
                .mono()
                .text_size(9.5)
                .text_color(theme.muted_foreground.alpha(0.60));
            });
            ui.text(format!("{command} · {param}"))
              .text_size(11.0)
              .text_color(theme.foreground);
          });
        }
      });
    }
  });
  events
}

#[derive(Default)]
struct VariableBatchEvents {
  toggle: Option<String>,
  start_edit: Option<(String, String)>,
  commit: Option<String>,
  cancel_edit: bool,
  delete: Option<String>,
  declare: Option<String>,
  toggle_menu: Option<String>,
  copy: Option<String>,
  set_type: Option<(String, String)>,
}

fn merge_variable_events(into: &mut VariableBatchEvents, from: VariableBatchEvents) {
  if from.toggle.is_some() {
    into.toggle = from.toggle;
  }
  if from.start_edit.is_some() {
    into.start_edit = from.start_edit;
  }
  if from.commit.is_some() {
    into.commit = from.commit;
  }
  if from.cancel_edit {
    into.cancel_edit = true;
  }
  if from.delete.is_some() {
    into.delete = from.delete;
  }
  if from.declare.is_some() {
    into.declare = from.declare;
  }
  if from.toggle_menu.is_some() {
    into.toggle_menu = from.toggle_menu;
  }
  if from.copy.is_some() {
    into.copy = from.copy;
  }
  if from.set_type.is_some() {
    into.set_type = from.set_type;
  }
}

fn render_declared_variable_rows(
  ui: &mut Ui<'_>,
  theme: &Theme,
  locale: Locale,
  tab: &mut super::TabState,
  items: &[super::VariableDecl],
  refs_by_name: &std::collections::BTreeMap<String, Vec<(usize, String, String)>>,
  text_focused: &mut bool,
) -> VariableBatchEvents {
  let mut batch = VariableBatchEvents::default();
  for decl in items {
    let refs = refs_by_name
      .get(&decl.name)
      .map(|list| list.as_slice())
      .unwrap_or(&[]);
    let open = tab.variable_expanded.as_deref() == Some(decl.name.as_str());
    let editing = tab.variable_editing.as_deref() == Some(decl.name.as_str());
    let menu_open = tab.variable_row_menu.as_deref() == Some(decl.name.as_str());
    let events = variable_row(
      ui,
      theme,
      locale,
      VariableRowState {
        name: &decl.name,
        value: &decl.default_value,
        declared: true,
        refs,
        open,
        editing,
        menu_open,
        value_type: &decl.value_type,
        draft: &mut tab.variable_draft,
      },
      text_focused,
    );
    if events.toggle {
      batch.toggle = Some(decl.name.clone());
    }
    if events.start_edit {
      batch.start_edit = Some((decl.name.clone(), decl.default_value.clone()));
    }
    if events.commit {
      batch.commit = Some(decl.name.clone());
    }
    if events.cancel_edit {
      batch.cancel_edit = true;
    }
    if events.delete {
      batch.delete = Some(decl.name.clone());
    }
    if events.toggle_menu {
      batch.toggle_menu = Some(decl.name.clone());
    }
    if events.copy {
      batch.copy = Some(decl.name.clone());
    }
    if let Some(kind) = events.set_type {
      batch.set_type = Some((decl.name.clone(), kind));
    }
  }
  batch
}

fn variable_group_header(ui: &mut Ui<'_>, label: &str, count: usize, warning: bool) {
  let theme = ui.theme().clone();
  ui.container(Style::row().w_fill().h(28.0).gap(6.0).items_center()).children(|ui| {
    ui.text(label.to_string())
      .text_size(10.5)
      .text_color(if warning {
        theme.warning
      } else {
        theme.muted_foreground
      });
    ui.spacer();
    ui.text(count.to_string())
      .mono()
      .text_size(10.0)
      .text_color(if warning {
        theme.warning.alpha(0.80)
      } else {
        theme.muted_foreground.alpha(0.60)
      });
  });
}

/// One rendered version row: index into `TabState.versions` plus the indent
/// depth used by the timeline view (React `buildRows`).
#[derive(Clone, Copy)]
struct VersionRowItem {
  index: usize,
  depth: usize,
}

fn version_rows(
  versions: &[VersionEntry],
  visible: &[usize],
  timeline: bool,
  searching: bool,
) -> Vec<VersionRowItem> {
  if !timeline || searching {
    return visible
      .iter()
      .map(|&index| VersionRowItem { index, depth: 0 })
      .collect();
  }
  let known: std::collections::BTreeSet<&str> =
    visible.iter().map(|&index| versions[index].id.as_str()).collect();
  let mut children: std::collections::BTreeMap<&str, Vec<usize>> =
    std::collections::BTreeMap::new();
  for &index in visible {
    let entry = &versions[index];
    if let Some(parent) = entry
      .parent_id
      .as_deref()
      .filter(|parent| known.contains(parent))
    {
      children.entry(parent).or_default().push(index);
    }
  }
  let roots: Vec<usize> = visible
    .iter()
    .copied()
    .filter(|&index| {
      versions[index]
        .parent_id
        .as_deref()
        .is_none_or(|parent| !known.contains(parent))
    })
    .collect();
  let mut rows = Vec::with_capacity(visible.len());
  let mut stack: Vec<(usize, usize)> = roots.iter().rev().map(|&index| (index, 0)).collect();
  while let Some((index, depth)) = stack.pop() {
    if depth > 32 {
      continue;
    }
    rows.push(VersionRowItem { index, depth });
    if let Some(list) = children.get(versions[index].id.as_str()) {
      for &child in list.iter().rev() {
        stack.push((child, depth + 1));
      }
    }
  }
  rows
}

/// Pipeline graph parsed for version diffing (mirrors React `versionDiff.ts`).
#[derive(Default)]
struct GraphSnapshot {
  /// `(id, signature, display label)`
  steps: Vec<(u64, String, String)>,
  edges: Vec<(u64, u64)>,
}

fn graph_snapshot(graph: &serde_json::Value) -> GraphSnapshot {
  let mut snapshot = GraphSnapshot::default();
  if let Some(nodes) = graph.get("nodes").and_then(|nodes| nodes.as_array()) {
    for node in nodes {
      let id = node.get("id").and_then(|id| id.as_u64()).unwrap_or(0);
      let kind = node.get("kind").and_then(|v| v.as_str()).unwrap_or("");
      let command_id = node.get("commandId").and_then(|v| v.as_str()).unwrap_or("");
      let label = node.get("label").and_then(|v| v.as_str()).unwrap_or("");
      let params = node
        .get("params")
        .and_then(|params| params.as_object())
        .map(|map| {
          let mut keys: Vec<&String> = map.keys().collect();
          keys.sort();
          keys
            .iter()
            .map(|key| {
              format!(
                "{key}={}",
                map.get(*key).and_then(|value| value.as_str()).unwrap_or("")
              )
            })
            .collect::<Vec<_>>()
            .join("&")
        })
        .unwrap_or_default();
      let signature = format!("{kind}|{command_id}|{label}|{params}");
      let display = if !label.is_empty() {
        label.to_string()
      } else if !command_id.is_empty() {
        easycsv_core::commands::find_command(command_id)
          .map(|spec| spec.name.clone())
          .unwrap_or_else(|| command_id.to_string())
      } else {
        format!("{kind} #{id}")
      };
      snapshot.steps.push((id, signature, display));
    }
  }
  if let Some(edges) = graph.get("edges").and_then(|edges| edges.as_array()) {
    for edge in edges {
      let from = edge.get("from").and_then(|value| value.as_u64());
      let to = edge.get("to").and_then(|value| value.as_u64());
      if let (Some(from), Some(to)) = (from, to) {
        snapshot.edges.push((from, to));
      }
    }
  }
  snapshot
}

#[derive(Default)]
struct VersionDiff {
  added: Vec<String>,
  removed: Vec<String>,
  modified: Vec<String>,
  added_edges: usize,
  removed_edges: usize,
}

impl VersionDiff {
  fn is_empty(&self) -> bool {
    self.added.is_empty()
      && self.removed.is_empty()
      && self.modified.is_empty()
      && self.added_edges == 0
      && self.removed_edges == 0
  }

  fn summary(&self) -> (usize, usize, usize) {
    (self.added.len(), self.removed.len(), self.modified.len())
  }
}

fn diff_snapshots(before: &GraphSnapshot, after: &GraphSnapshot) -> VersionDiff {
  let before_steps: std::collections::BTreeMap<u64, (&str, &str)> = before
    .steps
    .iter()
    .map(|(id, signature, label)| (*id, (signature.as_str(), label.as_str())))
    .collect();
  let after_ids: std::collections::BTreeSet<u64> =
    after.steps.iter().map(|(id, _, _)| *id).collect();
  let mut diff = VersionDiff::default();
  for (id, signature, label) in &after.steps {
    match before_steps.get(id) {
      None => diff.added.push(label.clone()),
      Some((previous, _)) if *previous != signature.as_str() => diff.modified.push(label.clone()),
      Some(_) => {}
    }
  }
  for (id, _, label) in &before.steps {
    if !after_ids.contains(id) {
      diff.removed.push(label.clone());
    }
  }
  let before_edges: std::collections::BTreeSet<(u64, u64)> = before.edges.iter().copied().collect();
  let after_edges: std::collections::BTreeSet<(u64, u64)> = after.edges.iter().copied().collect();
  diff.added_edges = after_edges.difference(&before_edges).count();
  diff.removed_edges = before_edges.difference(&after_edges).count();
  diff
}

fn version_summary(
  versions: &[VersionEntry],
  snapshots: &[GraphSnapshot],
  index: usize,
) -> Option<(usize, usize, usize)> {
  let entry = versions.get(index)?;
  let parent_index = entry
    .parent_id
    .as_deref()
    .and_then(|id| versions.iter().position(|version| version.id == id))
    .or_else(|| {
      if index + 1 < versions.len() {
        Some(index + 1)
      } else {
        None
      }
    })?;
  Some(
    diff_snapshots(&snapshots[parent_index], &snapshots[index]).summary(),
  )
}

fn version_diff_against(
  versions: &[VersionEntry],
  snapshots: &[GraphSnapshot],
  index: usize,
  compare_target: &str,
  workspace: &GraphSnapshot,
) -> VersionDiff {
  let selected = &snapshots[index];
  if compare_target != "current" {
    if let Some(target_index) = versions.iter().position(|version| version.id == compare_target) {
      // `versions` is newest-first: a larger index is an older version.
      let target_is_older = target_index > index;
      return if target_is_older {
        diff_snapshots(&snapshots[target_index], selected)
      } else {
        diff_snapshots(selected, &snapshots[target_index])
      };
    }
  }
  diff_snapshots(selected, workspace)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
  let year = if month <= 2 { year - 1 } else { year };
  let era = if year >= 0 { year } else { year - 399 } / 400;
  let yoe = year - era * 400;
  let mp = if month > 2 { month - 3 } else { month + 9 };
  let doy = (153 * mp + 2) / 5 + day - 1;
  let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
  era * 146_097 + doe - 719_468
}

fn parse_stamp(raw: &str) -> Option<(i64, i64, i64, String)> {
  let trimmed = raw.trim();
  let mut parts = trimmed.split([' ', 'T']);
  let date = parts.next()?;
  let time = parts.next().unwrap_or("");
  let mut date_parts = date.split('-');
  let year: i64 = date_parts.next()?.parse().ok()?;
  let month: i64 = date_parts.next()?.parse().ok()?;
  let day: i64 = date_parts.next()?.parse().ok()?;
  let mut time_parts = time.split(':');
  let hour = time_parts.next()?;
  let minute = time_parts.next()?;
  if hour.is_empty() || minute.is_empty() {
    return None;
  }
  Some((year, month, day, format!("{hour}:{minute}")))
}

/// Version row time label (React `relativeStamp`): today / yesterday / date.
fn version_time_label(raw: &str, locale: Locale) -> String {
  let Some((year, month, day, clock)) = parse_stamp(raw) else {
    return raw.to_string();
  };
  let today_raw = now_local_string();
  let Some((today_year, today_month, today_day, _)) = parse_stamp(&today_raw) else {
    return raw.to_string();
  };
  let days = days_from_civil(today_year, today_month, today_day)
    - days_from_civil(year, month, day);
  if days <= 0 {
    return t(locale, "versions_time_today").replace("{time}", &clock);
  }
  if days == 1 {
    return t(locale, "versions_time_yesterday").replace("{time}", &clock);
  }
  if year == today_year {
    return t(locale, "versions_time_month_day")
      .replace("{month}", &month.to_string())
      .replace("{day}", &day.to_string());
  }
  t(locale, "versions_time_full")
    .replace("{year}", &year.to_string())
    .replace("{month}", &month.to_string())
    .replace("{day}", &day.to_string())
}

#[derive(Clone, Copy)]
enum VersionRowMenuAction {
  Rename,
  Tag,
  Restore,
  Delete,
}

struct VersionRowView {
  index: usize,
  id: String,
  name: String,
  time_label: String,
  steps: usize,
  edges: usize,
  tags: Vec<String>,
  summary: Option<(usize, usize, usize)>,
  is_current: bool,
  depth: usize,
  expanded_diff: Option<VersionDiff>,
}

fn diff_line(ui: &mut Ui<'_>, theme: &Theme, glyph: &str, tone: cpui::Color, label: &str) {
  ui.row().w_fill().gap(4.0).items_start().children(|ui| {
    ui.container(Style::row().w(12.0)).children(|ui| {
      ui.text(glyph.to_string())
        .mono()
        .text_size(11.0)
        .text_color(tone);
    });
    ui.text(label.to_string())
      .text_size(11.0)
      .text_color(theme.foreground)
      .truncate();
  });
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
      // React ViewDock: double-click the separator restores the default width.
      if grip.double_clicked() {
        wb.view_width = super::DEFAULT_VIEW_WIDTH;
        wb.view_drag_start = None;
      }
      ui.column()
        .w(panel_width)
        .h_fill()
        .p(if is_ai { 0.0 } else { 12.0 })
        .gap(if is_ai { 0.0 } else { 8.0 })
        .bg(panel_bg)
        .children(|ui| {
          let mut header_action: Option<&'static str> = None;
          if !is_ai {
            let meta = match panel {
              ViewPanel::Profile => profile_meta(&wb.tabs[active_idx], locale),
              ViewPanel::Versions => {
                let tab = &wb.tabs[active_idx];
                if tab.versions.is_empty() {
                  None
                } else {
                  let mut text = t(locale, "versions_meta")
                    .replace("{count}", &tab.versions.len().to_string());
                  if versions_dirty(tab) {
                    text.push_str(" · ");
                    text.push_str(t(locale, "versions_dirty"));
                  }
                  Some(text)
                }
              }
              _ => None,
            };
            let close = dock_header(
              ui,
              locale,
              t(locale, panel.title_key()),
              meta,
              |ui| match panel {
                ViewPanel::Versions => {
                  if soft_primary_button(ui, t(locale, "versions_save")) {
                    header_action = Some("save_version");
                  }
                }
                ViewPanel::Profile => {
                  if ui
                    .button("")
                    .icon(IconName::Refresh)
                    .small()
                    .ghost()
                    .icon_only()
                    .tooltip(t(locale, "profile_refresh"))
                    .clicked()
                  {
                    header_action = Some("refresh_profile");
                  }
                }
                ViewPanel::Variables => {
                  if !wb.tabs[active_idx].declared_variables.is_empty()
                    && ui
                      .button("")
                      .icon(IconName::More)
                      .small()
                      .ghost()
                      .icon_only()
                      .tooltip(t(locale, "variable_menu"))
                      .clicked()
                  {
                    header_action = Some("variables_menu");
                  }
                }
                _ => {}
              },
            );
            if close {
              close_panel = true;
            }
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
              let mut refresh_profile = header_action == Some("refresh_profile");
              let mut clear_search = false;
              ui.scroll()
                .w_fill()
                .h_fill()
                .gap(0.0)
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
                    let parsed = profile_rows(rows);
                    if parsed.is_empty() {
                      ui.text(t(locale, "profile_no_data")).text_sm().muted();
                    } else {
                      ui.container(Style::row().w_fill().pt(10.0).pb(8.0)).children(|ui| {
                        let resp = ui
                          .text_input(&mut tab.profile_search)
                          .placeholder(t(locale, "profile_search_placeholder"))
                          .w_fill()
                          .response();
                        if resp.focused() {
                          actions.text_focused = true;
                        }
                      });
                      let needle = tab.profile_search.trim().to_lowercase();
                      let mut visible: Vec<&ProfileRowData> = parsed
                        .iter()
                        .filter(|row| {
                          needle.is_empty() || row.field.to_lowercase().contains(&needle)
                        })
                        .collect();
                      if tab.profile_sort_missing {
                        visible.sort_by(|a, b| b.missing.cmp(&a.missing));
                      }
                      ui.row().w_fill().pb(8.0).gap(8.0).items_center().children(|ui| {
                        let count_label = if needle.is_empty() {
                          format!("{} {}", parsed.len(), t(locale, "profile_column_unit"))
                        } else {
                          format!(
                            "{} / {} {}",
                            visible.len(),
                            parsed.len(),
                            t(locale, "profile_column_unit")
                          )
                        };
                        ui.text(count_label)
                          .text_size(10.5)
                          .text_color(theme.muted_foreground);
                        ui.spacer();
                        ui.container(
                          Style::row()
                            .gap(1.0)
                            .p(1.0)
                            .rounded(6.0)
                            .border(1.0, theme.border.alpha(0.60)),
                        )
                        .children(|ui| {
                          for (missing, label) in [
                            (false, t(locale, "profile_sort_order")),
                            (true, t(locale, "profile_sort_missing")),
                          ] {
                            let active = tab.profile_sort_missing == missing;
                            let ((), resp) = ui
                              .container(
                                Style::row()
                                  .h(20.0)
                                  .px(7.0)
                                  .items_center()
                                  .rounded(5.0)
                                  .bg(if active {
                                    theme.muted
                                  } else {
                                    theme.surface.alpha(0.0)
                                  }),
                              )
                              .children_with_response(|ui| {
                                let mut text = ui
                                  .text(label)
                                  .text_size(10.5)
                                  .text_color(if active {
                                    theme.foreground
                                  } else {
                                    theme.muted_foreground
                                  });
                                if active {
                                  text = text.font_medium();
                                }
                                drop(text);
                              });
                            if resp.clicked() {
                              tab.profile_sort_missing = missing;
                            }
                          }
                        });
                      });
                      if visible.is_empty() {
                        ui.column().w_fill().pt(36.0).gap(6.0).children(|ui| {
                          ui.text(t(locale, "profile_no_match_title"))
                            .text_size(12.5)
                            .font_medium()
                            .text_color(theme.foreground);
                          ui.text(
                            t(locale, "profile_no_match_hint")
                              .replace("{count}", &parsed.len().to_string()),
                          )
                          .text_size(11.0)
                          .text_color(theme.muted_foreground);
                          if ui
                            .button(t(locale, "profile_clear_search"))
                            .small()
                            .outline()
                            .clicked()
                          {
                            clear_search = true;
                          }
                        });
                      } else {
                        let track_w = (panel_width - 128.0).max(60.0);
                        for row in visible {
                          let is_open = tab.profile_expanded.contains(&row.field);
                          let ((), row_resp) = ui
                            .column()
                            .w_fill()
                            .children_with_response(|ui| {
                              ui.container(
                                Style::row()
                                  .w_fill()
                                  .pt(9.0)
                                  .pb(9.0)
                                  .pl(8.0)
                                  .pr(12.0)
                                  .gap(6.0)
                                  .items_start()
                                  .bg(if is_open {
                                    theme.muted
                                  } else {
                                    theme.muted.alpha(0.0)
                                  }),
                              )
                              .children(|ui| {
                                ui.text(if is_open { "▾" } else { "▸" })
                                  .text_size(10.0)
                                  .text_color(theme.muted_foreground);
                                ui.column().fill().gap(7.0).children(|ui| {
                                  ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                                    ui.text(row.field.clone())
                                      .text_size(12.5)
                                      .font_medium()
                                      .text_color(theme.foreground);
                                    ui.spacer();
                                    if row.missing > 0 {
                                      ui.text(format!(
                                        "{} {}",
                                        t(locale, "profile_missing"),
                                        row.missing
                                      ))
                                      .text_size(10.0)
                                      .text_color(theme.warning);
                                    }
                                  });
                                  ui.row().w_fill().gap(9.0).items_center().children(|ui| {
                                    ui.container(Style::row().w(32.0)).children(|ui| {
                                      ui.text(t(locale, row.kind_key))
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground);
                                    });
                                    ui.container(
                                      Style::row()
                                        .w(track_w)
                                        .h(4.0)
                                        .rounded(2.0)
                                        .bg(theme.foreground.alpha(0.06)),
                                    )
                                    .children(|ui| {
                                      if row.percent > 0.0 {
                                        ui.container(
                                          Style::row()
                                            .absolute()
                                            .left(0.0)
                                            .top(0.0)
                                            .w((track_w * row.percent / 100.0).max(1.0))
                                            .h(4.0)
                                            .rounded(2.0)
                                            .bg(theme.foreground.alpha(0.30)),
                                        )
                                        .children(|_| {});
                                      }
                                      if row.missing > 0 {
                                        ui.container(
                                          Style::row()
                                            .absolute()
                                            .right(0.0)
                                            .top(0.0)
                                            .w((track_w * (100.0 - row.percent) / 100.0)
                                              .max(1.0))
                                            .h(4.0)
                                            .bg(theme.warning.alpha(0.55)),
                                        )
                                        .children(|_| {});
                                      }
                                    });
                                  });
                                });
                              });
                              if is_open {
                                ui.container(
                                  Style::column()
                                    .w_fill()
                                    .gap(8.0)
                                    .bg(theme.muted)
                                    .pl(8.0)
                                    .pr(12.0)
                                    .pb(15.0),
                                )
                                .children(|ui| {
                                  if row.kind_key == "profile_type_empty" {
                                    ui.text(t(locale, "profile_all_empty"))
                                      .text_size(10.5)
                                      .text_color(theme.muted_foreground);
                                  } else if row.kind_key == "profile_type_int"
                                    || row.kind_key == "profile_type_float"
                                  {
                                    let decimals = if row.kind_key == "profile_type_float" {
                                      2
                                    } else {
                                      0
                                    };
                                    ui.row().w_fill().gap(10.0).children(|ui| {
                                      for (label, value) in [
                                        (t(locale, "profile_min"), fmt_stat(&row.min, decimals)),
                                        (t(locale, "profile_mean"), fmt_stat(&row.mean, 2)),
                                        (t(locale, "profile_max"), fmt_stat(&row.max, decimals)),
                                      ] {
                                        ui.column().fill().gap(1.0).children(|ui| {
                                          ui.text(label)
                                            .text_size(10.0)
                                            .text_color(theme.muted_foreground);
                                          ui.text(value)
                                            .mono()
                                            .text_size(11.5)
                                            .font_medium()
                                            .text_color(theme.foreground);
                                        });
                                      }
                                    });
                                    ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                                      ui.text(t(locale, "profile_sum"))
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground);
                                      ui.text(fmt_stat(&row.sum, decimals))
                                        .mono()
                                        .text_size(10.5)
                                        .font_medium()
                                        .text_color(theme.foreground);
                                      ui.text("·")
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground.alpha(0.60));
                                      ui.text(t(locale, "profile_non_empty"))
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground);
                                      ui.text(row.filled.to_string())
                                        .mono()
                                        .text_size(10.5)
                                        .font_medium()
                                        .text_color(theme.foreground);
                                    });
                                  } else {
                                    ui.text(t(locale, "profile_length"))
                                      .text_size(10.0)
                                      .text_color(theme.muted_foreground);
                                    ui.container(
                                      Style::row().w(track_w).h(2.0).bg(theme.border),
                                    )
                                    .children(|_| {});
                                    ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                                      ui.text(format!(
                                        "{} {}",
                                        row.min_length,
                                        t(locale, "profile_char_unit")
                                      ))
                                      .mono()
                                      .text_size(10.5)
                                      .text_color(theme.muted_foreground);
                                      ui.spacer();
                                      ui.text(format!(
                                        "{} {}",
                                        row.max_length,
                                        t(locale, "profile_char_unit")
                                      ))
                                      .mono()
                                      .text_size(10.5)
                                      .text_color(theme.muted_foreground);
                                    });
                                    ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                                      if row.missing > 0 {
                                        ui.text(t(locale, "profile_non_empty"))
                                          .text_size(10.5)
                                          .text_color(theme.muted_foreground);
                                        ui.text(row.filled.to_string())
                                          .mono()
                                          .text_size(10.5)
                                          .font_medium()
                                          .text_color(theme.foreground);
                                        ui.text("·")
                                          .text_size(10.5)
                                          .text_color(theme.muted_foreground.alpha(0.60));
                                        ui.text(t(locale, "profile_missing"))
                                          .text_size(10.5)
                                          .text_color(theme.muted_foreground);
                                        ui.text(row.missing.to_string())
                                          .mono()
                                          .text_size(10.5)
                                          .font_medium()
                                          .text_color(theme.foreground);
                                      } else {
                                        let lex_min = if row.lex_first.is_empty() {
                                          "—".to_string()
                                        } else {
                                          short_number(&row.lex_first)
                                        };
                                        let lex_max = if row.lex_last.is_empty() {
                                          "—".to_string()
                                        } else {
                                          short_number(&row.lex_last)
                                        };
                                        ui.text(t(locale, "profile_min"))
                                          .text_size(10.5)
                                          .text_color(theme.muted_foreground);
                                        ui.text(lex_min)
                                          .mono()
                                          .text_size(10.5)
                                          .text_color(theme.foreground);
                                        ui.text("·")
                                          .text_size(10.5)
                                          .text_color(theme.muted_foreground.alpha(0.60));
                                        ui.text(t(locale, "profile_max"))
                                          .text_size(10.5)
                                          .text_color(theme.muted_foreground);
                                        ui.text(lex_max)
                                          .mono()
                                          .text_size(10.5)
                                          .text_color(theme.foreground);
                                      }
                                    });
                                  }
                                });
                              }
                            });
                          if row_resp.clicked() {
                            if is_open {
                              tab.profile_expanded.remove(&row.field);
                            } else {
                              tab.profile_expanded.insert(row.field.clone());
                            }
                          }
                        }
                      }
                    }
                  }
                });
              if clear_search {
                tab.profile_search.clear();
              }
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
              if header_action == Some("save_version") {
                tab.version_composer_open = true;
                tab.versions_message = None;
              }
              let mut save_clicked = false;
              let mut restore_idx: Option<usize> = None;
              let mut delete_idx: Option<usize> = None;
              let mut clear_search = false;
              let mut row_toggle: Option<String> = None;
              let mut menu_action: Option<(String, VersionRowMenuAction)> = None;
              let mut request_restore: Option<String> = None;
              let mut request_delete: Option<String> = None;
              let mut remove_tag: Option<(String, String)> = None;
              let mut editor_commit = false;
              let mut editor_cancel = false;
              let mut toggle_timeline: Option<bool> = None;
              if tab.version_compare_target != "current"
                && !tab
                  .versions
                  .iter()
                  .any(|version| version.id == tab.version_compare_target)
              {
                tab.version_compare_target = "current".to_string();
              }
              if let Some(message) = &tab.versions_message {
                ui.container(Style::row().w_fill().pt(8.0)).children(|ui| {
                  ui.text(message.clone()).text_sm().muted();
                });
              }
              if tab.version_composer_open {
                ui.scroll().w_fill().h_fill().gap(10.0).children(|ui| {
                  ui.container(Style::column().w_fill().gap(10.0)).children(|ui| {
                    ui.text(t(locale, "versions_composer_title"))
                      .text_size(12.0)
                      .font_medium()
                      .text_color(theme.muted_foreground);
                    let name_resp = ui
                      .text_input(&mut tab.version_name)
                      .placeholder(t(locale, "versions_message_placeholder"))
                      .w_fill()
                      .disabled(active_running)
                      .response();
                    if name_resp.focused() {
                      actions.text_focused = true;
                    }
                    let tags_resp = ui
                      .text_input(&mut tab.version_tags_input)
                      .placeholder(t(locale, "tags_placeholder"))
                      .w_fill()
                      .disabled(active_running)
                      .response();
                    if tags_resp.focused() {
                      actions.text_focused = true;
                    }
                    let facts = t(locale, "versions_save_facts")
                      .replace("{steps}", &tab.flow.step_commands().len().to_string())
                      .replace("{edges}", &tab.flow.edges.len().to_string());
                    ui.text(facts)
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                    ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                      if ui
                        .button(t(locale, "versions_save"))
                        .small()
                        .primary()
                        .disabled(active_running || tab.versions_loading)
                        .clicked()
                      {
                        save_clicked = true;
                      }
                      if ui
                        .button(t(locale, "cancel"))
                        .small()
                        .ghost()
                        .clicked()
                      {
                        tab.version_composer_open = false;
                        tab.version_name.clear();
                        tab.version_tags_input.clear();
                      }
                    });
                  });
                });
              } else {
                // Search field (React VersionControlPanel: search above the list).
                if tab.versions_loaded && !tab.versions.is_empty() {
                  ui.container(Style::row().w_fill().pt(10.0).pb(8.0)).children(|ui| {
                    let resp = ui
                      .text_input(&mut tab.versions_search)
                      .placeholder(t(locale, "versions_search_placeholder"))
                      .w_fill()
                      .response();
                    if resp.focused() {
                      actions.text_focused = true;
                    }
                  });
                }
                if tab.versions_loading && !tab.versions_loaded {
                  ui.row().gap(8).items_center().children(|ui| {
                    let _ = ui.spinner();
                    ui.text(t(locale, "versions_loading")).text_sm().muted();
                  });
                } else if tab.versions.is_empty() && tab.versions_loaded {
                  ui.column().w_fill().pt(24.0).gap(6.0).children(|ui| {
                    ui.text(t(locale, "versions_empty_title"))
                      .text_size(12.5)
                      .font_medium()
                      .text_color(theme.foreground);
                    ui.text(
                      t(locale, "versions_empty_desc")
                        .replace("{steps}", &tab.flow.step_commands().len().to_string()),
                    )
                    .text_size(11.0)
                    .text_color(theme.muted_foreground);
                    if ui
                      .button(t(locale, "versions_empty_action"))
                      .small()
                      .outline()
                      .clicked()
                    {
                      tab.version_composer_open = true;
                    }
                  });
                } else {
                  let needle = tab.versions_search.trim().to_lowercase();
                  let visible: Vec<usize> = tab
                    .versions
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| {
                      needle.is_empty()
                        || entry.name.to_lowercase().contains(&needle)
                        || entry
                          .tags
                          .iter()
                          .any(|tag| tag.to_lowercase().contains(&needle))
                    })
                    .map(|(index, _)| index)
                    .collect();
                  if visible.is_empty() {
                    ui.column().w_fill().pt(24.0).gap(6.0).children(|ui| {
                      ui.text(
                        t(locale, "versions_no_match_title")
                          .replace("{query}", tab.versions_search.trim()),
                      )
                      .text_size(12.5)
                      .font_medium()
                      .text_color(theme.foreground);
                      ui.text(t(locale, "versions_no_match_hint"))
                        .text_size(11.0)
                        .text_color(theme.muted_foreground);
                      if ui
                        .button(t(locale, "versions_clear_search"))
                        .small()
                        .outline()
                        .clicked()
                      {
                        clear_search = true;
                      }
                    });
                  } else {
                    let searching = !needle.is_empty();
                    let snapshots: Vec<GraphSnapshot> = tab
                      .versions
                      .iter()
                      .map(|entry| graph_snapshot(&entry.graph))
                      .collect();
                    let workspace = graph_snapshot(&tab.flow.graph_json());
                    let rows = version_rows(
                      &tab.versions,
                      &visible,
                      tab.versions_timeline,
                      searching,
                    );
                    let row_views: Vec<VersionRowView> = rows
                      .iter()
                      .map(|row| {
                        let entry = &tab.versions[row.index];
                        let is_expanded =
                          tab.version_expanded.as_deref() == Some(entry.id.as_str());
                        VersionRowView {
                          index: row.index,
                          id: entry.id.clone(),
                          name: entry.name.clone(),
                          time_label: version_time_label(&entry.created_at, locale),
                          steps: entry.steps,
                          edges: snapshots[row.index].edges.len(),
                          tags: entry.tags.clone(),
                          summary: version_summary(&tab.versions, &snapshots, row.index),
                          is_current: tab.current_version_id.as_deref()
                            == Some(entry.id.as_str()),
                          depth: row.depth,
                          expanded_diff: if is_expanded {
                            Some(version_diff_against(
                              &tab.versions,
                              &snapshots,
                              row.index,
                              &tab.version_compare_target,
                              &workspace,
                            ))
                          } else {
                            None
                          },
                        }
                      })
                      .collect();
                    let mut compare_options: Vec<(String, String)> =
                      vec![("current".to_string(), t(locale, "versions_workspace").to_string())];
                    for entry in &tab.versions {
                      let label = if entry.name.trim().is_empty() {
                        t(locale, "versions_untitled").to_string()
                      } else {
                        entry.name.clone()
                      };
                      compare_options.push((entry.id.clone(), label));
                    }
                    let mut editor = tab.version_editor.clone();
                    ui.scroll().w_fill().h_fill().gap(0.0).children(|ui| {
                      for view in &row_views {
                        let is_expanded = view.expanded_diff.is_some();
                        let row_bg = if is_expanded {
                          theme.muted
                        } else {
                          theme.muted.alpha(0.0)
                        };
                        ui.container(
                          Style::column().w_fill().bg(row_bg).gap(0.0),
                        )
                        .children(|ui| {
                          ui.container(
                            Style::row()
                              .w_fill()
                              .min_h(56.0)
                              .gap(8.0)
                              .items_center()
                              .px(2.0)
                              .py(6.0),
                          )
                          .hover(|s| s.bg(theme.muted.alpha(0.70)))
                          .children(|ui| {
                            let ((), main_resp) = ui
                              .container(
                                Style::row().w_fill().gap(8.0).items_center(),
                              )
                              .children_with_response(|ui| {
                                ui.container(
                                  Style::row()
                                    .w(10.0)
                                    .items_center()
                                    .justify_center(),
                                )
                                .children(|ui| {
                                  ui.container(
                                    Style::row()
                                      .w(8.0)
                                      .h(8.0)
                                      .rounded(4.0)
                                      .bg(if view.index == 0 {
                                        theme.accent
                                      } else {
                                        theme.border
                                      }),
                                  )
                                  .children(|_| {});
                                });
                                ui.container(
                                  Style::column()
                                    .w_fill()
                                    .gap(2.0)
                                    .pl((view.depth.min(2) as f32) * 8.0),
                                )
                                .children(|ui| {
                                  ui.row()
                                    .w_fill()
                                    .gap(6.0)
                                    .items_center()
                                    .children(|ui| {
                                      let empty = view.name.trim().is_empty();
                                      ui.text(if empty {
                                        t(locale, "versions_untitled").to_string()
                                      } else {
                                        view.name.clone()
                                      })
                                      .text_size(12.5)
                                      .text_color(if empty {
                                        theme.muted_foreground
                                      } else {
                                        theme.foreground
                                      })
                                      .truncate();
                                    });
                                  ui.row()
                                    .w_fill()
                                    .gap(4.0)
                                    .items_center()
                                    .children(|ui| {
                                      ui.text(view.time_label.clone())
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground);
                                      ui.text("·")
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground.alpha(0.60));
                                      ui.text(format!(
                                        "{} {}",
                                        view.steps,
                                        t(locale, "versions_step_unit")
                                      ))
                                      .text_size(10.5)
                                      .text_color(theme.muted_foreground);
                                      ui.text("·")
                                        .text_size(10.5)
                                        .text_color(theme.muted_foreground.alpha(0.60));
                                      ui.text(format!(
                                        "{} {}",
                                        view.edges,
                                        t(locale, "versions_edge_unit")
                                      ))
                                      .text_size(10.5)
                                      .text_color(theme.muted_foreground);
                                      for tag in view.tags.iter().take(2) {
                                        let ((), pill) = ui
                                          .container(
                                            Style::row()
                                              .h(18.0)
                                              .px(5.0)
                                              .gap(2.0)
                                              .items_center()
                                              .rounded(4.0)
                                              .bg(theme.muted),
                                          )
                                          .hover(|s| s.bg(theme.muted.alpha(0.75)))
                                          .children_with_response(|ui| {
                                            ui.text(format!("#{tag}"))
                                              .text_size(10.0)
                                              .text_color(theme.muted_foreground);
                                            ui.text("×")
                                              .text_size(10.0)
                                              .text_color(theme.muted_foreground.alpha(0.70));
                                          });
                                        ui.tooltip(
                                          &pill,
                                          t(locale, "versions_remove_tag")
                                            .replace("{tag}", tag),
                                        );
                                        if pill.clicked() {
                                          remove_tag = Some((view.id.clone(), tag.clone()));
                                        }
                                      }
                                      if view.tags.len() > 2 {
                                        ui.text(format!("+{}", view.tags.len() - 2))
                                          .text_size(10.0)
                                          .text_color(theme.muted_foreground);
                                      }
                                      ui.spacer();
                                      if let Some((added, removed, modified)) = view.summary {
                                        if added > 0 {
                                          ui.text(format!("+{added}"))
                                            .mono()
                                            .text_size(10.0)
                                            .text_color(theme.success);
                                        }
                                        if removed > 0 {
                                          ui.text(format!("−{removed}"))
                                            .mono()
                                            .text_size(10.0)
                                            .text_color(theme.danger);
                                        }
                                        if modified > 0 {
                                          ui.text(format!("~{modified}"))
                                            .mono()
                                            .text_size(10.0)
                                            .text_color(theme.warning);
                                        }
                                      }
                                      if view.is_current {
                                        ui.text(t(locale, "versions_current"))
                                          .text_size(10.0)
                                          .font_medium()
                                          .text_color(theme.accent);
                                      }
                                    });
                                });
                              });
                            if main_resp.clicked() {
                              row_toggle = Some(view.id.clone());
                            }
                            let more = ui
                              .button("")
                              .icon(IconName::More)
                              .small()
                              .ghost()
                              .icon_only()
                              .tooltip(t(locale, "versions_actions"))
                              .response();
                            ui.dropdown_menu(&more).children(|ui| {
                              if ui
                                .menu_item(t(locale, "versions_edit_message"))
                                .icon(IconName::Edit)
                                .clicked()
                              {
                                menu_action =
                                  Some((view.id.clone(), VersionRowMenuAction::Rename));
                              }
                              if ui
                                .menu_item(t(locale, "versions_edit_tag"))
                                .icon(IconName::Tag)
                                .clicked()
                              {
                                menu_action =
                                  Some((view.id.clone(), VersionRowMenuAction::Tag));
                              }
                              if ui
                                .menu_item(t(locale, "versions_restore"))
                                .icon(IconName::RotateCcw)
                                .disabled(active_running)
                                .clicked()
                              {
                                menu_action =
                                  Some((view.id.clone(), VersionRowMenuAction::Restore));
                              }
                              ui.menu_separator();
                              if ui
                                .menu_item(t(locale, "versions_menu_delete"))
                                .icon(IconName::Trash)
                                .danger()
                                .disabled(active_running)
                                .clicked()
                              {
                                menu_action =
                                  Some((view.id.clone(), VersionRowMenuAction::Delete));
                              }
                            });
                          });
                          if let Some(diff) = &view.expanded_diff {
                            ui.container(
                              Style::column()
                                .w_fill()
                                .bg(theme.muted)
                                .pt(2.0)
                                .pb(12.0)
                                .pl(44.0)
                                .pr(8.0)
                                .gap(6.0),
                            )
                            .children(|ui| {
                              ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                                ui.text(t(locale, "versions_diff"))
                                  .text_size(10.5)
                                  .text_color(theme.muted_foreground);
                                ui.combobox(
                                  &mut tab.version_compare_target,
                                  &compare_options,
                                )
                                .placeholder(t(locale, "versions_workspace"))
                                .w(136.0);
                              });
                              ui.column().w_fill().gap(3.0).children(|ui| {
                                if diff.is_empty() {
                                  ui.text(t(locale, "versions_no_changes"))
                                    .text_size(11.0)
                                    .text_color(theme.muted_foreground);
                                } else {
                                  for label in &diff.added {
                                    diff_line(ui, &theme, "+", theme.success, label);
                                  }
                                  for label in &diff.removed {
                                    diff_line(ui, &theme, "−", theme.danger, label);
                                  }
                                  for label in &diff.modified {
                                    diff_line(ui, &theme, "~", theme.warning, label);
                                  }
                                  if diff.added_edges > 0 {
                                    diff_line(
                                      ui,
                                      &theme,
                                      "+",
                                      theme.success,
                                      &format!(
                                        "{} {}",
                                        diff.added_edges,
                                        t(locale, "versions_edges")
                                      ),
                                    );
                                  }
                                  if diff.removed_edges > 0 {
                                    diff_line(
                                      ui,
                                      &theme,
                                      "−",
                                      theme.danger,
                                      &format!(
                                        "{} {}",
                                        diff.removed_edges,
                                        t(locale, "versions_edges")
                                      ),
                                    );
                                  }
                                }
                              });
                              ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                                if ui
                                  .button(t(locale, "versions_restore"))
                                  .small()
                                  .outline()
                                  .disabled(active_running)
                                  .clicked()
                                {
                                  request_restore = Some(view.id.clone());
                                }
                                ui.spacer();
                                if ui
                                  .button(t(locale, "versions_menu_delete"))
                                  .small()
                                  .ghost()
                                  .disabled(active_running)
                                  .clicked()
                                {
                                  request_delete = Some(view.id.clone());
                                }
                              });
                            });
                          }
                          if let Some(ed) =
                            editor.as_mut().filter(|ed| ed.version_id == view.id)
                          {
                            ui.container(
                              Style::column()
                                .w_fill()
                                .bg(theme.muted)
                                .pt(2.0)
                                .pb(12.0)
                                .pl(44.0)
                                .pr(8.0)
                                .gap(6.0),
                            )
                            .children(|ui| {
                              let resp = ui
                                .text_input(&mut ed.value)
                                .placeholder(if ed.kind == VersionEditorKind::Name {
                                  t(locale, "versions_message_placeholder")
                                } else {
                                  t(locale, "versions_tag_placeholder")
                                })
                                .w_fill()
                                .response();
                              if resp.focused() {
                                actions.text_focused = true;
                              }
                              if ui.input().keys.contains(&Key::Escape) {
                                editor_cancel = true;
                              } else if resp.submitted() {
                                editor_commit = true;
                              }
                              ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                                if ui
                                  .button(t(locale, "save"))
                                  .small()
                                  .primary()
                                  .clicked()
                                {
                                  editor_commit = true;
                                }
                                if ui
                                  .button(t(locale, "cancel"))
                                  .small()
                                  .ghost()
                                  .clicked()
                                {
                                  editor_cancel = true;
                                }
                              });
                            });
                          }
                        });
                      }
                    });
                    if editor_cancel {
                      editor = None;
                    }
                    if editor_commit {
                      if let Some(ed) = editor.clone() {
                        let value = ed.value.trim().to_string();
                        if !value.is_empty() {
                          if let Some(entry) = tab
                            .versions
                            .iter_mut()
                            .find(|entry| entry.id == ed.version_id)
                          {
                            match ed.kind {
                              VersionEditorKind::Name => entry.name = value,
                              VersionEditorKind::Tag => {
                                let tag = value.trim_start_matches('#').to_string();
                                if !tag.is_empty() && !entry.tags.contains(&tag) {
                                  entry.tags.push(tag);
                                }
                              }
                            }
                            actions.save_versions = Some((
                              tab.id.clone(),
                              pipeline_id.clone(),
                              serialize_versions(&tab.versions),
                            ));
                          }
                        }
                      }
                      editor = None;
                    }
                    tab.version_editor = editor;
                  }
                }
              }
              if !tab.version_composer_open && !tab.versions.is_empty() {
                if tab.versions_clear_confirm {
                  ui.container(
                    Style::column()
                      .w_fill()
                      .gap(6.0)
                      .p(8.0)
                      .rounded(8.0)
                      .bg(theme.surface)
                      .border(1.0, theme.border),
                  )
                  .children(|ui| {
                    ui.text(t(locale, "versions_clear_confirm"))
                      .text_size(11.0)
                      .text_color(theme.muted_foreground);
                    ui.row().w_fill().gap(6.0).justify_end().children(|ui| {
                      if ui.button(t(locale, "cancel")).small().outline().clicked() {
                        tab.versions_clear_confirm = false;
                      }
                      if ui
                        .button(t(locale, "versions_clear_all"))
                        .small()
                        .danger()
                        .clicked()
                      {
                        tab.versions.clear();
                        tab.current_version_id = None;
                        tab.versions_clear_confirm = false;
                        tab.version_expanded = None;
                        tab.version_editor = None;
                        tab.version_pending = None;
                        tab.version_compare_target = "current".to_string();
                        actions.save_versions = Some((
                          tab.id.clone(),
                          pipeline_id.clone(),
                          serialize_versions(&tab.versions),
                        ));
                      }
                    });
                  });
                }
                ui.container(
                  Style::row()
                    .w_fill()
                    .h(36.0)
                    .gap(8.0)
                    .items_center(),
                )
                .children(|ui| {
                  ui.container(
                    Style::row()
                      .gap(2.0)
                      .p(2.0)
                      .rounded(7.0)
                      .bg(theme.muted),
                  )
                  .children(|ui| {
                    for (timeline, label) in [
                      (false, t(locale, "versions_list_view")),
                      (true, t(locale, "versions_timeline_view")),
                    ] {
                      let active = tab.versions_timeline == timeline;
                      let ((), resp) = ui
                        .container(
                          Style::row()
                            .h(20.0)
                            .px(8.0)
                            .items_center()
                            .rounded(5.0)
                            .bg(if active {
                              theme.background
                            } else {
                              theme.background.alpha(0.0)
                            }),
                        )
                        .children_with_response(|ui| {
                          ui.text(label)
                            .text_size(10.5)
                            .text_color(if active {
                              theme.foreground
                            } else {
                              theme.muted_foreground
                            });
                        });
                      if resp.clicked() && !active {
                        toggle_timeline = Some(timeline);
                      }
                    }
                  });
                  ui.spacer();
                  let ((), clear_resp) = ui
                    .container(Style::row().h(22.0).px(4.0).items_center())
                    .hover(|s| s.bg(theme.danger.alpha(0.08)))
                    .children_with_response(|ui| {
                      ui.text(t(locale, "versions_clear_all"))
                        .text_size(10.5)
                        .text_color(theme.muted_foreground);
                    });
                  if clear_resp.clicked() {
                    tab.versions_clear_confirm = true;
                  }
                });
              }
              if let Some(timeline) = toggle_timeline {
                tab.versions_timeline = timeline;
              }
              if clear_search {
                tab.versions_search.clear();
              }
              if save_clicked {
                let name = if tab.version_name.trim().is_empty() {
                  format!("v{}", tab.versions.len() + 1)
                } else {
                  tab.version_name.trim().to_string()
                };
                let tags: Vec<String> = tab
                  .version_tags_input
                  .split([',', '，'])
                  .map(|tag| tag.trim().trim_start_matches('#').to_string())
                  .filter(|tag| !tag.is_empty())
                  .collect();
                let parent_id = tab.current_version_id.clone();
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
                  tags,
                  parent_id,
                };
                tab.current_version_id = Some(entry.id.clone());
                tab.versions.insert(0, entry);
                tab.flow.mark_saved();
                tab.version_name.clear();
                tab.version_tags_input.clear();
                tab.version_composer_open = false;
                tab.versions_loaded = true;
                tab.versions_loading = false;
                tab.versions_message = Some(t(locale, "versions_saved").to_string());
                actions.save_versions = Some((
                  tab.id.clone(),
                  pipeline_id.clone(),
                  serialize_versions(&tab.versions),
                ));
              }
              if let Some((version_id, tag)) = remove_tag.clone() {
                if let Some(entry) = tab
                  .versions
                  .iter_mut()
                  .find(|entry| entry.id == version_id)
                {
                  entry.tags.retain(|existing| existing != &tag);
                  actions.save_versions = Some((
                    tab.id.clone(),
                    pipeline_id.clone(),
                    serialize_versions(&tab.versions),
                  ));
                }
                row_toggle = None;
              }
              if let Some(id) = row_toggle {
                if tab.version_expanded.as_deref() == Some(id.as_str()) {
                  tab.version_expanded = None;
                } else {
                  let parent = tab
                    .versions
                    .iter()
                    .find(|version| version.id == id)
                    .and_then(|version| version.parent_id.clone());
                  tab.version_compare_target = parent.unwrap_or_else(|| "current".to_string());
                  tab.version_expanded = Some(id);
                }
                tab.version_editor = None;
              }
              if let Some((id, action)) = menu_action {
                match action {
                  VersionRowMenuAction::Rename => {
                    let value = tab
                      .versions
                      .iter()
                      .find(|version| version.id == id)
                      .map(|version| version.name.clone())
                      .unwrap_or_default();
                    tab.version_editor = Some(VersionEditor {
                      version_id: id,
                      kind: VersionEditorKind::Name,
                      value,
                    });
                  }
                  VersionRowMenuAction::Tag => {
                    tab.version_editor = Some(VersionEditor {
                      version_id: id,
                      kind: VersionEditorKind::Tag,
                      value: String::new(),
                    });
                  }
                  VersionRowMenuAction::Restore => {
                    request_restore = Some(id);
                  }
                  VersionRowMenuAction::Delete => {
                    request_delete = Some(id);
                  }
                }
              }
              if let Some(id) = request_restore {
                if let Some(entry) = tab.versions.iter().find(|version| version.id == id) {
                  tab.version_pending = Some(VersionPendingAction::Restore {
                    id: entry.id.clone(),
                  });
                  ui.open_dialog(VERSION_RESTORE_DIALOG_KEY);
                }
              }
              if let Some(id) = request_delete {
                if let Some(entry) = tab.versions.iter().find(|version| version.id == id) {
                  tab.version_pending = Some(VersionPendingAction::Delete {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                  });
                  ui.open_dialog(VERSION_DELETE_DIALOG_KEY);
                }
              }
              if let Some(pending) = tab.version_pending.clone() {
                match &pending {
                  VersionPendingAction::Restore { id, .. } => {
                    let dialog = ui
                      .alert_dialog(
                        VERSION_RESTORE_DIALOG_KEY,
                        t(locale, "versions_confirm_restore_title"),
                      )
                      .description(t(locale, "versions_confirm_restore_desc"))
                      .confirm(t(locale, "versions_restore"));
                    if dialog.confirmed() {
                      restore_idx = tab
                        .versions
                        .iter()
                        .position(|version| version.id == *id);
                      tab.version_pending = None;
                    } else if ui.dialog_dismissed(VERSION_RESTORE_DIALOG_KEY) {
                      tab.version_pending = None;
                    }
                  }
                  VersionPendingAction::Delete { id, name } => {
                    let display = if name.trim().is_empty() {
                      t(locale, "versions_untitled").to_string()
                    } else {
                      name.clone()
                    };
                    let dialog = ui
                      .alert_dialog(
                        VERSION_DELETE_DIALOG_KEY,
                        t(locale, "versions_confirm_delete"),
                      )
                      .description(display)
                      .confirm(t(locale, "versions_delete"))
                      .danger();
                    if dialog.confirmed() {
                      delete_idx = tab
                        .versions
                        .iter()
                        .position(|version| version.id == *id);
                      tab.version_pending = None;
                    } else if ui.dialog_dismissed(VERSION_DELETE_DIALOG_KEY) {
                      tab.version_pending = None;
                    }
                  }
                }
              }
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
                  if tab.version_expanded.as_deref() == Some(removed.id.as_str()) {
                    tab.version_expanded = None;
                  }
                  if tab
                    .version_editor
                    .as_ref()
                    .is_some_and(|editor| editor.version_id == removed.id)
                  {
                    tab.version_editor = None;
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
            ViewPanel::Variables => {
              if header_action == Some("variables_menu") {
                tab.variables_menu_open = !tab.variables_menu_open;
              }
              let refs = tab.flow.variable_refs();
              let step_order = tab.flow.step_order();
              let mut refs_by_name: std::collections::BTreeMap<String, Vec<(usize, String, String)>> =
                std::collections::BTreeMap::new();
              for (name, node_id, command, param) in &refs {
                let step_index = step_order
                  .iter()
                  .position(|id| id == node_id)
                  .map(|index| index + 1)
                  .unwrap_or(0);
                refs_by_name
                  .entry(name.clone())
                  .or_default()
                  .push((step_index, command.clone(), param.clone()));
              }
              let declared_names: std::collections::BTreeSet<String> = tab
                .declared_variables
                .iter()
                .map(|decl| decl.name.clone())
                .collect();
              let pending: Vec<super::VariableDecl> = tab
                .declared_variables
                .iter()
                .filter(|decl| decl.default_value.trim().is_empty())
                .cloned()
                .collect();
              let ready: Vec<super::VariableDecl> = tab
                .declared_variables
                .iter()
                .filter(|decl| !decl.default_value.trim().is_empty())
                .cloned()
                .collect();
              let referenced_only: Vec<String> = refs_by_name
                .keys()
                .filter(|name| !declared_names.contains(*name))
                .cloned()
                .collect();
              let is_empty = tab.declared_variables.is_empty() && referenced_only.is_empty();

              // Panel menu (header "…"): clear all variables with confirm.
              if tab.variables_menu_open && !tab.declared_variables.is_empty() {
                ui.container(
                  Style::row()
                    .w_fill()
                    .h(34.0)
                    .px(10.0)
                    .items_center()
                    .rounded(7.0)
                    .bg(theme.surface)
                    .border(1.0, theme.border),
                )
                .children(|ui| {
                  if ui
                    .button(t(locale, "variable_clear_all"))
                    .small()
                    .danger()
                    .clicked()
                  {
                    tab.variables_menu_open = false;
                    tab.variables_clear_confirm = true;
                  }
                });
              }
              if tab.variables_clear_confirm && !tab.declared_variables.is_empty() {
                ui.container(
                  Style::column()
                    .w_fill()
                    .gap(6.0)
                    .p(10.0)
                    .rounded(8.0)
                    .bg(theme.surface)
                    .border(1.0, theme.border),
                )
                .children(|ui| {
                  ui.text(
                    t(locale, "variable_confirm_clear")
                      .replace("{count}", &tab.declared_variables.len().to_string()),
                  )
                  .text_size(11.5)
                  .font_medium()
                  .text_color(theme.foreground);
                  ui.text(t(locale, "variable_confirm_clear_desc"))
                    .text_size(10.5)
                    .text_color(theme.muted_foreground);
                  ui.row().w_fill().gap(6.0).justify_end().children(|ui| {
                    if ui.button(t(locale, "cancel")).small().outline().clicked() {
                      tab.variables_clear_confirm = false;
                    }
                    if ui
                      .button(t(locale, "variable_confirm_action"))
                      .small()
                      .danger()
                      .clicked()
                    {
                      tab.declared_variables.clear();
                      tab.variables.clear();
                      tab.variables_clear_confirm = false;
                      tab.variable_expanded = None;
                      tab.variable_editing = None;
                      tab.variable_row_menu = None;
                    }
                  });
                });
              }

              let mut events = VariableBatchEvents::default();
              if is_empty && !tab.variable_add_open {
                ui.column().w_fill().gap(6.0).pt(36.0).children(|ui| {
                  ui.text(t(locale, "variable_empty_title"))
                    .text_size(12.5)
                    .font_medium()
                    .text_color(theme.foreground);
                  ui.text(t(locale, "variable_empty_desc1"))
                    .text_size(11.0)
                    .text_color(theme.muted_foreground);
                  ui.text(t(locale, "variable_empty_desc2"))
                    .text_size(11.0)
                    .text_color(theme.muted_foreground);
                  if ui
                    .button(t(locale, "add_variable"))
                    .small()
                    .primary()
                    .clicked()
                  {
                    tab.variable_add_open = true;
                  }
                });
              } else {
                ui.scroll().w_fill().h_fill().gap(0.0).children(|ui| {
                  if !pending.is_empty() {
                    variable_group_header(
                      ui,
                      t(locale, "variable_group_pending"),
                      pending.len(),
                      true,
                    );
                    ui.text(t(locale, "variable_pending_hint"))
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                    let batch = render_declared_variable_rows(
                      ui,
                      &theme,
                      locale,
                      tab,
                      &pending,
                      &refs_by_name,
                      &mut actions.text_focused,
                    );
                    merge_variable_events(&mut events, batch);
                  }
                  if !ready.is_empty() {
                    variable_group_header(
                      ui,
                      t(locale, "variable_group_ready"),
                      ready.len(),
                      false,
                    );
                    let batch = render_declared_variable_rows(
                      ui,
                      &theme,
                      locale,
                      tab,
                      &ready,
                      &refs_by_name,
                      &mut actions.text_focused,
                    );
                    merge_variable_events(&mut events, batch);
                  }
                  if !referenced_only.is_empty() {
                    variable_group_header(
                      ui,
                      t(locale, "variable_group_referenced"),
                      referenced_only.len(),
                      false,
                    );
                    let mut dummy = String::new();
                    for name in &referenced_only {
                      let refs = refs_by_name
                        .get(name)
                        .map(|list| list.as_slice())
                        .unwrap_or(&[]);
                      let open = tab.variable_expanded.as_deref() == Some(name.as_str());
                      let row_events = variable_row(
                        ui,
                        &theme,
                        locale,
                        VariableRowState {
                          name,
                          value: "",
                          declared: false,
                          refs,
                          open,
                          editing: false,
                          menu_open: false,
                          value_type: "string",
                          draft: &mut dummy,
                        },
                        &mut actions.text_focused,
                      );
                      if row_events.toggle {
                        events.toggle = Some(name.clone());
                      }
                      if row_events.declare {
                        events.declare = Some(name.clone());
                      }
                      if row_events.copy {
                        events.copy = Some(name.clone());
                      }
                    }
                  }
                  if tab.variable_add_open {
                    let name_value = tab.variable_new_name.trim().to_string();
                    let name_valid = valid_variable_name(&name_value);
                    let name_taken = declared_names.contains(&name_value)
                      || referenced_only.iter().any(|name| name == &name_value);
                    let can_add = !name_value.is_empty() && name_valid && !name_taken;
                    let mut add_now = false;
                    let mut cancel_add = false;
                    ui.container(
                      Style::column()
                        .w_fill()
                        .gap(6.0)
                        .p(8.0)
                        .rounded(8.0)
                        .bg(theme.surface)
                        .border(1.0, theme.border),
                    )
                    .children(|ui| {
                      ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                        let resp = ui
                          .text_input(&mut tab.variable_new_name)
                          .placeholder(t(locale, "variable_name"))
                          .w_fill()
                          .response();
                        if resp.focused() {
                          actions.text_focused = true;
                        }
                        let options: Vec<(String, &str)> = vec![
                          ("string".to_string(), t(locale, "variable_type_string")),
                          ("number".to_string(), t(locale, "variable_type_number")),
                          ("path".to_string(), t(locale, "variable_type_path")),
                        ];
                        ui.select(&mut tab.variable_new_type, &options).w(78.0);
                        if ui
                          .button(t(locale, "command_add"))
                          .small()
                          .primary()
                          .disabled(!can_add)
                          .clicked()
                        {
                          add_now = true;
                        }
                        if ui.button(t(locale, "cancel")).small().ghost().clicked() {
                          cancel_add = true;
                        }
                      });
                      let invalid = !name_value.is_empty() && !name_valid;
                      let hint = if invalid {
                        t(locale, "variable_name_rule").to_string()
                      } else if name_taken {
                        t(locale, "variable_duplicate_name").to_string()
                      } else {
                        format!(
                          "{}; {}",
                          t(locale, "variable_name_rule"),
                          t(locale, "variable_name_usage")
                        )
                      };
                      ui.text(hint).text_size(10.0).text_color(if invalid || name_taken {
                        theme.danger
                      } else {
                        theme.muted_foreground.alpha(0.70)
                      });
                    });
                    if add_now {
                      tab.declared_variables.push(super::VariableDecl {
                        name: name_value.clone(),
                        default_value: String::new(),
                        value_type: tab.variable_new_type.clone(),
                      });
                      tab.variables.entry(name_value).or_default();
                      tab.variable_new_name.clear();
                      tab.variable_add_open = false;
                    }
                    if cancel_add {
                      tab.variable_add_open = false;
                      tab.variable_new_name.clear();
                    }
                  } else if !is_empty {
                    let ((), add_resp) = ui
                      .container(
                        Style::row()
                          .w_fill()
                          .h(32.0)
                          .px(8.0)
                          .gap(6.0)
                          .items_center()
                          .rounded(8.0)
                          .border(1.0, theme.border),
                      )
                      .hover(|s| s.bg(theme.muted.alpha(0.40)))
                      .children_with_response(|ui| {
                        ui.text(format!("+ {}", t(locale, "add_variable")))
                          .text_size(11.5)
                          .text_color(theme.muted_foreground);
                      });
                    if add_resp.clicked() {
                      tab.variable_add_open = true;
                    }
                  }
                });
              }

              if !is_empty {
                ui.container(Style::row().w_fill().h(30.0).gap(6.0).items_center()).children(|ui| {
                  ui.text(
                    t(locale, "variable_total")
                      .replace("{count}", &tab.declared_variables.len().to_string()),
                  )
                  .text_size(10.5)
                  .text_color(theme.muted_foreground);
                  if !pending.is_empty() {
                    ui.text("·")
                      .text_size(10.5)
                      .text_color(theme.muted_foreground.alpha(0.60));
                    ui.text(
                      t(locale, "variable_pending_total")
                        .replace("{count}", &pending.len().to_string()),
                    )
                    .text_size(10.5)
                    .text_color(theme.warning);
                  }
                  if !referenced_only.is_empty() {
                    ui.spacer();
                    ui.text(
                      t(locale, "variable_referenced_total")
                        .replace("{count}", &referenced_only.len().to_string()),
                    )
                    .mono()
                    .text_size(9.5)
                    .text_color(theme.muted_foreground.alpha(0.60));
                  }
                });
              }

              if let Some(name) = events.copy.take() {
                ui.copy_text(format!("{{{{{}}}}}", name));
              }
              if let Some(name) = events.toggle {
                tab.variable_expanded = if tab.variable_expanded.as_deref() == Some(name.as_str()) {
                  None
                } else {
                  Some(name)
                };
              }
              if let Some((name, value)) = events.start_edit {
                tab.variable_editing = Some(name);
                tab.variable_draft = value;
              }
              if events.cancel_edit {
                tab.variable_editing = None;
              }
              if let Some(name) = events.commit {
                let draft = tab.variable_draft.clone();
                if let Some(decl) = tab
                  .declared_variables
                  .iter_mut()
                  .find(|decl| decl.name == name)
                {
                  decl.default_value = draft.clone();
                }
                tab.variables.insert(name, draft);
                tab.variable_editing = None;
              }
              if let Some(name) = events.delete {
                tab.declared_variables.retain(|decl| decl.name != name);
                tab.variables.remove(&name);
                if tab.variable_editing.as_deref() == Some(name.as_str()) {
                  tab.variable_editing = None;
                }
                if tab.variable_row_menu.as_deref() == Some(name.as_str()) {
                  tab.variable_row_menu = None;
                }
              }
              if let Some(name) = events.declare {
                if !tab.declared_variables.iter().any(|decl| decl.name == name) {
                  tab.declared_variables.push(super::VariableDecl {
                    name: name.clone(),
                    default_value: String::new(),
                    value_type: "string".to_string(),
                  });
                  tab.variables.entry(name.clone()).or_default();
                  tab.variable_expanded = Some(name);
                }
              }
              if let Some(name) = events.toggle_menu {
                tab.variable_row_menu = if tab.variable_row_menu.as_deref() == Some(name.as_str()) {
                  None
                } else {
                  Some(name)
                };
              }
              if let Some((name, kind)) = events.set_type {
                if let Some(decl) = tab
                  .declared_variables
                  .iter_mut()
                  .find(|decl| decl.name == name)
                {
                  decl.value_type = kind;
                }
              }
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


