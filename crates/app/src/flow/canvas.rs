//! M2 flow canvas: real CPUI node controls on a pan/zoom canvas, bezier
//! edges, right-drag connect, right-drag cut (card text preserved through an
//! offscreen snapshot), marquee selection, undo/redo and clipboard.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpui::{
  CursorIcon, Font, IconName, Key, LineCap, Painter, Path, Rect, Shortcut, Sizing, StrokeStyle,
  Style, Theme, Ui,
};
use easycsv_core::commands::{self, CommandSpec};
use easycsv_core::pipeline::{CommandParameter, PipelineCommand};

use crate::i18n::{Locale, t};
use crate::workbench::one_line;

use super::cut::{
  calculate_fall_vector, cut_intersection_points, draw_katana, fall_state, generate_cut_polygons,
  rounded_rect_path,
};
use super::geometry::{
  Side, anchor, ctrl, dist, edge_curve, opposite, pick_start_side, point_in_rect,
  point_to_line_distance, rects_intersect, resolve_sides, seg_rect, segs_intersect,
  straight_edge_endpoints, would_create_cycle,
};
use super::model::{
  CLOSE_MS, CUT_EDGE_PROXIMITY, ClosingCut, CutAnim, CutPart, EDGE_FADE_MS, FallingHalf, FlowEdge,
  FlowNode, Gesture, GraphSnapshot, INPUT_NODE_H, INPUT_NODE_W, MAX_ZOOM, MIN_ZOOM, NODE_FALL_MS,
  NODE_R, NodeId, NodeKind, SWEEP_MS, StepCommand, Tool, extract_placeholders,
  resolve_placeholders,
};
use super::snapshot::{render_falling_half, snapshot_step_card};

/// Runtime status painted onto step node borders (set by the app each frame).
fn now_unix() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|duration| duration.as_secs())
    .unwrap_or(0)
}

/// React FlowPanel `formatRelativeTime`: `just now` / `Ns` / `Nm ago` / `Nh ago`
/// / `Nd ago`.
fn relative_time_label(locale: Locale, saved_unix: u64) -> String {
  let diff = now_unix().saturating_sub(saved_unix);
  if diff < 5 {
    t(locale, "flow_just_now").to_string()
  } else if diff < 60 {
    format!("{diff}s")
  } else if diff < 3600 {
    t(locale, "flow_minutes_ago").replace("{n}", &(diff / 60).to_string())
  } else if diff < 86_400 {
    t(locale, "flow_hours_ago").replace("{n}", &(diff / 3600).to_string())
  } else {
    t(locale, "flow_days_ago").replace("{n}", &(diff / 86_400).to_string())
  }
}

/// Keycap chip matching React GestureLegend's `<kbd>`: 18px tall, radius 3,
/// 1px border, mono 9.5px. Returns the chip width.
fn draw_keycap(p: &mut Painter, font: Font, x: f32, y: f32, label: &str, theme: &Theme) -> f32 {
  let width = p.measure(font, label) + 12.0;
  p.rounded(Rect::new(x, y, width, 18.0), 3.0, theme.border);
  p.rounded(
    Rect::new(x + 1.0, y + 1.0, width - 2.0, 16.0),
    2.0,
    theme.background,
  );
  p.text(font, (x + 6.0, y + 3.5), label, theme.foreground);
  width
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RunVisualState {
  #[default]
  Idle,
  Running,
  Success,
  Error,
}

#[derive(Clone, Debug)]
pub struct FlowFileInfo {
  pub name: String,
  pub rows: usize,
  pub cols: usize,
  pub delimiter: String,
  /// TableNode preview: original headers and the first five data rows.
  pub headers: Vec<String>,
  pub preview_rows: Vec<Vec<String>>,
}

impl FlowFileInfo {
  fn short_name(&self) -> String {
    let mut chars = self.name.chars();
    let mut out: String = chars.by_ref().take(22).collect();
    if chars.next().is_some() {
      out.push('…');
    }
    out
  }
}

#[allow(clippy::too_many_arguments)]
/// One-line parameter summary for a command card (non-empty values only).
fn command_summary(node: &FlowNode, zh: bool) -> String {
  let Some(spec) = commands::find_command(&node.command_id) else {
    return node.command_id.clone();
  };
  let mut parts = Vec::new();
  for param in &spec.parameters {
    let value = node.params.get(&param.name).map(|v| v.trim()).unwrap_or("");
    if param.is_flag() {
      if value == "true" || value == "1" {
        parts.push(format!("--{}", param.name));
      }
    } else if !value.is_empty() {
      parts.push(format!("{}={}", param.name, value));
    }
  }
  if parts.is_empty() {
    spec.description_for(zh).to_string()
  } else {
    parts.join(" · ")
  }
}

fn flow_curve(ss: Side, sp: (f32, f32), ts: Side, tp: (f32, f32)) -> ((f32, f32), (f32, f32)) {
  (
    ctrl(ss, sp.0, sp.1, tp.0, tp.1),
    ctrl(ts, tp.0, tp.1, sp.0, sp.1),
  )
}

/// Active parameter chips shown on a step card, React `PipelineStepNode`
/// order: value parameters first, then enabled flags.
fn command_chips(node: &FlowNode, spec: &CommandSpec) -> Vec<String> {
  let mut values = Vec::new();
  let mut flags = Vec::new();
  for param in &spec.parameters {
    let raw = node
      .params
      .get(&param.name)
      .map(String::as_str)
      .unwrap_or("");
    let value = if raw.trim().is_empty() {
      param.default_value()
    } else {
      raw.to_string()
    };
    if param.is_flag() {
      if value == "true" || value == "1" {
        flags.push(format!("--{}", param.name));
      }
    } else if !value.trim().is_empty() {
      values.push(format!("{}={}", param.name, value.trim()));
    }
  }
  values.extend(flags);
  values
}

fn clip_chars(text: &str, max: usize) -> String {
  let count = text.chars().count();
  let mut out: String = text.chars().take(max).collect();
  if count > max {
    out.push('…');
  }
  out
}

/// Quote a command-line value the way the React `commandTokens` helper does:
/// whitespace or quotes wrap it in double quotes (escaping inner quotes).
fn quote_shell(value: &str) -> String {
  if value
    .chars()
    .any(|ch| ch.is_whitespace() || ch == '"' || ch == '\'')
  {
    format!("\"{}\"", value.replace('"', "\\\""))
  } else {
    value.to_string()
  }
}

/// Serialize one command's params according to the embedded metadata order.
pub fn serialize_command_params(
  spec: &CommandSpec,
  params: &BTreeMap<String, String>,
) -> Vec<CommandParameter> {
  spec
    .parameters
    .iter()
    .map(|param| {
      let raw = params
        .get(&param.name)
        .cloned()
        .unwrap_or_else(|| param.default_value());
      let value = if param.is_flag() {
        if raw == "true" || raw == "1" {
          "true".to_string()
        } else {
          String::new()
        }
      } else {
        raw.trim().to_string()
      };
      CommandParameter {
        name: param.name.clone(),
        value,
        is_positional: if param.is_positional() {
          Some(true)
        } else {
          None
        },
      }
    })
    .collect()
}

/// Right-click context menu anchored in canvas-local coordinates.
#[derive(Clone, Debug)]
struct ContextMenu {
  x: f32,
  y: f32,
  node: Option<NodeId>,
}

#[derive(Clone, Debug)]
enum ContextAction {
  Tidy,
  Fit,
  ResetZoom,
  ToggleDots,
  ToggleLegend,
  ToggleLock,
  ToggleSwap,
  Rename(NodeId),
  Duplicate(NodeId),
  Delete(NodeId),
}

const CONTEXT_MENU_W: f32 = 190.0;

/// Right-click menu for a column of the input node preview table.
#[derive(Clone, Debug)]
struct ColumnMenu {
  col: usize,
  x: f32,
  y: f32,
}

#[derive(Clone, Debug)]
enum ColumnMenuAction {
  Filter,
  Rename,
  Empty,
  NonEmpty,
  Blank,
  Dedup,
  CopyName,
  CopyColumn,
  Drop,
  Keep,
}

const COLUMN_MENU_W: f32 = 208.0;
const COLUMN_MENU_ITEMS: usize = 10;
const COLUMN_MENU_SEPS: usize = 5;

fn column_menu_geometry(menu: &ColumnMenu, size: (f32, f32)) -> (f32, f32, f32) {
  let h = 8.0 + 24.0 + COLUMN_MENU_ITEMS as f32 * 26.0 + COLUMN_MENU_SEPS as f32 * 7.0;
  let x = menu.x.clamp(4.0, (size.0 - COLUMN_MENU_W - 4.0).max(4.0));
  let y = menu.y.clamp(4.0, (size.1 - h - 4.0).max(4.0));
  (x, y, h)
}

fn column_menu_item(ui: &mut Ui<'_>, theme: &Theme, label: &str, danger: bool) -> bool {
  let ((), resp) = ui
    .container(
      Style::row()
        .w_fill()
        .h(26.0)
        .px(8.0)
        .items_center()
        .rounded(4.0),
    )
    .hover(|s| {
      if danger {
        s.bg(theme.danger.alpha(0.10))
      } else {
        s.bg(theme.muted.alpha(0.55))
      }
    })
    .children_with_response(|ui| {
      ui.text(label.to_string())
        .text_size(12.0)
        .text_color(if danger {
          theme.danger
        } else {
          theme.foreground
        });
    });
  resp.clicked()
}

fn column_menu_sep(ui: &mut Ui<'_>, theme: &Theme) {
  ui.container(
    Style::row()
      .w_fill()
      .h(1.0)
      .my(3.0)
      .bg(theme.border.alpha(0.60)),
  )
  .children(|_| {});
}

fn context_menu_geometry(menu: &ContextMenu, size: (f32, f32)) -> (f32, f32, f32) {
  let h = if menu.node.is_some() { 94.0 } else { 216.0 };
  let x = menu.x.clamp(4.0, (size.0 - CONTEXT_MENU_W - 4.0).max(4.0));
  let y = menu.y.clamp(4.0, (size.1 - h - 4.0).max(4.0));
  (x, y, h)
}

fn context_menu_item(ui: &mut Ui<'_>, theme: &Theme, label: &str, checked: Option<bool>) -> bool {
  let ((), resp) = ui
    .container(
      Style::row()
        .w_fill()
        .h(27.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .rounded(5.0),
    )
    .hover(|s| s.bg(theme.accent.alpha(0.10)))
    .children_with_response(|ui| {
      if let Some(on) = checked {
        ui.container(Style::row().w(14.0)).children(|ui| {
          if on {
            ui.text("✓").text_size(12.0).text_color(theme.accent);
          }
        });
      }
      ui.text(label).text_size(12.0).text_color(theme.foreground);
    });
  resp.clicked()
}

pub struct FlowState {
  pub nodes: Vec<FlowNode>,
  pub edges: Vec<FlowEdge>,
  pub view_zoom: f32,
  pub view_pan: (f32, f32),
  pub tool: Tool,
  selected: HashSet<NodeId>,
  hovered: Option<NodeId>,
  gesture: Gesture,
  pending_edges: Vec<usize>,
  pending_nodes: Vec<NodeId>,
  pending_seams: HashMap<NodeId, ((f32, f32), (f32, f32))>,
  cut_started: Option<Instant>,
  cut_closing: Option<ClosingCut>,
  cut_anim: Option<CutAnim>,
  next_id: NodeId,
  undo_stack: Vec<GraphSnapshot>,
  redo_stack: Vec<GraphSnapshot>,
  clipboard: Option<(Vec<FlowNode>, Vec<FlowEdge>)>,
  pub palette_open: bool,
  pub palette_query: String,
  pub palette_selected: usize,
  /// Last pointer position seen while the palette was open; hover-follow only
  /// switches selection when the pointer actually moves (React keyboardNav).
  pub palette_pointer: Option<(f32, f32)>,
  panel_node: Option<NodeId>,
  panel_editing: Option<String>,
  /// Draft parameters edited in the open parameter panel; committed on
  /// "Update" and discarded on close/cancel (React ParamSheet).
  panel_draft: Option<BTreeMap<String, String>>,
  /// User-dragged offset of the parameter popover relative to its anchor.
  panel_offset: (f32, f32),
  /// Active popover header drag: `((pointer_x, pointer_y), offset_at_press)`.
  panel_drag: Option<((f32, f32), (f32, f32))>,
  /// Inline rename in progress for a step node: `(node id, draft title)`.
  node_rename: Option<(NodeId, String)>,
  notice: Option<(String, Instant)>,
  edit_group: Option<(NodeId, Instant)>,
  control_rects: Vec<Rect>,
  editing_node: Option<NodeId>,
  canvas_rect: Rect,
  canvas_size: (f32, f32),
  // Canvas-specific view toggles (design 033): dot grid can be hidden from the
  // rail's canvas menu; bottom_inset keeps the status row above the dock drawer.
  pub show_dots: bool,
  /// Show the bottom-left gesture hint (More menu → gesture legend).
  pub show_legend: bool,
  /// Dismissed the empty-canvas first-step guide card.
  pub hide_first_guide: bool,
  /// User-locked canvas (rail lock toggle): blocks editing gestures/shortcuts.
  pub canvas_locked: bool,
  /// Swap left/right mouse buttons: left performs connect/cut, right selects/pans.
  pub swap_mouse_buttons: bool,
  /// Runtime status painted onto step node borders (set by the app each frame).
  pub run_state: RunVisualState,
  /// Last run state seen while painting (drives the top rail's animation).
  rail_seen: RunVisualState,
  /// When the current rail state started (sweep phase / success fade timer).
  rail_since: Option<Instant>,
  /// Request from the parameter popover's help button (command id).
  pub help_request: Option<String>,
  context_menu: Option<ContextMenu>,
  /// Flow-space pointer position where the right-button gesture started.
  secondary_press_flow: Option<(f32, f32)>,
  pub bottom_inset: f32,
  run_requested: bool,
  graph_changed: bool,
  /// Unsaved edits since the last run / save (React FlowPanel `isDirty`).
  dirty: bool,
  /// Unix seconds of the last save/run, shown as relative time in the status row.
  last_saved_unix: u64,
  pub expression_edit_request: Option<NodeId>,
  pub duckdb_edit_request: Option<(NodeId, String)>,
  /// Pending column renames on the input node preview (column index → new
  /// header). Only written to a `rename` command when the user saves.
  input_renames: BTreeMap<usize, String>,
  /// Inline column-rename draft: `(column index, text)`.
  input_rename_edit: Option<(usize, String)>,
  input_rename_focus: bool,
  column_menu: Option<ColumnMenu>,
  /// Copy the full values of an input column (handled by the app, which owns
  /// the loaded rows; the canvas only has a five-row preview).
  pub copy_column_request: Option<usize>,
}

impl Default for FlowState {
  fn default() -> Self {
    Self::new()
  }
}

pub fn command_runnable(spec: &commands::CommandSpec) -> bool {
  // Core pipelines handle the DuckDB step natively (all-duckdb chain or
  // sequential materialization); the palette previously treated every native
  // command as unwired.
  spec.runnable_via_xan() || spec.id == "duckdb"
}

impl FlowState {
  pub fn new() -> Self {
    let mut s = Self {
      nodes: Vec::new(),
      edges: Vec::new(),
      view_zoom: 1.0,
      view_pan: (0.0, 0.0),
      tool: Tool::Pan,
      selected: HashSet::new(),
      hovered: None,
      gesture: Gesture::Idle,
      pending_edges: Vec::new(),
      pending_nodes: Vec::new(),
      pending_seams: HashMap::new(),
      cut_started: None,
      cut_closing: None,
      cut_anim: None,
      next_id: 2,
      undo_stack: Vec::new(),
      redo_stack: Vec::new(),
      clipboard: None,
      palette_open: false,
      palette_query: String::new(),
      palette_selected: 0,
      palette_pointer: None,
      panel_node: None,
      panel_editing: None,
      panel_draft: None,
      panel_offset: (0.0, 0.0),
      panel_drag: None,
      node_rename: None,
      notice: None,
      edit_group: None,
      control_rects: Vec::new(),
      editing_node: None,
      canvas_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
      canvas_size: (800.0, 340.0),
      show_dots: true,
      show_legend: true,
      hide_first_guide: false,
      canvas_locked: false,
      swap_mouse_buttons: false,
      run_state: RunVisualState::Idle,
      rail_seen: RunVisualState::Idle,
      rail_since: None,
      help_request: None,
      context_menu: None,
      secondary_press_flow: None,
      bottom_inset: 0.0,
      run_requested: false,
      graph_changed: false,
      dirty: false,
      last_saved_unix: now_unix(),
      expression_edit_request: None,
      duckdb_edit_request: None,
      input_renames: BTreeMap::new(),
      input_rename_edit: None,
      input_rename_focus: false,
      column_menu: None,
      copy_column_request: None,
    };
    s.reset();
    s
  }

  pub fn reset(&mut self) {
    self.nodes = vec![FlowNode::input(1, (48.0, 72.0))];
    self.edges.clear();
    self.next_id = 2;
    self.selected.clear();
    self.hovered = None;
    self.gesture = Gesture::Idle;
    self.pending_edges.clear();
    self.pending_nodes.clear();
    self.pending_seams.clear();
    self.cut_started = None;
    self.cut_closing = None;
    self.cut_anim = None;
    self.undo_stack.clear();
    self.redo_stack.clear();
    self.clipboard = None;
    self.palette_open = false;
    self.palette_query.clear();
    self.palette_selected = 0;
    self.panel_node = None;
    self.panel_editing = None;
    self.panel_draft = None;
    self.panel_offset = (0.0, 0.0);
    self.panel_drag = None;
    self.node_rename = None;
    self.input_renames.clear();
    self.input_rename_edit = None;
    self.input_rename_focus = false;
    self.column_menu = None;
    self.copy_column_request = None;
    self.context_menu = None;
    self.secondary_press_flow = None;
    self.notice = None;
    self.edit_group = None;
    self.control_rects.clear();
    self.editing_node = None;
    self.view_zoom = 1.0;
    self.view_pan = (0.0, 0.0);
    self.tool = Tool::Pan;
    self.graph_changed = false;
    self.dirty = false;
    self.last_saved_unix = now_unix();
  }

  pub fn open_palette(&mut self) {
    if self.cut_anim.is_none() {
      self.palette_open = true;
      self.palette_query.clear();
      self.palette_selected = 0;
      self.palette_pointer = None;
    }
  }

  pub fn close_palette(&mut self) {
    self.palette_open = false;
    self.palette_query.clear();
    self.palette_selected = 0;
    self.palette_pointer = None;
  }

  /// Accept a command from the app-level command palette overlay.
  pub fn pick_palette_command(&mut self, command_id: &str) {
    self.close_palette();
    self.add_command_node(command_id);
    self.touch();
  }

  pub fn take_run_request(&mut self) -> bool {
    std::mem::take(&mut self.run_requested)
  }

  pub fn take_changed(&mut self) -> bool {
    std::mem::take(&mut self.graph_changed)
  }

  /// Record an edit: schedule a graph write and mark the pipeline unsaved.
  fn touch(&mut self) {
    self.graph_changed = true;
    self.dirty = true;
  }

  /// The pipeline was run or saved: clear the unsaved flag and stamp the time.
  pub fn mark_saved(&mut self) {
    self.dirty = false;
    self.last_saved_unix = now_unix();
  }

  fn snapshot(&self) -> GraphSnapshot {
    GraphSnapshot {
      nodes: self.nodes.clone(),
      edges: self.edges.clone(),
    }
  }

  fn record_undo(&mut self) {
    self.record_snapshot_undo(self.snapshot());
  }

  fn record_snapshot_undo(&mut self, snap: GraphSnapshot) {
    self.undo_stack.push(snap);
    if self.undo_stack.len() > 80 {
      self.undo_stack.remove(0);
    }
    self.redo_stack.clear();
  }

  fn restore(&mut self, snap: GraphSnapshot) {
    self.nodes = snap.nodes;
    self.edges = snap.edges;
    let ids: HashSet<NodeId> = self.nodes.iter().map(|n| n.id).collect();
    self.selected.retain(|id| ids.contains(id));
    if self.panel_node.is_some_and(|id| !ids.contains(&id)) {
      self.panel_node = None;
      self.panel_editing = None;
      self.panel_draft = None;
    }
    self.max_id_from_nodes();
    self.gesture = Gesture::Idle;
    self.pending_edges.clear();
    self.pending_nodes.clear();
    self.pending_seams.clear();
    self.cut_anim = None;
    self.cut_closing = None;
    self.column_menu = None;
    self.input_rename_edit = None;
    self.input_rename_focus = false;
    self.touch();
  }

  fn max_id_from_nodes(&mut self) {
    let max_id = self.nodes.iter().map(|n| n.id).max().unwrap_or(1);
    self.next_id = self.next_id.max(max_id + 1);
  }

  pub fn can_undo(&self) -> bool {
    !self.undo_stack.is_empty()
  }

  pub fn can_redo(&self) -> bool {
    !self.redo_stack.is_empty()
  }

  pub fn undo(&mut self) {
    if let Some(snap) = self.undo_stack.pop() {
      self.redo_stack.push(self.snapshot());
      self.restore(snap);
      self.edit_group = None;
    }
  }

  pub fn redo(&mut self) {
    if let Some(snap) = self.redo_stack.pop() {
      self.undo_stack.push(self.snapshot());
      self.restore(snap);
      self.edit_group = None;
    }
  }

  fn copy_selection(&mut self) {
    let nodes: Vec<FlowNode> = self
      .nodes
      .iter()
      .filter(|n| n.is_step() && self.selected.contains(&n.id))
      .cloned()
      .collect();
    if nodes.is_empty() {
      return;
    }
    let ids: HashSet<NodeId> = nodes.iter().map(|n| n.id).collect();
    let edges: Vec<FlowEdge> = self
      .edges
      .iter()
      .filter(|e| ids.contains(&e.from) && ids.contains(&e.to))
      .copied()
      .collect();
    self.clipboard = Some((nodes, edges));
  }

  fn paste_clipboard(&mut self) {
    let Some((nodes, edges)) = self.clipboard.clone() else {
      return;
    };
    if nodes.is_empty() {
      return;
    }
    self.record_undo();
    let mut remap: HashMap<NodeId, NodeId> = HashMap::new();
    let mut pasted_ids: HashSet<NodeId> = HashSet::new();
    for mut node in nodes {
      let new_id = self.next_id;
      self.next_id += 1;
      remap.insert(node.id, new_id);
      node.id = new_id;
      node.pos = (node.pos.0 + 36.0, node.pos.1 + 36.0);
      pasted_ids.insert(new_id);
      self.nodes.push(node);
    }
    for edge in edges {
      if let (Some(&from), Some(&to)) = (remap.get(&edge.from), remap.get(&edge.to)) {
        self.edges.push(FlowEdge { from, to });
      }
    }
    self.selected = pasted_ids;
    self.touch();
  }

  /// Duplicate a single step node (offset copy, selected after paste).
  pub fn duplicate_node(&mut self, id: NodeId) {
    let previous = self.selected.clone();
    self.selected.clear();
    self.selected.insert(id);
    self.copy_selection();
    self.selected = previous;
    self.paste_clipboard();
    self.touch();
  }

  /// Delete one step node and its incident edges.
  pub fn delete_node(&mut self, id: NodeId) {
    self.select_only(id);
    self.delete_selection();
    self.touch();
  }

  fn delete_selection(&mut self) {
    let ids: Vec<NodeId> = self
      .nodes
      .iter()
      .filter(|n| n.is_step() && self.selected.contains(&n.id))
      .map(|n| n.id)
      .collect();
    if ids.is_empty() || self.cut_anim.is_some() {
      return;
    }
    self.record_undo();
    let set: HashSet<NodeId> = ids.into_iter().collect();
    self.nodes.retain(|n| !set.contains(&n.id));
    self
      .edges
      .retain(|e| !set.contains(&e.from) && !set.contains(&e.to));
    self.selected.clear();
    if self.panel_node.is_some_and(|id| set.contains(&id)) {
      self.panel_node = None;
      self.panel_draft = None;
    }
    self.touch();
  }

  fn cut_selection(&mut self) {
    if self.selected.iter().any(|id| self.is_step(*id)) {
      self.copy_selection();
      self.delete_selection();
    }
  }

  #[allow(dead_code)]
  fn is_filter(&self, id: NodeId) -> bool {
    self
      .nodes
      .iter()
      .any(|n| n.id == id && n.kind == NodeKind::Filter)
  }

  fn is_step(&self, id: NodeId) -> bool {
    self.nodes.iter().any(|n| n.id == id && n.is_step())
  }

  fn next_step_position(&self) -> (f32, f32) {
    let existing_steps = self.nodes.iter().filter(|n| n.is_step()).count();
    if let Some(max_x) = self
      .nodes
      .iter()
      .map(|n| n.pos.0 + n.size().0)
      .reduce(f32::max)
    {
      let base = self
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Input)
        .map(|n| n.pos.1)
        .unwrap_or(72.0);
      let y = if existing_steps == 0 {
        base + 12.0
      } else {
        base + 12.0 + ((existing_steps - 1) % 4) as f32 * 132.0
      };
      (max_x + 56.0, y)
    } else {
      (60.0, 60.0)
    }
  }

  pub fn add_filter_node(&mut self) {
    if self.cut_anim.is_some() {
      return;
    }
    self.record_undo();
    let pos = self.next_step_position();
    let id = self.next_id;
    self.next_id += 1;
    self.nodes.push(FlowNode::filter(id, pos));
    self.selected.clear();
    self.selected.insert(id);
    self.touch();
  }

  /// Add a pre-configured catalog command without opening its panel or
  /// rewriting the advanced graph edges (input-node column quick actions).
  pub fn add_quick_command(
    &mut self,
    command_id: &str,
    params: &[(&str, String)],
    label: &str,
  ) -> Option<NodeId> {
    if self.cut_anim.is_some() {
      return None;
    }
    let spec = commands::find_command(command_id)?;
    if !command_runnable(spec) {
      return None;
    }
    self.record_undo();
    let pos = self.next_step_position();
    let id = self.next_id;
    self.next_id += 1;
    let mut node = FlowNode::command(id, pos, spec);
    node.label = label.to_string();
    for (name, value) in params {
      node.params.insert((*name).to_string(), value.clone());
    }
    self.nodes.push(node);
    self.selected.clear();
    self.touch();
    Some(id)
  }

  /// Add any xan-runnable command from the embedded catalog, pre-filled with
  /// its metadata defaults, and open its parameter panel.
  pub fn add_command_node(&mut self, command_id: &str) -> Option<NodeId> {
    if self.cut_anim.is_some() {
      return None;
    }
    let spec = commands::find_command(command_id)?;
    if !command_runnable(spec) {
      self.set_notice("Native-only command is not wired yet", Instant::now());
      return None;
    }
    self.record_undo();
    let pos = self.next_step_position();
    let id = self.next_id;
    self.next_id += 1;
    self.nodes.push(FlowNode::command(id, pos, spec));
    self.selected.clear();
    self.selected.insert(id);
    self.open_panel(id);
    self.touch();
    Some(id)
  }

  /// Arrange the input node and every step in pipeline order on a single row.
  pub fn tidy(&mut self) -> bool {
    let order = self.step_order();
    let mut positions: Vec<(NodeId, (f32, f32))> = Vec::new();
    let mut x = 60.0 + INPUT_NODE_W + 80.0;
    let y = 120.0;
    for id in &order {
      if let Some(node) = self.node_by_id(*id) {
        let (w, _) = node.size();
        positions.push((*id, (x, y)));
        x += w + 70.0;
      }
    }
    if let Some(input) = self.nodes.iter().find(|node| node.kind == NodeKind::Input) {
      positions.push((input.id, (60.0, y)));
    }
    let any_moved = positions.iter().any(|(id, pos)| {
      self
        .node_by_id(*id)
        .is_some_and(|node| (node.pos.0 - pos.0).abs() > 0.5 || (node.pos.1 - pos.1).abs() > 0.5)
    });
    if !any_moved {
      return false;
    }
    self.record_undo();
    for (id, pos) in positions {
      if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
        node.pos = pos;
      }
    }
    self.touch();
    true
  }

  pub fn open_panel(&mut self, id: NodeId) {
    if self.is_step(id) {
      self.select_only(id);
      if self.panel_node != Some(id) {
        self.panel_offset = (0.0, 0.0);
        self.panel_drag = None;
        self.panel_draft = None;
      }
      self.panel_node = Some(id);
      self.panel_editing = self
        .node_by_id(id)
        .filter(|node| node.kind == NodeKind::Command)
        .and_then(|node| commands::find_command(&node.command_id))
        .and_then(|spec| {
          spec
            .parameters
            .iter()
            .find(|param| !param.is_flag())
            .or_else(|| spec.parameters.first())
        })
        .map(|param| param.name.clone());
    }
  }

  fn step_ordinal(&self, id: NodeId) -> usize {
    let mut count = 0;
    for node in &self.nodes {
      if node.is_step() {
        count += 1;
      }
      if node.id == id {
        return count.max(1);
      }
    }
    1
  }

  fn node_index(&self, id: NodeId) -> Option<usize> {
    self.nodes.iter().position(|n| n.id == id)
  }

  fn node_by_id(&self, id: NodeId) -> Option<&FlowNode> {
    self.nodes.iter().find(|n| n.id == id)
  }

  fn node_is_falling(&self, id: NodeId) -> bool {
    let Some(anim) = &self.cut_anim else {
      return false;
    };
    anim.parts.iter().any(|p| p.node_id == id)
  }

  fn node_at(&self, flow: (f32, f32)) -> Option<&FlowNode> {
    self.nodes.iter().rev().find(|n| {
      if self.node_is_falling(n.id) {
        return false;
      }
      let (w, h) = n.size();
      point_in_rect(flow, (n.pos.0, n.pos.1, w, h))
    })
  }

  fn to_screen(&self, flow: (f32, f32)) -> (f32, f32) {
    (
      flow.0 * self.view_zoom + self.view_pan.0,
      flow.1 * self.view_zoom + self.view_pan.1,
    )
  }

  fn to_flow(&self, screen: (f32, f32)) -> (f32, f32) {
    (
      (screen.0 - self.view_pan.0) / self.view_zoom.max(0.01),
      (screen.1 - self.view_pan.1) / self.view_zoom.max(0.01),
    )
  }

  fn zoom_about(&mut self, anchor_screen: (f32, f32), factor: f32) {
    let old_flow = self.to_flow(anchor_screen);
    self.view_zoom = (self.view_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    self.view_pan = (
      anchor_screen.0 - old_flow.0 * self.view_zoom,
      anchor_screen.1 - old_flow.1 * self.view_zoom,
    );
  }

  /// Zoom reset to 100% (React canvas menu「重置缩放」).
  pub fn reset_zoom(&mut self) {
    self.view_zoom = 1.0;
  }

  pub fn fit_view(&mut self) {
    let visible: Vec<&FlowNode> = self
      .nodes
      .iter()
      .filter(|n| !self.node_is_falling(n.id))
      .collect();
    if visible.is_empty() {
      self.view_zoom = 1.0;
      self.view_pan = (0.0, 0.0);
      return;
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for n in &visible {
      let (w, h) = n.size();
      min_x = min_x.min(n.pos.0);
      min_y = min_y.min(n.pos.1);
      max_x = max_x.max(n.pos.0 + w);
      max_y = max_y.max(n.pos.1 + h);
    }
    let (cw, ch) = self.canvas_size;
    let bw = (max_x - min_x).max(1.0) + 96.0;
    let bh = (max_y - min_y).max(1.0) + 96.0;
    let zoom = (cw / bw).min(ch / bh).clamp(MIN_ZOOM, 1.25);
    self.view_zoom = zoom;
    self.view_pan = (
      (cw - (max_x - min_x) * zoom) / 2.0 - min_x * zoom,
      (ch - (max_y - min_y) * zoom) / 2.0 - min_y * zoom,
    );
  }

  /// All step nodes in execution order (Kahn over step↔step edges, ties by x).
  pub fn step_order(&self) -> Vec<NodeId> {
    let steps: Vec<&FlowNode> = self.nodes.iter().filter(|n| n.is_step()).collect();
    if steps.is_empty() {
      return Vec::new();
    }
    let ids: HashSet<NodeId> = steps.iter().map(|n| n.id).collect();
    let mut indegree: HashMap<NodeId, usize> = ids.iter().map(|&id| (id, 0)).collect();
    let mut outgoing: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for edge in &self.edges {
      if ids.contains(&edge.from) && ids.contains(&edge.to) && edge.from != edge.to {
        outgoing.entry(edge.from).or_default().push(edge.to);
        *indegree.entry(edge.to).or_insert(0) += 1;
      }
    }
    let mut ready: Vec<NodeId> = steps
      .iter()
      .filter(|n| indegree.get(&n.id).copied().unwrap_or(0) == 0)
      .map(|n| n.id)
      .collect();
    let x_of = |id: NodeId| -> f32 {
      self
        .nodes
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.pos.0)
        .unwrap_or(0.0)
    };
    ready.sort_by(|a, b| {
      x_of(*a)
        .partial_cmp(&x_of(*b))
        .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut order: Vec<NodeId> = Vec::new();
    while let Some(id) = ready.first().copied() {
      ready.remove(0);
      order.push(id);
      if let Some(nexts) = outgoing.get(&id) {
        for &next in nexts {
          if let Some(deg) = indegree.get_mut(&next) {
            *deg = deg.saturating_sub(1);
            if *deg == 0 {
              ready.push(next);
            }
          }
        }
        ready.sort_by(|a, b| {
          x_of(*a)
            .partial_cmp(&x_of(*b))
            .unwrap_or(std::cmp::Ordering::Equal)
        });
      }
    }
    if order.len() < steps.len() {
      let mut rest: Vec<&FlowNode> = steps
        .iter()
        .copied()
        .filter(|n| !order.contains(&n.id))
        .collect();
      rest.sort_by(|a, b| {
        a.pos
          .0
          .partial_cmp(&b.pos.0)
          .unwrap_or(std::cmp::Ordering::Equal)
      });
      order.extend(rest.into_iter().map(|n| n.id));
    }
    order
  }

  /// Filter expressions in execution order (simple mode / legacy tests).
  #[allow(dead_code)]
  pub fn pipeline_expressions(&self) -> Vec<(NodeId, String)> {
    self
      .step_order()
      .into_iter()
      .filter_map(|id| {
        self
          .node_by_id(id)
          .filter(|n| n.kind == NodeKind::Filter)
          .map(|n| (id, n.expression.clone()))
      })
      .collect()
  }

  pub fn step_commands(&self) -> Vec<StepCommand> {
    self.step_commands_with_vars(&BTreeMap::new())
  }

  /// Split step nodes into executable branches (input → leaf chains), matching
  /// React `buildExecutionBranches`:
  /// - no step-to-step edges → every step is its own single-step branch;
  /// - otherwise DFS from every step with no incoming step edge;
  /// - input-node edges are ignored; a cycle falls back to one branch in
  ///   `step_order`.
  pub fn branches(&self) -> Vec<Vec<NodeId>> {
    let steps: Vec<NodeId> = self
      .nodes
      .iter()
      .filter(|node| node.is_step())
      .map(|node| node.id)
      .collect();
    if steps.is_empty() {
      return Vec::new();
    }
    let ids: HashSet<NodeId> = steps.iter().copied().collect();
    let step_edges: Vec<(NodeId, NodeId)> = self
      .edges
      .iter()
      .filter(|edge| ids.contains(&edge.from) && ids.contains(&edge.to) && edge.from != edge.to)
      .map(|edge| (edge.from, edge.to))
      .collect();
    if step_edges.is_empty() {
      return steps.into_iter().map(|id| vec![id]).collect();
    }
    let mut adjacency: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    let mut targets: HashSet<NodeId> = HashSet::new();
    for (from, to) in &step_edges {
      adjacency.entry(*from).or_default().push(*to);
      targets.insert(*to);
    }
    let roots: Vec<NodeId> = steps
      .iter()
      .copied()
      .filter(|id| !targets.contains(id))
      .collect();
    if roots.is_empty() {
      return vec![self.step_order()];
    }
    fn dfs(
      current: NodeId,
      path: &mut Vec<NodeId>,
      on_path: &mut HashSet<NodeId>,
      adjacency: &HashMap<NodeId, Vec<NodeId>>,
      branches: &mut Vec<Vec<NodeId>>,
      cycle: &mut bool,
    ) {
      if *cycle {
        return;
      }
      if !on_path.insert(current) {
        *cycle = true;
        return;
      }
      path.push(current);
      match adjacency.get(&current) {
        Some(nexts) if !nexts.is_empty() => {
          for next in nexts {
            dfs(*next, path, on_path, adjacency, branches, cycle);
          }
        }
        _ => branches.push(path.clone()),
      }
      path.pop();
      on_path.remove(&current);
    }
    let mut branches = Vec::new();
    let mut cycle = false;
    for root in roots {
      let mut path = Vec::new();
      let mut on_path = HashSet::new();
      dfs(
        root,
        &mut path,
        &mut on_path,
        &adjacency,
        &mut branches,
        &mut cycle,
      );
    }
    if cycle || branches.is_empty() {
      return vec![self.step_order()];
    }
    branches
  }

  fn step_command_for(
    &self,
    node: &FlowNode,
    index: usize,
    vars: &BTreeMap<String, String>,
  ) -> Option<StepCommand> {
    let spec = commands::find_command(node.command_name())?;
    let mut merged = spec.default_params();
    if node.kind == NodeKind::Filter {
      merged.insert(
        "expression".to_string(),
        resolve_placeholders(&node.expression, vars),
      );
    } else {
      for (name, value) in &node.params {
        merged.insert(name.clone(), resolve_placeholders(value, vars));
      }
    }
    let missing_required = spec.missing_required(&merged);
    let command = PipelineCommand {
      name: spec.name.clone(),
      id: Some(format!("step-{}-{}", index + 1, spec.name)),
      parameters: serialize_command_params(spec, &merged),
    };
    Some(StepCommand {
      node_id: node.id,
      command_id: spec.id.clone(),
      missing_required,
      command,
    })
  }

  /// Serialize steps after resolving `{{variable}}` placeholders in parameter
  /// values and filter expressions. Unknown placeholders stay verbatim.
  pub fn step_commands_with_vars(&self, vars: &BTreeMap<String, String>) -> Vec<StepCommand> {
    let mut out = Vec::new();
    for (index, id) in self.step_order().into_iter().enumerate() {
      let Some(node) = self.node_by_id(id) else {
        continue;
      };
      if let Some(step) = self.step_command_for(node, index, vars) {
        out.push(step);
      }
    }
    out
  }

  /// Per-branch serialized commands, in `branches()` order.
  pub fn branch_commands_with_vars(
    &self,
    vars: &BTreeMap<String, String>,
  ) -> Vec<Vec<StepCommand>> {
    self
      .branches()
      .into_iter()
      .map(|ids| {
        ids
          .into_iter()
          .enumerate()
          .filter_map(|(index, id)| {
            self
              .node_by_id(id)
              .and_then(|node| self.step_command_for(node, index, vars))
          })
          .collect()
      })
      .collect()
  }

  /// Distinct variable references in pipeline order:
  /// `(name, node_id, command_id, parameter_name)`.
  pub fn variable_refs(&self) -> Vec<(String, NodeId, String, String)> {
    let mut refs: Vec<(String, NodeId, String, String)> = Vec::new();
    for id in self.step_order() {
      let Some(node) = self.node_by_id(id) else {
        continue;
      };
      let mut values: Vec<(String, String)> = Vec::new();
      if node.kind == NodeKind::Filter {
        values.push(("expression".to_string(), node.expression.clone()));
      } else {
        for (name, value) in &node.params {
          values.push((name.clone(), value.clone()));
        }
      }
      for (param, value) in values {
        for name in extract_placeholders(&value) {
          if !refs.iter().any(|(existing, _, _, _)| *existing == name) {
            refs.push((name, id, node.command_name().to_string(), param.clone()));
          }
        }
      }
    }
    refs
  }

  /// Serializable graph snapshot used by pipeline versions (and future session
  /// persistence). View/transient state is intentionally omitted.
  pub fn graph_json(&self) -> serde_json::Value {
    let nodes: Vec<serde_json::Value> = self
      .nodes
      .iter()
      .map(|node| {
        let kind = match node.kind {
          NodeKind::Input => "input",
          NodeKind::Filter => "filter",
          NodeKind::Command => "command",
        };
        let params: serde_json::Map<String, serde_json::Value> = node
          .params
          .iter()
          .map(|(key, value)| (key.clone(), serde_json::Value::String(value.clone())))
          .collect();
        serde_json::json!({
          "id": node.id,
          "kind": kind,
          "pos": [node.pos.0, node.pos.1],
          "expression": node.expression,
          "commandId": node.command_id,
          "label": node.label,
          "params": params,
        })
      })
      .collect();
    let edges: Vec<serde_json::Value> = self
      .edges
      .iter()
      .map(|edge| serde_json::json!({ "from": edge.from, "to": edge.to }))
      .collect();
    serde_json::json!({
      "version": 1,
      "nextId": self.next_id,
      "nodes": nodes,
      "edges": edges,
    })
  }

  /// Restore nodes/edges from `graph_json`, resetting transient interaction
  /// state (selection, undo/redo, clipboard, cut animation, palette, panel).
  pub fn load_graph_json(&mut self, value: &serde_json::Value) -> Result<(), String> {
    let raw_nodes = value
      .get("nodes")
      .and_then(|nodes| nodes.as_array())
      .ok_or_else(|| "missing nodes".to_string())?;
    if raw_nodes.is_empty() {
      return Err("empty graph".to_string());
    }
    let mut nodes = Vec::with_capacity(raw_nodes.len());
    let mut seen_ids = HashSet::new();
    let mut max_id: NodeId = 0;
    for raw in raw_nodes {
      let id = raw
        .get("id")
        .and_then(|id| id.as_u64())
        .ok_or_else(|| "node id must be a positive integer".to_string())? as NodeId;
      if id == 0 || !seen_ids.insert(id) {
        return Err(format!("invalid or duplicate node id {}", id));
      }
      max_id = max_id.max(id);
      let kind = match raw.get("kind").and_then(|kind| kind.as_str()) {
        Some("input") => NodeKind::Input,
        Some("filter") => NodeKind::Filter,
        Some("command") => NodeKind::Command,
        _ => return Err(format!("unknown node kind for node {}", id)),
      };
      let pos_array = raw
        .get("pos")
        .and_then(|pos| pos.as_array())
        .filter(|pos| pos.len() == 2)
        .ok_or_else(|| format!("node {} is missing a [x, y] position", id))?;
      let x = pos_array[0]
        .as_f64()
        .ok_or_else(|| format!("node {} has an invalid x", id))? as f32;
      let y = pos_array[1]
        .as_f64()
        .ok_or_else(|| format!("node {} has an invalid y", id))? as f32;
      let expression = raw
        .get("expression")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();
      let command_id = raw
        .get("commandId")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();
      if kind == NodeKind::Command && !commands::all_commands().iter().any(|c| c.id == command_id) {
        return Err(format!("unknown command '{}'", command_id));
      }
      let mut params = BTreeMap::new();
      if let Some(map) = raw.get("params").and_then(|params| params.as_object()) {
        for (key, value) in map {
          if let Some(text) = value.as_str() {
            if !text.is_empty() {
              params.insert(key.clone(), text.to_string());
            }
          }
        }
      }
      let label = raw
        .get("label")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();
      nodes.push(FlowNode {
        id,
        kind,
        pos: (x, y),
        expression,
        command_id,
        label,
        params,
      });
    }
    let mut edges = Vec::new();
    if let Some(raw_edges) = value.get("edges").and_then(|edges| edges.as_array()) {
      for raw in raw_edges {
        let from = raw
          .get("from")
          .and_then(|v| v.as_u64())
          .map(|v| v as NodeId);
        let to = raw.get("to").and_then(|v| v.as_u64()).map(|v| v as NodeId);
        if let (Some(from), Some(to)) = (from, to) {
          if from != to && seen_ids.contains(&from) && seen_ids.contains(&to) {
            edges.push(FlowEdge { from, to });
          }
        }
      }
    }
    let next_id = value
      .get("nextId")
      .and_then(|value| value.as_u64())
      .map(|value| value as NodeId)
      .unwrap_or(0)
      .max(max_id + 1)
      .max(2);
    self.nodes = nodes;
    self.edges = edges;
    self.next_id = next_id;
    self.selected.clear();
    self.hovered = None;
    self.gesture = Gesture::Idle;
    self.pending_edges.clear();
    self.pending_nodes.clear();
    self.pending_seams.clear();
    self.cut_started = None;
    self.cut_closing = None;
    self.cut_anim = None;
    self.undo_stack.clear();
    self.redo_stack.clear();
    self.clipboard = None;
    self.edit_group = None;
    self.palette_open = false;
    self.palette_query.clear();
    self.palette_selected = 0;
    self.panel_node = None;
    self.panel_draft = None;
    self.notice = None;
    self.touch();
    Ok(())
  }

  pub fn select_only(&mut self, id: NodeId) {
    self.selected.clear();
    if self.is_step(id) {
      self.selected.insert(id);
    }
  }

  /// Number of selected step nodes (marquee / shift-click selections).
  pub fn selected_count(&self) -> usize {
    self.selected.len()
  }

  /// Select a node and bring it near the top-left of the viewport (command
  /// palette "current pipeline" entries focus their step).
  pub fn focus_node(&mut self, id: NodeId) {
    self.select_only(id);
    if let Some(index) = self.node_index(id) {
      let pos = self.nodes[index].pos;
      let zoom = self.view_zoom.max(0.01);
      self.view_pan = (240.0 - pos.0 * zoom, 170.0 - pos.1 * zoom);
      self.touch();
    }
  }

  /// Filter nodes in execution order (simple mode uses the same pipeline as canvas).
  #[allow(dead_code)]
  pub fn filter_nodes(&self) -> Vec<(NodeId, String)> {
    self.pipeline_expressions()
  }

  pub fn set_filter_expression(&mut self, id: NodeId, value: String) {
    let Some(index) = self.node_index(id) else {
      return;
    };
    if self.nodes[index].kind != NodeKind::Filter || self.nodes[index].expression == value {
      return;
    }
    let old = std::mem::replace(&mut self.nodes[index].expression, value);
    let now = Instant::now();
    self.record_expression_undo(id, old, now);
    self.touch();
  }

  #[allow(dead_code)]
  pub fn remove_filter_node(&mut self, id: NodeId) {
    if self.cut_anim.is_some() || !self.is_filter(id) {
      return;
    }
    self.record_undo();
    self.nodes.retain(|n| n.id != id);
    self.edges.retain(|e| e.from != id && e.to != id);
    self.selected.remove(&id);
    self.touch();
  }

  /// Simple mode keeps one linear chain input → filter → filter; rebuild those
  /// edges while keeping node positions and expressions.
  pub fn ensure_simple_chain(&mut self) {
    if self.cut_anim.is_some() {
      return;
    }
    let input_id = self
      .nodes
      .iter()
      .find(|n| n.kind == NodeKind::Input)
      .map(|n| n.id);
    let order: Vec<NodeId> = self
      .step_order()
      .into_iter()
      .filter(|id| {
        self
          .nodes
          .iter()
          .any(|node| node.id == *id && node.is_step())
      })
      .collect();
    let relevant = |id: NodeId| input_id == Some(id) || order.contains(&id);
    self.edges.retain(|e| !(relevant(e.from) && relevant(e.to)));
    let mut prev = input_id;
    for id in order {
      if let Some(from) = prev {
        if from != id {
          self.edges.push(FlowEdge { from, to: id });
        }
      }
      prev = Some(id);
    }
    self.touch();
  }

  pub fn add_simple_filter(&mut self) {
    self.add_filter_node();
    self.ensure_simple_chain();
  }

  #[allow(dead_code)]
  pub fn remove_simple_filter(&mut self, id: NodeId) {
    self.remove_simple_step(id);
  }

  /// Step node ids in simple-mode execution order (filters and catalog
  /// commands share the same linear chain).
  pub fn simple_steps(&self) -> Vec<NodeId> {
    self
      .step_order()
      .into_iter()
      .filter(|id| {
        self
          .nodes
          .iter()
          .any(|node| node.id == *id && node.is_step())
      })
      .collect()
  }

  /// Add a configured catalog command to the simple-mode chain (column header
  /// quick actions). Does not open the canvas parameter panel.
  pub fn add_simple_command(
    &mut self,
    command_id: &str,
    params: &[(&str, String)],
    label: &str,
  ) -> Option<NodeId> {
    if self.cut_anim.is_some() {
      return None;
    }
    let spec = commands::find_command(command_id)?;
    if !command_runnable(spec) {
      return None;
    }
    self.record_undo();
    let pos = self.next_step_position();
    let id = self.next_id;
    self.next_id += 1;
    let mut node = FlowNode::command(id, pos, spec);
    node.label = label.to_string();
    for (name, value) in params {
      node.params.insert((*name).to_string(), value.clone());
    }
    self.nodes.push(node);
    self.selected.clear();
    self.touch();
    self.ensure_simple_chain();
    Some(id)
  }

  /// Remove any simple-mode step (filter or command) and reconnect the chain.
  pub fn remove_simple_step(&mut self, id: NodeId) {
    if self.cut_anim.is_some() {
      return;
    }
    let Some(node) = self.nodes.iter().find(|node| node.id == id) else {
      return;
    };
    if !node.is_step() {
      return;
    }
    self.record_undo();
    self.nodes.retain(|n| n.id != id);
    self.edges.retain(|e| e.from != id && e.to != id);
    self.selected.remove(&id);
    self.panel_node = None;
    self.panel_draft = None;
    self.touch();
    self.ensure_simple_chain();
  }

  /// Update a command parameter; grouped with the same 1.2s undo window as
  /// expression edits.
  pub fn set_command_param(&mut self, id: NodeId, name: &str, value: String) {
    let Some(index) = self.node_index(id) else {
      return;
    };
    if self.nodes[index].kind != NodeKind::Command {
      return;
    }
    let old = self.nodes[index]
      .params
      .get(name)
      .cloned()
      .unwrap_or_default();
    if old == value {
      return;
    }
    let now = Instant::now();
    let new_group = match self.edit_group {
      Some((gid, when)) => gid != id || now.duration_since(when) > Duration::from_millis(1200),
      None => true,
    };
    self.edit_group = Some((id, now));
    if new_group {
      let mut snap = self.snapshot();
      if let Some(node) = snap.nodes.iter_mut().find(|n| n.id == id) {
        if old.is_empty() {
          node.params.remove(name);
        } else {
          node.params.insert(name.to_string(), old);
        }
      }
      self.record_snapshot_undo(snap);
    }
    if value.is_empty() {
      self.nodes[index].params.remove(name);
    } else {
      self.nodes[index].params.insert(name.to_string(), value);
    }
    self.touch();
  }

  fn record_expression_undo(&mut self, id: NodeId, old_expression: String, now: Instant) {
    let new_group = match self.edit_group {
      Some((gid, when)) => gid != id || now.duration_since(when) > Duration::from_millis(1200),
      None => true,
    };
    self.edit_group = Some((id, now));
    if !new_group {
      return;
    }
    if let Some(index) = self.node_index(id) {
      let mut snap = self.snapshot();
      if let Some(node) = snap.nodes.get_mut(index) {
        node.expression = old_expression;
      }
      self.record_snapshot_undo(snap);
    }
  }

  fn advance_animations(&mut self, now: Instant) -> bool {
    let mut changed = false;
    if let Some(closing) = &self.cut_closing {
      if now.duration_since(closing.started).as_secs_f32() * 1000.0 >= CLOSE_MS {
        self.cut_closing = None;
      }
    }
    let mut clear_anim = false;
    if let Some(anim) = &mut self.cut_anim {
      let elapsed = now.duration_since(anim.started).as_secs_f32() * 1000.0;
      if elapsed >= EDGE_FADE_MS && !anim.edges_removed {
        let hit_edges = anim.hit_edges.clone();
        self.edges.retain(|e| !hit_edges.contains(e));
        anim.edges_removed = true;
        changed = true;
      }
      if elapsed >= NODE_FALL_MS && !anim.nodes_removed {
        let hit_nodes = anim.hit_nodes.clone();
        self.nodes.retain(|n| !hit_nodes.contains(&n.id));
        self
          .edges
          .retain(|e| !hit_nodes.contains(&e.from) && !hit_nodes.contains(&e.to));
        for id in &hit_nodes {
          self.selected.remove(id);
        }
        anim.nodes_removed = true;
        clear_anim = true;
        changed = true;
      }
    }
    if clear_anim {
      self.cut_anim = None;
    }
    if let Some((_, at)) = &self.notice {
      if now.duration_since(*at) > Duration::from_millis(2200) {
        self.notice = None;
      }
    }
    if changed {
      self.touch();
    }
    changed
  }

  fn compute_falling(&self, now: Instant) -> Vec<FallingHalf> {
    let mut out = Vec::new();
    let Some(anim) = &self.cut_anim else {
      return out;
    };
    let elapsed = now.duration_since(anim.started).as_secs_f32() * 1000.0;
    let (progress, opacity) = fall_state(elapsed);
    if opacity <= 0.0 {
      return out;
    }
    for part in &anim.parts {
      let Some(snapshot) = anim.snapshots.get(&part.node_id) else {
        continue;
      };
      let Some(node) = self.node_by_id(part.node_id) else {
        continue;
      };
      if let Some(half) = render_falling_half(
        snapshot,
        &part.polygon,
        node.pos,
        part.fall_dx * progress,
        part.fall_dy * progress,
        part.fall_rotation * progress,
        opacity,
        self.view_zoom,
        self.view_pan,
      ) {
        out.push(half);
      }
    }
    out
  }

  fn cut_hits(&self, a: (f32, f32), b: (f32, f32)) -> (Vec<usize>, Vec<NodeId>) {
    let mut hit_edges = Vec::new();
    let mut edge_targets: HashSet<NodeId> = HashSet::new();
    for (i, edge) in self.edges.iter().enumerate() {
      let (Some(pa), Some(pb)) = (self.node_by_id(edge.from), self.node_by_id(edge.to)) else {
        continue;
      };
      let (es, et) = straight_edge_endpoints(pa, pb);
      let near = point_to_line_distance(a, es, et) < CUT_EDGE_PROXIMITY
        || point_to_line_distance(b, es, et) < CUT_EDGE_PROXIMITY;
      if near || segs_intersect(a, b, es, et) {
        hit_edges.push(i);
        edge_targets.insert(edge.to);
      }
    }
    let mut hit_nodes = Vec::new();
    for node in &self.nodes {
      if node.kind == NodeKind::Input || self.node_is_falling(node.id) {
        continue;
      }
      if edge_targets.contains(&node.id) {
        continue;
      }
      let (w, h) = node.size();
      if seg_rect(a, b, (node.pos.0, node.pos.1, w, h)) {
        hit_nodes.push(node.id);
      }
    }
    (hit_edges, hit_nodes)
  }

  fn update_cut_hits(&mut self, a: (f32, f32), b: (f32, f32)) {
    let (edges, nodes) = self.cut_hits(a, b);
    self.pending_edges = edges;
    self.pending_nodes = nodes;
    self.pending_seams.clear();
    for &id in &self.pending_nodes {
      if let Some(node) = self.node_by_id(id) {
        let (w, h) = node.size();
        let la = (a.0 - node.pos.0, a.1 - node.pos.1);
        let lb = (b.0 - node.pos.0, b.1 - node.pos.1);
        if let Some(seam) = cut_intersection_points(la, lb, w, h) {
          self.pending_seams.insert(id, seam);
        }
      }
    }
  }

  fn clear_cut_pending(&mut self) {
    self.pending_edges.clear();
    self.pending_nodes.clear();
    self.pending_seams.clear();
  }

  fn finish_cut(&mut self, a: (f32, f32), b: (f32, f32), theme: &Theme, now: Instant) {
    self.clear_cut_pending();
    self.cut_started = None;
    self.cut_closing = Some(ClosingCut {
      start: a,
      end: b,
      started: now,
    });
    if dist(a, b) < 6.0 {
      return;
    }
    let (hit_edge_idx, hit_nodes) = self.cut_hits(a, b);
    if hit_edge_idx.is_empty() && hit_nodes.is_empty() {
      return;
    }
    // Node snapshots/polygons are built before deletion; Input is never cut.
    let hit_edges: Vec<FlowEdge> = hit_edge_idx
      .iter()
      .filter_map(|&i| self.edges.get(i).copied())
      .collect();
    let fall = calculate_fall_vector(a, b);
    let mut parts = Vec::new();
    let mut snapshots = HashMap::new();
    let mut actual_nodes = Vec::new();
    for &id in &hit_nodes {
      let Some(node) = self.node_by_id(id) else {
        continue;
      };
      let (w, h) = node.size();
      let la = (a.0 - node.pos.0, a.1 - node.pos.1);
      let lb = (b.0 - node.pos.0, b.1 - node.pos.1);
      let Some((p1, p2)) = cut_intersection_points(la, lb, w, h) else {
        continue;
      };
      let (poly_a, poly_b) = generate_cut_polygons(p1, p2, w, h);
      let ordinal = self.step_ordinal(id);
      let title = node.command_name().to_string();
      let body = if node.kind == NodeKind::Filter {
        node.expression.clone()
      } else {
        command_summary(node, false)
      };
      if let Some(snap) = snapshot_step_card(theme, ordinal, &title, &body, w, h) {
        snapshots.insert(id, snap);
      }
      for (idx, polygon) in [poly_a, poly_b].into_iter().enumerate() {
        if polygon.len() >= 3 {
          let (dx, dy, rotation) = if idx == 0 {
            (fall.dx, fall.dy, fall.rotation)
          } else {
            (-fall.dx * 0.6, fall.dy * 1.2, -fall.rotation)
          };
          parts.push(CutPart {
            node_id: id,
            polygon,
            fall_dx: dx,
            fall_dy: dy,
            fall_rotation: rotation,
          });
        }
      }
      actual_nodes.push(id);
    }
    if actual_nodes.is_empty() && hit_edges.is_empty() {
      return;
    }
    self.record_undo();
    self.cut_anim = Some(CutAnim {
      started: now,
      hit_nodes: actual_nodes,
      hit_edges,
      parts,
      snapshots,
      edges_removed: false,
      nodes_removed: false,
    });
    self.touch();
  }

  fn cancel_gesture(&mut self) {
    self.gesture = Gesture::Idle;
    self.clear_cut_pending();
    self.cut_started = None;
    self.secondary_press_flow = None;
  }

  fn set_notice(&mut self, text: impl Into<String>, now: Instant) {
    self.notice = Some((text.into(), now));
  }

  /// Render the flow canvas and process one frame of canvas input.
  pub fn ui(
    &mut self,
    ui: &mut Ui<'_>,
    locale: Locale,
    file: Option<&FlowFileInfo>,
    locked: bool,
    external_text_focus: bool,
    bottom_inset: f32,
  ) -> bool {
    let now = Instant::now();
    self.bottom_inset = bottom_inset.max(0.0);
    let mut changed = self.advance_animations(now);
    let theme = ui.theme();
    let falling = self.compute_falling(now);

    let pointer = ui.input().pointer;
    let (primary_pressed, primary_down) = (ui.input().pressed, ui.input().down);
    let (right_pressed, right_down, right_released) = (
      ui.input().secondary,
      ui.input().secondary_down,
      ui.input().secondary_released,
    );
    let (pressed, down, secondary, secondary_down, secondary_released) = if self.swap_mouse_buttons
    {
      (
        right_pressed,
        right_down,
        primary_pressed,
        primary_down,
        false,
      )
    } else {
      (
        primary_pressed,
        primary_down,
        right_pressed,
        right_down,
        right_released,
      )
    };
    let scroll = ui.input().scroll;
    let scroll_notches = ui.input().scroll_notches;
    let shift = ui.input().shift;
    let command = ui.input().command;
    let shortcuts = ui.input().shortcuts.clone();
    let keys = ui.input().keys.clone();

    let mut canvas_rect = Rect::new(0.0, 0.0, 1.0, 1.0);
    let mut control_rects: Vec<Rect> = Vec::new();
    let mut editing_node: Option<NodeId> = None;
    let mut edit_change: Option<(NodeId, String)> = None;
    let mut run_submitted = false;
    let mut back_double_clicked = false;
    let mut requested_panel: Option<NodeId> = None;
    let mut duplicate_node: Option<NodeId> = None;
    let mut delete_node: Option<NodeId> = None;
    let mut rename_node_request: Option<NodeId> = None;
    let mut panel_close = false;
    let mut panel_commit = false;
    let mut panel_cancel = false;
    let mut panel_clear_editing = false;
    let mut param_edits: Vec<(NodeId, String, String)> = Vec::new();
    let mut panel_edit_request: Option<String> = None;
    let mut duckdb_edit_req: Option<(NodeId, String)> = None;
    let mut context_action: Option<ContextAction> = None;
    let mut column_action: Option<ColumnMenuAction> = None;
    let mut pending_column_menu: Option<(usize, f32, f32)> = None;
    let mut column_menu_rect: Option<Rect> = None;
    let mut start_column_rename: Option<usize> = None;
    let mut rename_commit: Option<(usize, String)> = None;
    let mut save_input_rename = false;

    ui.stack().fill().children(|ui| {
      let back = ui
        .canvas(Sizing::FILL, Sizing::FILL)
        .paint(|p| self.paint_back(p));
      canvas_rect = back.rect();
      back_double_clicked = back.double_clicked();
      self.canvas_size = (canvas_rect.w, canvas_rect.h);

      // Real CPUI controls, laid out in flow coordinates inside the view transform.
      ui.stack()
        .fill()
        .scale(self.view_zoom)
        .translate(self.view_pan.0, self.view_pan.1)
        .children(|ui| {
          for i in 0..self.nodes.len() {
            let id = self.nodes[i].id;
            if self.node_is_falling(id) {
              continue;
            }
            let kind = self.nodes[i].kind;
            let pos = self.nodes[i].pos;
            let (w, h) = self.nodes[i].size();
            let selected = self.selected.contains(&id);
            let hovered = self.hovered == Some(id);
            let border = if selected {
              theme.accent
            } else if hovered {
              theme.accent.alpha(0.45)
            } else {
              theme.border.mix(theme.background, 0.15)
            };
            let ring = if selected { 2.0 } else { 0.0 };
            let ring_color = theme.accent.alpha(0.22);
            let card_shadow = theme.foreground.alpha(if selected { 0.12 } else { 0.07 });
            let chip_bg = theme.muted.mix(theme.surface, 0.35);
            let chip_border = theme.border.alpha(0.65);
            let paper_bg = theme.surface;

            ui.stack()
              .absolute()
              .left(pos.0)
              .top(pos.1)
              .w(w)
              .h(h)
              .children(|ui| match kind {
                NodeKind::Input => {
                  // React `TableNode` (design 096): 500px card with the file
                  // name header, a numbered table preview (5 rows) and a
                  // filename / rows × cols footer (or pending rename warning).
                  let name = file
                    .map(|info| info.short_name())
                    .unwrap_or_else(|| t(locale, "no_file").to_string());
                  let headers: Vec<String> = file
                    .map(|info| {
                      info
                        .headers
                        .iter()
                        .enumerate()
                        .map(|(index, header)| {
                          self
                            .input_renames
                            .get(&index)
                            .cloned()
                            .unwrap_or_else(|| header.clone())
                        })
                        .collect()
                    })
                    .unwrap_or_default();
                  let duplicate_warning: Option<String> = if headers.len() > 1 {
                    let mut counts: Vec<(String, usize)> = Vec::new();
                    for header in &headers {
                      if let Some(entry) = counts.iter_mut().find(|(name, _)| name == header) {
                        entry.1 += 1;
                      } else {
                        counts.push((header.clone(), 1));
                      }
                    }
                    let duplicates: Vec<String> = counts
                      .into_iter()
                      .filter(|(_, count)| *count > 1)
                      .map(|(name, count)| format!("{name}({count})"))
                      .collect();
                    if duplicates.is_empty() {
                      None
                    } else {
                      Some(duplicates.join(", "))
                    }
                  } else {
                    None
                  };
                  let pending_renames = !self.input_renames.is_empty();
                  ui.column()
                    .w_fill()
                    .h_fill()
                    .rounded(NODE_R)
                    .bg(paper_bg)
                    .border(1.0, border)
                    .ring(ring, ring_color)
                    .shadow(6.0, 1.0, card_shadow)
                    .overflow_hidden()
                    .children(|ui| {
                      ui.row()
                        .w_fill()
                        .h(38.0)
                        .px(12.0)
                        .gap(8.0)
                        .items_center()
                        .children(|ui| {
                          ui.text(name.clone())
                            .w_fill()
                            .truncate()
                            .font_medium()
                            .text_size(12.5)
                            .text_color(theme.foreground);
                          ui.badge("CSV");
                        });
                      ui.container(Style::row().w_fill().h(1.0).bg(theme.border))
                        .children(|_| {});
                      if let Some(info) = file {
                        let shown_cols = headers.len().min(5);
                        let total_cols = headers.len().max(1);
                        let cell_w = if shown_cols > 0 {
                          (INPUT_NODE_W - 24.0 - 30.0 - 12.0) / shown_cols as f32
                        } else {
                          0.0
                        };
                        ui.row()
                          .w_fill()
                          .h(28.0)
                          .px(12.0)
                          .items_center()
                          .bg(theme.muted.alpha(0.55))
                          .children(|ui| {
                            ui.container(Style::row().w(30.0)).children(|ui| {
                              ui.text("#")
                                .mono()
                                .text_size(10.5)
                                .text_color(theme.muted_foreground);
                            });
                            for c in 0..shown_cols {
                              let editing = self
                                .input_rename_edit
                                .as_ref()
                                .is_some_and(|(col, _)| *col == c);
                              if editing {
                                let draft_len = self
                                  .input_rename_edit
                                  .as_ref()
                                  .map(|(_, draft)| draft.len())
                                  .unwrap_or(0);
                                let should_focus = self.input_rename_focus;
                                let mut edit_resp: Option<cpui::Response> = None;
                                ui.container(
                                  Style::row()
                                    .w((cell_w - 4.0).max(48.0))
                                    .h(24.0)
                                    .items_center(),
                                )
                                .children(|ui| {
                                  if let Some((_, draft)) = self.input_rename_edit.as_mut() {
                                    let placeholder = if locale == Locale::Zh {
                                      "查询表头以修改"
                                    } else {
                                      "Search the header to modify"
                                    };
                                    let resp = ui
                                      .text_input(draft)
                                      .placeholder(placeholder)
                                      .w_fill()
                                      .autofocus()
                                      .response();
                                    edit_resp = Some(resp);
                                  }
                                });
                                if let Some(resp) = edit_resp {
                                  if should_focus {
                                    ui.focus(&resp);
                                    ui.select_text(&resp, 0..draft_len);
                                    self.input_rename_focus = false;
                                  }
                                  control_rects.push(resp.rect());
                                  if resp.submitted() {
                                    if let Some((col, draft)) = self.input_rename_edit.take() {
                                      rename_commit = Some((col, draft));
                                    }
                                  } else if keys.contains(&Key::Escape) {
                                    self.input_rename_edit = None;
                                    self.input_rename_focus = false;
                                    changed = true;
                                  } else if !should_focus && resp.lost_focus() {
                                    if let Some((col, draft)) = self.input_rename_edit.take() {
                                      rename_commit = Some((col, draft));
                                    }
                                  }
                                }
                              } else {
                                let label = headers.get(c).cloned().unwrap_or_default();
                                let ((), resp) = ui
                                  .container(
                                    Style::row().w(cell_w).h(28.0).items_center().rounded(4.0),
                                  )
                                  .hover(|s| s.bg(theme.accent.alpha(0.08)))
                                  .children_with_response(|ui| {
                                    ui.text(label)
                                      .w_fill()
                                      .truncate()
                                      .font_medium()
                                      .text_size(11.5)
                                      .text_color(theme.muted_foreground);
                                  });
                                control_rects.push(resp.rect());
                                if !locked {
                                  if resp.double_clicked() {
                                    start_column_rename = Some(c);
                                  }
                                  if ui.input().secondary {
                                    if let Some((px, py)) = ui.input().pointer {
                                      let rect = resp.rect();
                                      if px >= rect.x
                                        && px <= rect.x + rect.w
                                        && py >= rect.y
                                        && py <= rect.y + rect.h
                                      {
                                        pending_column_menu =
                                          Some((c, px - canvas_rect.x, py - canvas_rect.y));
                                      }
                                    }
                                  }
                                }
                              }
                            }
                            if total_cols > shown_cols {
                              ui.spacer();
                              ui.text(format!("+{}", total_cols - shown_cols))
                                .mono()
                                .text_size(10.0)
                                .text_color(theme.muted_foreground);
                            }
                          });
                        ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.6)))
                          .children(|_| {});
                        let duplicate_h = if duplicate_warning.is_some() {
                          24.0
                        } else {
                          0.0
                        };
                        let data_area =
                          (INPUT_NODE_H - 38.0 - 1.0 - 28.0 - 1.0 - 1.0 - 30.0 - duplicate_h)
                            .max(40.0);
                        if info.preview_rows.is_empty() {
                          ui.row()
                            .w_fill()
                            .h(data_area)
                            .justify_center()
                            .items_center()
                            .children(|ui| {
                              ui.text(t(locale, "no_rows_preview"))
                                .text_size(11.5)
                                .text_color(theme.muted_foreground);
                            });
                        } else {
                          let row_count = info.preview_rows.len().min(5);
                          let sep_count = row_count.saturating_sub(1) as f32;
                          let row_h = ((data_area - sep_count) / row_count.max(1) as f32).max(18.0);
                          for (row_index, row) in info.preview_rows.iter().take(5).enumerate() {
                            if row_index > 0 {
                              ui.container(
                                Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.45)),
                              )
                              .children(|_| {});
                            }
                            ui.row()
                              .w_fill()
                              .h(row_h)
                              .px(12.0)
                              .items_center()
                              .children(|ui| {
                                ui.container(Style::row().w(30.0)).children(|ui| {
                                  ui.text(format!("{}", row_index + 1))
                                    .mono()
                                    .text_size(10.5)
                                    .text_color(theme.muted_foreground.alpha(0.8));
                                });
                                for c in 0..shown_cols {
                                  let cell = row.get(c).cloned().unwrap_or_default();
                                  let ((), cell_resp) = ui
                                    .container(Style::row().w(cell_w).h(row_h).items_center())
                                    .children_with_response(|ui| {
                                      ui.text(cell)
                                        .w_fill()
                                        .truncate()
                                        .text_size(11.5)
                                        .text_color(theme.foreground);
                                    });
                                  control_rects.push(cell_resp.rect());
                                  if !locked && ui.input().secondary {
                                    if let Some((px, py)) = ui.input().pointer {
                                      let rect = cell_resp.rect();
                                      if px >= rect.x
                                        && px <= rect.x + rect.w
                                        && py >= rect.y
                                        && py <= rect.y + rect.h
                                      {
                                        pending_column_menu =
                                          Some((c, px - canvas_rect.x, py - canvas_rect.y));
                                      }
                                    }
                                  }
                                }
                              });
                          }
                        }
                        if let Some(duplicates) = &duplicate_warning {
                          ui.container(
                            Style::row()
                              .w_fill()
                              .h(24.0)
                              .px(12.0)
                              .items_center()
                              .bg(theme.warning.alpha(0.10)),
                          )
                          .children(|ui| {
                            let text = if locale == Locale::Zh {
                              format!("重复列名：{duplicates}")
                            } else {
                              format!("Duplicate column: {duplicates}")
                            };
                            ui.text(text)
                              .w_fill()
                              .truncate()
                              .text_size(11.5)
                              .text_color(theme.warning);
                          });
                        }
                      } else {
                        ui.row()
                          .w_fill()
                          .h(145.0)
                          .justify_center()
                          .items_center()
                          .children(|ui| {
                            ui.text(t(locale, "no_file"))
                              .text_size(12.0)
                              .text_color(theme.muted_foreground);
                          });
                      }
                      ui.container(Style::row().w_fill().h(1.0).bg(theme.border))
                        .children(|_| {});
                      ui.row()
                        .w_fill()
                        .h(30.0)
                        .px(12.0)
                        .gap(8.0)
                        .items_center()
                        .children(|ui| {
                          if pending_renames && !locked {
                            ui.spacer();
                            ui.text(if locale == Locale::Zh {
                              "列名已修改"
                            } else {
                              "Columns changed"
                            })
                            .text_size(11.0)
                            .text_color(theme.warning);
                            let ((), btn) = ui
                              .container(
                                Style::row()
                                  .h(24.0)
                                  .px(8.0)
                                  .items_center()
                                  .rounded(6.0)
                                  .border(1.0, theme.warning.alpha(0.40))
                                  .bg(theme.warning.alpha(0.10)),
                              )
                              .hover(|s| s.bg(theme.warning.alpha(0.16)))
                              .children_with_response(|ui| {
                                ui.text(if locale == Locale::Zh {
                                  "保存为 rename 步骤"
                                } else {
                                  "Save as rename step"
                                })
                                .font_medium()
                                .text_size(11.0)
                                .text_color(theme.warning);
                              });
                            control_rects.push(btn.rect());
                            if btn.clicked() {
                              save_input_rename = true;
                            }
                          } else {
                            let footer = match file {
                              Some(info) if locale == Locale::Zh => format!(
                                "{} / {} 行 × {} 列",
                                info.short_name(),
                                info.rows,
                                info.cols
                              ),
                              Some(info) => format!(
                                "{} / {} rows × {} cols",
                                info.short_name(),
                                info.rows,
                                info.cols
                              ),
                              None => t(locale, "no_file").to_string(),
                            };
                            ui.text(footer)
                              .w_fill()
                              .truncate()
                              .mono()
                              .text_size(10.0)
                              .text_color(theme.muted_foreground);
                            if let Some(info) = file {
                              ui.text(format!("· {}", info.delimiter))
                                .mono()
                                .text_size(10.0)
                                .text_color(theme.muted_foreground);
                            }
                          }
                        });
                    });
                }
                NodeKind::Filter => {
                  let expression = &mut self.nodes[i].expression;
                  let old_expr = expression.clone();
                  let mut input_resp: Option<cpui::Response> = None;
                  let mut expression_edit_clicked = false;
                  ui.column()
                    .w_fill()
                    .h_fill()
                    .p(12)
                    .gap(5)
                    .rounded(NODE_R)
                    .bg(paper_bg)
                    .border(1.0, border)
                    .ring(ring, ring_color)
                    .shadow(6.0, 1.0, card_shadow)
                    .children(|ui| {
                      ui.text("filter")
                        .font_medium()
                        .text_size(12.5)
                        .text_color(theme.foreground);
                      ui.row().w_fill().gap(4).items_center().children(|ui| {
                        let highlights = crate::expression::highlight_ranges(expression, &theme);
                        let mut input = ui
                          .text_input(expression)
                          .placeholder(t(locale, "filter_placeholder"))
                          .w_fill()
                          .disabled(locked);
                        for (range, color) in highlights {
                          input = input.highlight(range, color);
                        }
                        input_resp = Some(input.response());
                        if ui.button("ƒx").small().ghost().disabled(locked).clicked() {
                          expression_edit_clicked = true;
                        }
                      });
                    });
                  if expression_edit_clicked {
                    self.expression_edit_request = Some(id);
                  }
                  if let Some(resp) = input_resp {
                    if resp.changed() && expression.clone() != old_expr {
                      edit_change = Some((id, old_expr));
                    }
                    if resp.submitted() {
                      run_submitted = true;
                    }
                    if resp.focused() {
                      editing_node = Some(id);
                    }
                    control_rects.push(resp.rect());
                  }
                }
                NodeKind::Command => {
                  let title = self.nodes[i].command_id.clone();
                  let display_title = self.nodes[i].display_title();
                  let rename_buffer = self
                    .node_rename
                    .as_ref()
                    .filter(|(node_id, _)| *node_id == id)
                    .map(|(_, buffer)| buffer.clone());
                  let zh = locale == Locale::Zh;
                  let missing = self.nodes[i].params.clone();
                  let spec = commands::find_command(&title);
                  let missing_required = spec
                    .map(|spec| spec.missing_required(&missing))
                    .unwrap_or_default();
                  let chips = spec
                    .map(|spec| command_chips(&self.nodes[i], spec))
                    .unwrap_or_default();
                  let card_border = match self.run_state {
                    RunVisualState::Running => theme.accent,
                    RunVisualState::Success => theme.success,
                    RunVisualState::Error => theme.danger,
                    RunVisualState::Idle => border,
                  };
                  ui.column()
                    .w_fill()
                    .h_fill()
                    .p(12)
                    .gap(4)
                    .rounded(NODE_R)
                    .bg(paper_bg)
                    .border(1.0, card_border)
                    .ring(ring, ring_color)
                    .shadow(6.0, 1.0, card_shadow)
                    .children(|ui| {
                      if let Some(mut buffer) = rename_buffer {
                        let input_resp = ui
                          .text_input(&mut buffer)
                          .w_fill()
                          .h(24.0)
                          .autofocus()
                          .response();
                        if input_resp.changed() {
                          self.node_rename = Some((id, buffer.clone()));
                        }
                        if input_resp.submitted() && !keys.contains(&Key::Escape) {
                          self.nodes[i].label = buffer.trim().to_string();
                          self.node_rename = None;
                          changed = true;
                        }
                      } else {
                        ui.text(display_title.clone())
                          .w_fill()
                          .truncate()
                          .font_medium()
                          .text_size(12.5)
                          .text_color(theme.foreground);
                      }
                      if !missing_required.is_empty() {
                        ui.text(format!(
                          "{}: {}",
                          t(locale, "step_missing_params"),
                          missing_required.join(", ")
                        ))
                        .text_size(11.0)
                        .text_color(theme.danger);
                      } else if !chips.is_empty() {
                        let mut visible: Vec<String> = chips
                          .iter()
                          .take(if chips.len() > 4 { 3 } else { 4 })
                          .map(|chip| clip_chars(chip, 17))
                          .collect();
                        if chips.len() > 4 {
                          visible.push(format!("+{}", chips.len() - 3));
                        }
                        ui.column().w_fill().gap(3.0).children(|ui| {
                          for row in visible.chunks(2) {
                            ui.row().w_fill().gap(3.0).items_center().children(|ui| {
                              for chip in row {
                                ui.container(
                                  Style::row()
                                    .h(18.0)
                                    .px(5.0)
                                    .items_center()
                                    .rounded(4.0)
                                    .bg(chip_bg)
                                    .border(1.0, chip_border),
                                )
                                .children(|ui| {
                                  ui.text(chip.clone())
                                    .text_size(10.5)
                                    .text_color(theme.muted_foreground);
                                });
                              }
                            });
                          }
                        });
                      }
                      let _ = zh;
                    });
                  if selected || hovered {
                    let ((), pop_resp) = ui
                      .container(
                        Style::row()
                          .absolute()
                          .right(0.0)
                          .top(-29.0)
                          .w(30.0)
                          .h(26.0)
                          .items_center()
                          .justify_center()
                          .rounded(6.0)
                          .bg(theme.surface)
                          .border(1.0, theme.border),
                      )
                      .hover(|s| s.bg(theme.accent.alpha(0.10)))
                      .children_with_response(|ui| {
                        ui.icon(IconName::Settings)
                          .size(14.0)
                          .text_color(theme.muted_foreground);
                      });
                    control_rects.push(pop_resp.rect());
                    if pop_resp.clicked() {
                      requested_panel = Some(id);
                    }
                    // Step node overflow menu (React PipelineStepNode `…`):
                    // duplicate / delete without leaving the canvas.
                    let ((), more_resp) = ui
                      .container(
                        Style::row()
                          .absolute()
                          .right(34.0)
                          .top(-29.0)
                          .w(30.0)
                          .h(26.0)
                          .items_center()
                          .justify_center()
                          .rounded(6.0)
                          .bg(theme.surface)
                          .border(1.0, theme.border),
                      )
                      .hover(|s| s.bg(theme.accent.alpha(0.10)))
                      .children_with_response(|ui| {
                        ui.icon(IconName::More)
                          .size(14.0)
                          .text_color(theme.muted_foreground);
                      });
                    control_rects.push(more_resp.rect());
                    ui.dropdown_menu(&more_resp).children(|ui| {
                      if ui.menu_item(t(locale, "node_duplicate")).clicked() {
                        duplicate_node = Some(id);
                      }
                      ui.menu_separator();
                      if ui.menu_item(t(locale, "node_delete")).clicked() {
                        delete_node = Some(id);
                      }
                    });
                    // Rename action (React PipelineStepNode pencil button).
                    let ((), rename_resp) = ui
                      .container(
                        Style::row()
                          .absolute()
                          .right(68.0)
                          .top(-29.0)
                          .w(30.0)
                          .h(26.0)
                          .items_center()
                          .justify_center()
                          .rounded(6.0)
                          .bg(theme.surface)
                          .border(1.0, theme.border),
                      )
                      .hover(|s| s.bg(theme.accent.alpha(0.10)))
                      .children_with_response(|ui| {
                        ui.icon(IconName::Edit)
                          .size(14.0)
                          .text_color(theme.muted_foreground);
                      });
                    control_rects.push(rename_resp.rect());
                    ui.tooltip(&rename_resp, t(locale, "node_rename"));
                    if rename_resp.clicked() {
                      rename_node_request = Some(id);
                    }
                  }
                }
              });
          }
        });

      if let Some((col, x, y)) = pending_column_menu.take() {
        self.column_menu = Some(ColumnMenu { col, x, y });
        self.context_menu = None;
        self.input_rename_edit = None;
        self.input_rename_focus = false;
        changed = true;
      }

      // Falling card halves (real bitmap snapshots, text included).
      if !falling.is_empty() {
        ui.stack().fill().children(|ui| {
          for half in &falling {
            ui.stack()
              .absolute()
              .left(half.x)
              .top(half.y)
              .w(half.w)
              .h(half.h)
              .children(|ui| {
                ui.image(&half.bitmap).w(half.w).h(half.h);
              });
          }
        });
      }

      // Overlay canvas: pointer-transparent previews/highlights/blade/help.
      let ptr_local = pointer.map(|p| (p.0 - canvas_rect.x, p.1 - canvas_rect.y));
      ui.canvas(Sizing::FILL, Sizing::FILL)
        .pointer_events_none()
        .paint(|p| self.paint_front(p, locale, now, ptr_local));

      // Parameter popover anchored to the right of the selected command node,
      // matching the React CommandDialog + ParamSheet (design 080/081): 480px
      // surface, 40px header, command token box, one "Editing" parameter box,
      // a compact "Can add" list and a 52px required-progress footer.
      if !self.palette_open {
        if let Some(pid) = self.panel_node {
          if let Some((command_id, pos, node_w)) = self.node_by_id(pid).and_then(|n| {
            if n.kind != NodeKind::Command {
              return None;
            }
            Some((n.command_id.clone(), n.pos, n.size().0))
          }) {
            if self.panel_draft.is_none() {
              self.panel_draft = Some(
                self.node_by_id(pid)
                  .map(|node| node.params.clone())
                  .unwrap_or_default(),
              );
            }
            let mut params = self.panel_draft.clone().unwrap_or_default();
            if let Some(spec) = commands::find_command(&command_id) {
              let (nx, ny) = self.to_screen(pos);
              let panel_w = 480.0_f32.min((self.canvas_size.0 - 16.0).max(280.0));
              let panel_h = (self.canvas_size.1 - 16.0).clamp(260.0, 560.0);
              let gap = 12.0;
              // Popover drag state: track the pointer while the header is held.
              let pointer_global = ui.input().pointer;
              if let Some((start_pointer, start_offset)) = self.panel_drag {
                if ui.input().down {
                  if let Some(p) = pointer_global {
                    self.panel_offset = (
                      start_offset.0 + p.0 - start_pointer.0,
                      start_offset.1 + p.1 - start_pointer.1,
                    );
                  }
                } else {
                  self.panel_drag = None;
                }
              }
              let (off_x, off_y) = self.panel_offset;
              let mut left = nx + node_w * self.view_zoom + gap;
              if left + panel_w > self.canvas_size.0 - 8.0 {
                left = nx - panel_w - gap;
              }
              let left = (left + off_x).clamp(8.0, (self.canvas_size.0 - panel_w - 8.0).max(8.0));
              let top = (ny + off_y).clamp(8.0, (self.canvas_size.1 - 96.0).max(8.0));
              let header_h = 40.0;
              let footer_h = 52.0;
              let body_h = (panel_h - header_h - footer_h - 2.0).max(80.0);
              let zh = locale == Locale::Zh;
              let missing_sep = if zh { "、" } else { ", " };
              let paper = theme.background.mix(theme.surface, 0.6);
              let hairline = theme.border.alpha(0.7);
              let missing_required = spec.missing_required(&params);
              let required: Vec<&easycsv_core::commands::ParamSpec> = spec
                .parameters
                .iter()
                .filter(|param| param.required)
                .collect();
              let required_done = required.len().saturating_sub(missing_required.len());
              let editing_name = self
                .panel_editing
                .clone()
                .filter(|name| spec.parameters.iter().any(|param| &param.name == name))
                .or_else(|| {
                  spec
                    .parameters
                    .iter()
                    .find(|param| !param.is_flag())
                    .or_else(|| spec.parameters.first())
                    .map(|param| param.name.clone())
                });
              let editing_param = spec
                .parameters
                .iter()
                .find(|param| Some(&param.name) == editing_name.as_ref());
              let param_group = |param: &easycsv_core::commands::ParamSpec| -> u8 {
                if param.required {
                  0
                } else if param.is_flag()
                  || param.is_select()
                  || !param.default_value().is_empty()
                  || matches!(
                    param.name.as_str(),
                    "select"
                      | "selection"
                      | "columns"
                      | "columns2"
                      | "x"
                      | "y"
                      | "key"
                      | "keys"
                      | "sort"
                      | "pattern"
                      | "by"
                      | "groupby"
                  )
                {
                  1
                } else {
                  2
                }
              };
              let mut other_params: Vec<&easycsv_core::commands::ParamSpec> = spec
                .parameters
                .iter()
                .filter(|param| Some(&param.name) != editing_name.as_ref())
                .collect();
              other_params.sort_by_key(|param| param_group(param));
              // `(name, flag_or_name, value, is_flag)` for the token line.
              let mut tokens: Vec<(String, String, String, bool)> = Vec::new();
              for param in &spec.parameters {
                let raw = params
                  .get(&param.name)
                  .cloned()
                  .unwrap_or_else(|| param.default_value());
                if param.is_flag() {
                  if raw == "true" || raw == "1" {
                    tokens.push((
                      param.name.clone(),
                      format!("--{}", param.name),
                      String::new(),
                      true,
                    ));
                  }
                } else if !raw.trim().is_empty() {
                  let flag = if param.is_positional() {
                    param.name.clone()
                  } else {
                    format!("--{}", param.name)
                  };
                  tokens.push((param.name.clone(), flag, raw.trim().to_string(), false));
                }
              }
              let prefix = if spec.native == Some(true) {
                spec.name.clone()
              } else {
                format!("xan {}", spec.name)
              };
              let command_line_text = {
                let mut parts = vec![prefix.clone()];
                for (_, flag, value, is_flag) in &tokens {
                  if *is_flag {
                    parts.push(flag.clone());
                  } else if flag.starts_with("--") {
                    parts.push(flag.clone());
                    parts.push(quote_shell(value));
                  } else {
                    parts.push(quote_shell(value));
                  }
                }
                parts.join(" ")
              };
              let copied_since = ui.local(("panel-copied", pid), || None::<Instant>);
              let copied_now =
                copied_since.is_some_and(|at| at.elapsed().as_secs_f32() < 1.5);
              if let Some(at) = copied_since {
                let elapsed = at.elapsed().as_secs_f32();
                if elapsed < 1.5 {
                  ui.request_repaint_after(Duration::from_millis(
                    (((1.5 - elapsed) * 1000.0) as u64).max(16),
                  ));
                }
              }
              let param_description = |param: &easycsv_core::commands::ParamSpec| -> String {
                let text = if zh {
                  param
                    .description_cn
                    .clone()
                    .filter(|d| !d.is_empty())
                    .unwrap_or_else(|| param.description.clone())
                } else {
                  param.description.clone()
                };
                clip_chars(&one_line(&text), 46)
              };
              let flag_of = |param: &easycsv_core::commands::ParamSpec| -> String {
                if param.is_flag() || param.is_positional() {
                  param.name.clone()
                } else {
                  format!("--{}", param.name)
                }
              };

              ui.stack()
                .absolute()
                .left(left)
                .top(top)
                .w(panel_w)
                .children(|ui| {
                  ui.container(
                    Style::column()
                      .w_fill()
                      .h(panel_h)
                      .rounded(10.0)
                      // React dark popover is one step above the card (0.27 vs 0.235).
                      .bg(crate::theme::popover(&theme))
                      .border(1.0, theme.border)
                      .shadow(28.0, 12.0, theme.foreground.alpha(0.16)),
                  )
                  .overflow_hidden()
                  .children(|ui| {
                    // Header: title, command id (when it differs), close icon. Dragging
                    // the header moves the popover; the offset is anchored to
                    // the default position and clamped inside the canvas.
                    let ((), header_resp) = ui
                      .container(
                        Style::row()
                          .w_fill()
                          .h(header_h)
                          .pl(14.0)
                          .pr(8.0)
                          .gap(8.0)
                          .items_center(),
                      )
                      .hover(|s| s.bg(theme.foreground.alpha(0.03)))
                      .children_with_response(|ui| {
                        ui.text(spec.name.clone())
                          .font_medium()
                          .text_size(13.0)
                          .text_color(theme.foreground);
                        if spec.id != spec.name {
                          ui.text(spec.id.clone())
                            .mono()
                            .text_size(10.0)
                            .text_color(theme.muted_foreground);
                        }
                        ui.spacer();
                        if ui
                          .button(t(locale, "command_help"))
                          .icon(IconName::Help)
                          .ghost()
                          .small()
                          .icon_only()
                          .tooltip(t(locale, "command_help"))
                          .disabled(locked)
                          .clicked()
                        {
                          self.help_request = Some(command_id.clone());
                        }
                        let close_resp = ui
                          .button(t(locale, "header_close"))
                          .icon(IconName::Close)
                          .ghost()
                          .small()
                          .icon_only()
                          .tooltip(t(locale, "header_close"))
                          .disabled(locked)
                          .response();
                        control_rects.push(close_resp.rect());
                        if close_resp.clicked() {
                          panel_close = true;
                        }
                      });
                    control_rects.push(header_resp.rect());
                    if header_resp.hovered() || self.panel_drag.is_some() {
                      ui.set_cursor(if self.panel_drag.is_some() {
                        CursorIcon::Grabbing
                      } else {
                        CursorIcon::Grab
                      });
                    }
                    if header_resp.pressed() && self.panel_drag.is_none() {
                      if let Some(p) = pointer_global {
                        self.panel_drag = Some((p, self.panel_offset));
                      }
                    }
                    ui.container(Style::row().w_fill().h(1.0).bg(hairline))
                      .children(|_| {});

                    ui.scroll().w_fill().h(body_h).gap(0.0).children(|ui| {
                      ui.column().w_fill().p(18.0).gap(8.0).children(|ui| {
                        // Command line tokens: source of truth, click to edit.
                        ui.container(
                          Style::column()
                            .w_fill()
                            .p(10.0)
                            .rounded(9.0)
                            .border(1.0, theme.border)
                            .bg(paper),
                        )
                        .children(|ui| {
                          ui.flow().w_fill().gap(6.0).items_center().children(|ui| {
                            ui.text(prefix.clone())
                              .mono()
                              .text_size(11.5)
                              .text_color(theme.muted_foreground);
                            for (name, flag, value, is_flag) in &tokens {
                              let active = editing_name.as_deref() == Some(name.as_str());
                              ui.container(
                                Style::row()
                                  .h(24.0)
                                  .items_center()
                                  .rounded(6.0)
                                  .border(
                                    1.0,
                                    if active {
                                      theme.accent.alpha(0.55)
                                    } else {
                                      theme.border
                                    },
                                  )
                                  .bg(if active {
                                    theme.accent.alpha(0.10)
                                  } else {
                                    theme.surface
                                  }),
                              )
                              .children(|ui| {
                                let ((), body_resp) = ui
                                  .container(
                                    Style::row()
                                      .h(24.0)
                                      .pl(6.0)
                                      .pr(4.0)
                                      .gap(4.0)
                                      .items_center(),
                                  )
                                  .children_with_response(|ui| {
                                    ui.text(flag.clone())
                                      .mono()
                                      .text_size(11.5)
                                      .text_color(if active {
                                        theme.accent.alpha(0.70)
                                      } else {
                                        theme.muted_foreground
                                      });
                                    if !*is_flag {
                                      ui.container(
                                        Style::row().max_w(180.0).items_center(),
                                      )
                                      .children(|ui| {
                                        let text = value
                                          .split_whitespace()
                                          .collect::<Vec<_>>()
                                          .join(" ");
                                        ui.text(text)
                                          .mono()
                                          .text_size(11.5)
                                          .text_color(if active {
                                            theme.accent
                                          } else {
                                            theme.foreground
                                          })
                                          .truncate();
                                      });
                                    }
                                  });
                                let ((), remove_resp) = ui
                                  .container(
                                    Style::row().h(24.0).px(4.0).items_center(),
                                  )
                                  .hover(|s| s.bg(theme.muted.alpha(0.45)))
                                  .children_with_response(|ui| {
                                    ui.text("×")
                                      .text_size(11.0)
                                      .text_color(if active {
                                        theme.accent.alpha(0.60)
                                      } else {
                                        theme.muted_foreground.alpha(0.50)
                                      });
                                  });
                                ui.tooltip(
                                  &remove_resp,
                                  format!("{} {}", t(locale, "param_remove"), name),
                                );
                                if !locked && remove_resp.clicked() {
                                  params.insert(name.clone(), String::new());
                                  param_edits.push((pid, name.clone(), String::new()));
                                  if editing_name.as_deref() == Some(name.as_str()) {
                                    panel_clear_editing = true;
                                  }
                                } else if body_resp.clicked() {
                                  panel_edit_request = Some(name.clone());
                                }
                              });
                            }
                            let can_add = !other_params.is_empty();
                            let ((), add_resp) = ui
                              .container(
                                Style::row()
                                  .h(24.0)
                                  .px(8.0)
                                  .items_center()
                                  .rounded(6.0)
                                  .border(1.0, theme.border)
                                  .border_dashed(),
                              )
                              .hover(|s| {
                                if can_add {
                                  s.bg(theme.muted.alpha(0.35))
                                } else {
                                  s
                                }
                              })
                              .children_with_response(|ui| {
                                ui.text(format!("+ {}", t(locale, "param_add")))
                                  .mono()
                                  .text_size(11.0)
                                  .text_color(if can_add {
                                    theme.muted_foreground
                                  } else {
                                    theme.muted_foreground.alpha(0.40)
                                  });
                              });
                            if can_add && !locked && add_resp.clicked() {
                              if let Some(param) = other_params.first() {
                                if param.is_flag() {
                                  params.insert(param.name.clone(), "true".to_string());
                                  param_edits.push((
                                    pid,
                                    param.name.clone(),
                                    "true".to_string(),
                                  ));
                                } else {
                                  let default = param.default_value();
                                  if !default.is_empty() {
                                    params.insert(param.name.clone(), default.clone());
                                    param_edits.push((pid, param.name.clone(), default));
                                  }
                                }
                                panel_edit_request = Some(param.name.clone());
                              }
                            }
                          });
                        });

                        if spec.parameters.is_empty() {
                          ui.text(t(locale, "panel_no_params"))
                            .text_size(11.5)
                            .text_color(theme.muted_foreground);
                        }

                        if let Some(param) = editing_param {
                          ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                            ui.text(t(locale, "param_editing"))
                              .mono()
                              .text_size(10.5)
                              .text_color(theme.muted_foreground.alpha(0.75));
                            ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                              .children(|_| {});
                          });
                          let current = params
                            .get(&param.name)
                            .cloned()
                            .unwrap_or_else(|| param.default_value());
                          let description = param_description(param);
                          ui.container(
                            Style::column()
                              .w_fill()
                              .p(12.0)
                              .gap(7.0)
                              .rounded(10.0)
                              .border(1.0, theme.border)
                              .bg(paper),
                          )
                          .children(|ui| {
                            ui.row().w_fill().gap(7.0).items_center().children(|ui| {
                              ui.text(flag_of(param))
                                .mono()
                                .text_size(11.0)
                                .text_color(theme.foreground);
                              if !description.is_empty() && description != flag_of(param) {
                                ui.container(Style::row().w_fill().items_center()).children(|ui| {
                                  ui.text(description.clone())
                                    .text_size(12.0)
                                    .text_color(theme.muted_foreground)
                                    .truncate();
                                });
                              } else {
                                ui.spacer();
                              }
                              if param.is_flag() {
                                let on = current == "true" || current == "1";
                                let mut track = Style::row()
                                  .w(30.0)
                                  .h(17.0)
                                  .rounded(8.5)
                                  .border(1.0, if on { theme.accent } else { theme.border })
                                  .bg(if on { theme.accent } else { theme.muted })
                                  .px(2.0)
                                  .items_center();
                                track = if on {
                                  track.justify_end()
                                } else {
                                  track.justify_start()
                                };
                                let ((), sw) = ui.container(track).children_with_response(|ui| {
                                  ui.container(
                                    Style::row()
                                      .w(11.0)
                                      .h(11.0)
                                      .rounded(5.5)
                                      .bg(crate::theme::popover(&theme)),
                                  )
                                  .children(|_| {});
                                });
                                control_rects.push(sw.rect());
                                ui.tooltip(&sw, description.clone());
                                if !locked && sw.clicked() {
                                  let next = if on { "" } else { "true" }.to_string();
                                  params.insert(param.name.clone(), next.clone());
                                  param_edits.push((pid, param.name.clone(), next));
                                }
                              }
                              let ((), remove_resp) = ui
                                .container(Style::row().h(22.0).px(4.0).items_center())
                                .hover(|s| s.bg(theme.muted.alpha(0.45)))
                                .children_with_response(|ui| {
                                  ui.text(t(locale, "param_remove"))
                                    .text_size(11.0)
                                    .text_color(theme.muted_foreground);
                                });
                              if !locked && remove_resp.clicked() {
                                params.insert(param.name.clone(), String::new());
                                param_edits.push((pid, param.name.clone(), String::new()));
                                panel_clear_editing = true;
                              }
                            });

                            if param.is_select() {
                              let mut value = current;
                              let mut options: Vec<(String, String)> = Vec::new();
                              if !param.required {
                                options.push((String::new(), "—".to_string()));
                              }
                              if !value.is_empty() && !param.options.contains(&value) {
                                options.push((value.clone(), value.clone()));
                              }
                              for opt in &param.options {
                                options.push((opt.clone(), opt.clone()));
                              }
                              let resp = ui
                                .select(&mut value, &options)
                                .w_fill()
                                .disabled(locked)
                                .response();
                              control_rects.push(resp.rect());
                              if resp.focused() {
                                editing_node = Some(pid);
                              }
                              if resp.changed() {
                                params.insert(param.name.clone(), value.clone());
                                param_edits.push((pid, param.name.clone(), value.clone()));
                              }
                            } else {
                              let placeholder = description.clone();
                              let mut value = current;
                              if command_id == "duckdb" && param.name == "sql" {
                                let mut edit_clicked = false;
                                ui.row().w_fill().gap(4).items_center().children(|ui| {
                                  let resp = ui
                                    .text_input(&mut value)
                                    .placeholder(placeholder.clone())
                                    .w_fill()
                                    .disabled(locked)
                                    .response();
                                  control_rects.push(resp.rect());
                                  if resp.focused() {
                                    editing_node = Some(pid);
                                  }
                                  if resp.changed() {
                                    params.insert(param.name.clone(), value.clone());
                                    param_edits.push((pid, param.name.clone(), value.clone()));
                                  }
                                  if ui
                                    .button(t(locale, "duckdb_sql_edit"))
                                    .small()
                                    .outline()
                                    .disabled(locked)
                                    .clicked()
                                  {
                                    edit_clicked = true;
                                  }
                                });
                                if edit_clicked {
                                  duckdb_edit_req = Some((pid, param.name.clone()));
                                }
                              } else {
                                let resp = ui
                                  .text_input(&mut value)
                                  .placeholder(placeholder)
                                  .w_fill()
                                  .disabled(locked)
                                  .response();
                                control_rects.push(resp.rect());
                                if resp.focused() {
                                  editing_node = Some(pid);
                                }
                                if resp.changed() {
                                  params.insert(param.name.clone(), value.clone());
                                  param_edits.push((pid, param.name.clone(), value.clone()));
                                }
                              }
                            }
                          });
                        }

                        let missing_sep = if zh { "、" } else { ", " };
                        ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                          ui.text(t(locale, "param_more"))
                            .mono()
                            .text_size(10.5)
                            .text_color(theme.muted_foreground.alpha(0.70));
                          ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                            .children(|_| {});
                          if !missing_required.is_empty() {
                            ui.text(
                              t(locale, "param_missing").replace(
                                "{names}",
                                &missing_required.join(missing_sep),
                              ),
                            )
                            .text_size(10.5)
                            .text_color(theme.warning);
                          }
                        });
                        if other_params.is_empty() {
                          ui.container(Style::row().w_fill().py(10.0)).children(|ui| {
                            ui.text(t(locale, "param_all_added"))
                              .text_size(11.0)
                              .text_color(theme.muted_foreground.alpha(0.70));
                          });
                        } else {
                          ui.container(
                            Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.35)),
                          )
                          .children(|_| {});
                          ui.container(Style::column().w_fill()).children(|ui| {
                            for param in &other_params {
                              let desc = param_description(param);
                              let default_text = if !param.is_flag() {
                                let value = params
                                  .get(&param.name)
                                  .cloned()
                                  .unwrap_or_else(|| param.default_value());
                                if value.trim().is_empty() {
                                  String::new()
                                } else {
                                  format!(
                                    "{} {}",
                                    t(locale, "param_default"),
                                    clip_chars(value.trim(), 14)
                                  )
                                }
                              } else {
                                String::new()
                              };
                              let ((), row_resp) = ui
                                .container(Style::row().w_fill().h(38.0).gap(10.0).items_center())
                                .hover(|s| s.bg(theme.muted.alpha(0.35)))
                                .children_with_response(|ui| {
                                  ui.icon(IconName::Plus)
                                    .size(12.0)
                                    .text_color(theme.muted_foreground.alpha(0.60));
                                  ui.container(Style::row().w(104.0)).children(|ui| {
                                    ui.text(param.name.clone())
                                      .mono()
                                      .text_size(10.5)
                                      .text_color(theme.foreground)
                                      .truncate();
                                  });
                                  ui.container(Style::row().w_fill().items_center()).children(
                                    |ui| {
                                      if !desc.is_empty() && desc != param.name {
                                        ui.text(desc.clone())
                                          .text_size(12.0)
                                          .text_color(theme.muted_foreground)
                                          .truncate();
                                      }
                                    },
                                  );
                                  if param.required {
                                    ui.container(
                                      Style::row()
                                        .h(17.0)
                                        .px(5.0)
                                        .items_center()
                                        .rounded(3.0)
                                        .border(1.0, theme.accent.alpha(0.35))
                                        .bg(theme.accent.alpha(0.10)),
                                    )
                                    .children(|ui| {
                                      ui.text(t(locale, "param_required_badge"))
                                        .text_size(10.0)
                                        .text_color(theme.accent);
                                    });
                                  }
                                  if !default_text.is_empty() {
                                    ui.text(default_text.clone())
                                      .text_size(11.0)
                                      .text_color(theme.muted_foreground.alpha(0.60));
                                  }
                                });
                              if row_resp.clicked() {
                                panel_edit_request = Some(param.name.clone());
                              }
                              ui.container(
                                Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.35)),
                              )
                              .children(|_| {});
                            }
                          });
                        }
                      });
                    });

                    ui.container(Style::row().w_fill().h(1.0).bg(hairline))
                      .children(|_| {});
                    ui.row()
                      .w_fill()
                      .h(footer_h - 1.0)
                      .px(18.0)
                      .gap(10.0)
                      .items_center()
                      .children(|ui| {
                        let progress = if required.is_empty() {
                          t(locale, "param_no_required").to_string()
                        } else {
                          t(locale, "param_required_progress")
                            .replace("{done}", &required_done.to_string())
                            .replace("{total}", &required.len().to_string())
                        };
                        ui.text(progress)
                          .text_size(11.0)
                          .text_color(theme.muted_foreground);
                        if !missing_required.is_empty() {
                          ui.text(
                            t(locale, "param_missing").replace(
                              "{names}",
                              &missing_required.join(missing_sep),
                            ),
                          )
                          .text_size(11.0)
                          .text_color(theme.warning);
                        }
                        if spec.native != Some(true) {
                          ui.container(Style::row().w(1.0).h(12.0).bg(theme.border))
                            .children(|_| {});
                          let can_copy = missing_required.is_empty();
                          let copy_label = if copied_now {
                            t(locale, "param_copied")
                          } else {
                            t(locale, "param_copy")
                          };
                          let ((), copy_resp) = ui
                            .container(
                              Style::row()
                                .h(26.0)
                                .min_w(48.0)
                                .px(8.0)
                                .items_center()
                                .justify_center()
                                .rounded(6.0)
                                .bg(if copied_now {
                                  theme.accent.alpha(0.10)
                                } else {
                                  theme.accent.alpha(0.0)
                                }),
                            )
                            .hover(|s| {
                              if can_copy && !copied_now {
                                s.bg(theme.muted.alpha(0.35))
                              } else {
                                s
                              }
                            })
                            .children_with_response(|ui| {
                              ui.text(copy_label)
                                .text_size(11.0)
                                .text_color(if copied_now {
                                  theme.accent
                                } else if can_copy {
                                  theme.muted_foreground
                                } else {
                                  theme.muted_foreground.alpha(0.50)
                                });
                            });
                          if !can_copy {
                            ui.tooltip(&copy_resp, t(locale, "param_copy_disabled"));
                          } else if copy_resp.clicked() {
                            ui.copy_text(command_line_text.clone());
                            ui.local_mut(
                              ("panel-copied", pid),
                              || None::<Instant>,
                              |slot| {
                                *slot = Some(Instant::now());
                              },
                            );
                            ui.request_repaint_after(Duration::from_millis(1600));
                          }
                        }
                        ui.spacer();
                        if ui
                          .button(t(locale, "cancel"))
                          .small()
                          .ghost()
                          .disabled(locked)
                          .clicked()
                        {
                          panel_cancel = true;
                        }
                        if ui
                          .button(t(locale, "param_update"))
                          .small()
                          .primary()
                          .disabled(locked)
                          .clicked()
                        {
                          panel_commit = true;
                        }
                      });
                  });
                });
              control_rects.push(Rect::new(
                canvas_rect.x + left,
                canvas_rect.y + top,
                panel_w,
                panel_h,
              ));
              if panel_commit {
                for (name, value) in &params {
                  self.set_command_param(pid, name, value.clone());
                }
                self.panel_node = None;
                self.panel_editing = None;
                self.panel_draft = None;
                changed = true;
              } else if panel_close || panel_cancel {
                self.panel_node = None;
                self.panel_editing = None;
                self.panel_draft = None;
                changed = true;
              } else {
                self.panel_draft = Some(params);
              }
            }
          }
        }
      }

      // 2px run progress rail along the top edge (React canvas run progress
      // bar): accent while running with a sweeping highlight; success fades
      // out after 2.5s; failure persists.
      if self.run_state != self.rail_seen {
        self.rail_seen = self.run_state;
        self.rail_since = Some(Instant::now());
      }
      let now_instant = Instant::now();
      match self.run_state {
        RunVisualState::Running => {
          let elapsed = self
            .rail_since
            .map(|start| now_instant.duration_since(start).as_secs_f32())
            .unwrap_or(0.0);
          ui.container(
            Style::row()
              .absolute()
              .left(0.0)
              .right(0.0)
              .top(0.0)
              .h(2.0)
              .bg(theme.accent.alpha(0.75)),
          )
          .children(|ui| {
            let seg_w = 96.0_f32;
            let travel = canvas_rect.w + seg_w;
            let phase = (elapsed % 1.1) / 1.1;
            let x = phase * travel - seg_w;
            ui.container(
              Style::row()
                .absolute()
                .left(x)
                .top(0.0)
                .w(seg_w)
                .h(2.0)
                .bg(theme.background.alpha(0.55)),
            )
            .children(|_| {});
          });
          ui.request_repaint_after(Duration::from_millis(16));
        }
        RunVisualState::Success => {
          let elapsed = self
            .rail_since
            .map(|start| now_instant.duration_since(start).as_secs_f32())
            .unwrap_or(0.0);
          if elapsed < 2.5 {
            let alpha = 1.0 - elapsed / 2.5;
            ui.container(
              Style::row()
                .absolute()
                .left(0.0)
                .right(0.0)
                .top(0.0)
                .h(2.0)
                .bg(theme.success.alpha(alpha)),
            )
            .children(|_| {});
            ui.request_repaint_after(Duration::from_millis(16));
          }
        }
        RunVisualState::Error => {
          ui.container(
            Style::row()
              .absolute()
              .left(0.0)
              .right(0.0)
              .top(0.0)
              .h(2.0)
              .bg(theme.danger),
          )
          .children(|_| {});
        }
        RunVisualState::Idle => {}
      }

      // Right-click context menu (canvas or step node), drawn above all
      // overlays. Clicks inside its rect are excluded from canvas gestures.
      if let Some(menu) = self.context_menu.clone() {
        let (mx, my, mh) = context_menu_geometry(&menu, (canvas_rect.w, canvas_rect.h));
        ui.container(
          Style::column()
            .absolute()
            .left(mx)
            .top(my)
            .w(CONTEXT_MENU_W)
            .h(mh)
            .p(4.0)
            .gap(1.0)
            .rounded(8.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(18.0, 8.0, theme.foreground.alpha(0.18)),
        )
        .children(|ui| {
          if let Some(node_id) = menu.node {
            if context_menu_item(ui, &theme, t(locale, "node_rename"), None) {
              context_action = Some(ContextAction::Rename(node_id));
            }
            if context_menu_item(ui, &theme, t(locale, "node_duplicate"), None) {
              context_action = Some(ContextAction::Duplicate(node_id));
            }
            if context_menu_item(ui, &theme, t(locale, "node_delete"), None) {
              context_action = Some(ContextAction::Delete(node_id));
            }
          } else {
            if context_menu_item(ui, &theme, t(locale, "canvas_tidy"), None) {
              context_action = Some(ContextAction::Tidy);
            }
            if context_menu_item(ui, &theme, t(locale, "canvas_fit"), None) {
              context_action = Some(ContextAction::Fit);
            }
            if context_menu_item(ui, &theme, t(locale, "canvas_zoom_reset"), None) {
              context_action = Some(ContextAction::ResetZoom);
            }
            ui.container(
              Style::row()
                .w_fill()
                .h(1.0)
                .my(3.0)
                .bg(theme.border.alpha(0.6)),
            )
            .children(|_| {});
            if context_menu_item(ui, &theme, t(locale, "canvas_dots"), Some(self.show_dots)) {
              context_action = Some(ContextAction::ToggleDots);
            }
            if context_menu_item(
              ui,
              &theme,
              t(locale, "canvas_legend"),
              Some(self.show_legend),
            ) {
              context_action = Some(ContextAction::ToggleLegend);
            }
            if context_menu_item(
              ui,
              &theme,
              t(locale, "canvas_lock"),
              Some(self.canvas_locked),
            ) {
              context_action = Some(ContextAction::ToggleLock);
            }
            if context_menu_item(
              ui,
              &theme,
              t(locale, "canvas_swap_buttons"),
              Some(self.swap_mouse_buttons),
            ) {
              context_action = Some(ContextAction::ToggleSwap);
            }
          }
        });
      }

      // Input-node column quick-action menu (same 208px chrome as the simple
      // preview table's column menu).
      if let Some(menu) = self.column_menu.clone() {
        let interactive_h = (canvas_rect.h - self.bottom_inset).max(160.0);
        let (mx, my, mh) = column_menu_geometry(&menu, (canvas_rect.w, interactive_h));
        column_menu_rect = Some(Rect::new(
          canvas_rect.x + mx,
          canvas_rect.y + my,
          COLUMN_MENU_W,
          mh,
        ));
        let zh = locale == Locale::Zh;
        ui.container(
          Style::column()
            .absolute()
            .left(mx)
            .top(my)
            .w(COLUMN_MENU_W)
            .p(4.0)
            .gap(0.0)
            .rounded(8.0)
            .bg(theme.surface)
            .border(1.0, theme.border)
            .shadow(18.0, 8.0, theme.foreground.alpha(0.18)),
        )
        .children(|ui| {
          ui.container(Style::row().w_fill().h(24.0).px(8.0).items_center())
            .children(|ui| {
              ui.text(if zh { "快捷操作" } else { "Quick actions" })
                .font_medium()
                .text_size(11.0)
                .text_color(theme.muted_foreground);
            });
          if column_menu_item(ui, &theme, if zh { "筛选…" } else { "Filter…" }, false) {
            column_action = Some(ColumnMenuAction::Filter);
          }
          column_menu_sep(ui, &theme);
          if column_menu_item(
            ui,
            &theme,
            if zh { "重命名列" } else { "Rename column" },
            false,
          ) {
            column_action = Some(ColumnMenuAction::Rename);
          }
          column_menu_sep(ui, &theme);
          for (action, label) in [
            (
              ColumnMenuAction::Empty,
              if zh {
                "仅保留空值"
              } else {
                "Keep empty rows"
              },
            ),
            (
              ColumnMenuAction::NonEmpty,
              if zh {
                "排除空值"
              } else {
                "Exclude empty rows"
              },
            ),
            (
              ColumnMenuAction::Blank,
              if zh {
                "向下填充空值"
              } else {
                "Fill blanks down"
              },
            ),
          ] {
            if column_menu_item(ui, &theme, label, false) {
              column_action = Some(action);
            }
          }
          column_menu_sep(ui, &theme);
          if column_menu_item(
            ui,
            &theme,
            if zh {
              "按此列去重"
            } else {
              "Deduplicate by column"
            },
            false,
          ) {
            column_action = Some(ColumnMenuAction::Dedup);
          }
          column_menu_sep(ui, &theme);
          for (action, label) in [
            (
              ColumnMenuAction::CopyName,
              if zh {
                "复制列名"
              } else {
                "Copy column name"
              },
            ),
            (
              ColumnMenuAction::CopyColumn,
              if zh {
                "复制该列数据"
              } else {
                "Copy column values"
              },
            ),
          ] {
            if column_menu_item(ui, &theme, label, false) {
              column_action = Some(action);
            }
          }
          column_menu_sep(ui, &theme);
          if column_menu_item(
            ui,
            &theme,
            if zh { "删除此列" } else { "Delete column" },
            true,
          ) {
            column_action = Some(ColumnMenuAction::Drop);
          }
          if column_menu_item(
            ui,
            &theme,
            if zh {
              "仅保留此列"
            } else {
              "Keep only this column"
            },
            false,
          ) {
            column_action = Some(ColumnMenuAction::Keep);
          }
        });
        if column_action.is_none() {
          if keys.contains(&Key::Escape) {
            self.column_menu = None;
            changed = true;
          } else if ui.input().pressed {
            if let Some((px, py)) = ui.input().pointer {
              let inside = px >= canvas_rect.x + mx
                && px <= canvas_rect.x + mx + COLUMN_MENU_W
                && py >= canvas_rect.y + my
                && py <= canvas_rect.y + my + mh;
              if !inside {
                self.column_menu = None;
                changed = true;
              }
            }
          }
        }
      }
    });

    if let Some(menu) = self.context_menu.clone() {
      let (mx, my, mh) = context_menu_geometry(&menu, (canvas_rect.w, canvas_rect.h));
      control_rects.push(Rect::new(
        canvas_rect.x + mx,
        canvas_rect.y + my,
        CONTEXT_MENU_W,
        mh,
      ));
    }
    if let Some(rect) = column_menu_rect {
      control_rects.push(rect);
    }
    if let Some(action) = context_action {
      self.context_menu = None;
      match action {
        ContextAction::Tidy => {
          if self.tidy() {
            changed = true;
          }
        }
        ContextAction::Fit => {
          self.fit_view();
          changed = true;
        }
        ContextAction::ResetZoom => {
          self.reset_zoom();
          changed = true;
        }
        ContextAction::ToggleDots => {
          self.show_dots = !self.show_dots;
          changed = true;
        }
        ContextAction::ToggleLegend => {
          self.show_legend = !self.show_legend;
          changed = true;
        }
        ContextAction::ToggleLock => {
          self.canvas_locked = !self.canvas_locked;
          changed = true;
        }
        ContextAction::ToggleSwap => {
          self.swap_mouse_buttons = !self.swap_mouse_buttons;
          changed = true;
        }
        ContextAction::Rename(id) => {
          let current = self
            .node_by_id(id)
            .map(|node| node.display_title())
            .unwrap_or_default();
          self.node_rename = Some((id, current));
          changed = true;
        }
        ContextAction::Duplicate(id) => {
          self.duplicate_node(id);
          changed = true;
        }
        ContextAction::Delete(id) => {
          self.delete_node(id);
          changed = true;
        }
      }
    }

    if let Some((col, draft)) = rename_commit {
      let original = file
        .and_then(|info| info.headers.get(col))
        .cloned()
        .unwrap_or_default();
      let new_name = draft.trim().to_string();
      if !new_name.is_empty() {
        if new_name == original {
          self.input_renames.remove(&col);
        } else {
          self.input_renames.insert(col, new_name);
        }
      }
      changed = true;
    }
    if let Some(col) = start_column_rename {
      let original = file
        .and_then(|info| info.headers.get(col))
        .cloned()
        .unwrap_or_default();
      let current = self.input_renames.get(&col).cloned().unwrap_or(original);
      self.input_rename_edit = Some((col, current));
      self.input_rename_focus = true;
      self.column_menu = None;
      self.context_menu = None;
      changed = true;
    }
    if save_input_rename {
      let display: Vec<String> = file
        .map(|info| {
          info
            .headers
            .iter()
            .enumerate()
            .map(|(index, header)| {
              self
                .input_renames
                .get(&index)
                .cloned()
                .unwrap_or_else(|| header.clone())
            })
            .collect()
        })
        .unwrap_or_default();
      if !display.is_empty() && !self.input_renames.is_empty() {
        let columns = display.join(",");
        let label = if locale == Locale::Zh {
          "重命名列"
        } else {
          "Rename columns"
        };
        if self
          .add_quick_command("rename", &[("columns", columns)], label)
          .is_some()
        {
          self.input_renames.clear();
          self.input_rename_edit = None;
          self.input_rename_focus = false;
          changed = true;
        }
      }
    }
    if let Some(action) = column_action {
      if let Some(menu) = self.column_menu.take() {
        let col = menu.col;
        let display: Vec<String> = file
          .map(|info| {
            info
              .headers
              .iter()
              .enumerate()
              .map(|(index, header)| {
                self
                  .input_renames
                  .get(&index)
                  .cloned()
                  .unwrap_or_else(|| header.clone())
              })
              .collect()
          })
          .unwrap_or_default();
        let header = display.get(col).cloned().unwrap_or_default();
        let zh = locale == Locale::Zh;
        changed = true;
        match action {
          ColumnMenuAction::Filter => {
            self.add_filter_node();
            if let Some(id) = self.selected.iter().next().copied() {
              self.expression_edit_request = Some(id);
            }
          }
          ColumnMenuAction::Rename => {
            if display.get(col).is_some() {
              self.input_rename_edit = Some((col, header));
              self.input_rename_focus = true;
            }
          }
          ColumnMenuAction::CopyName => {
            if !header.is_empty() {
              ui.copy_text(header);
            }
          }
          ColumnMenuAction::CopyColumn => {
            self.copy_column_request = Some(col);
          }
          ColumnMenuAction::Empty => {
            if !header.is_empty() {
              let label = if zh {
                format!("仅保留空值 · {header}")
              } else {
                format!("Keep empty rows · {header}")
              };
              let _ = self.add_quick_command(
                "search",
                &[("select", header), ("empty", "true".to_string())],
                &label,
              );
            }
          }
          ColumnMenuAction::NonEmpty => {
            if !header.is_empty() {
              let label = if zh {
                format!("排除空值 · {header}")
              } else {
                format!("Exclude empty rows · {header}")
              };
              let _ = self.add_quick_command(
                "search",
                &[("select", header), ("non-empty", "true".to_string())],
                &label,
              );
            }
          }
          ColumnMenuAction::Blank => {
            if !header.is_empty() {
              let label = if zh {
                format!("向下填充空值 · {header}")
              } else {
                format!("Fill blanks down · {header}")
              };
              let _ = self.add_quick_command("blank", &[("select", header)], &label);
            }
          }
          ColumnMenuAction::Dedup => {
            if !header.is_empty() {
              let label = if zh {
                format!("按此列去重 · {header}")
              } else {
                format!("Deduplicate by column · {header}")
              };
              let _ = self.add_quick_command("dedup", &[("select", header)], &label);
            }
          }
          ColumnMenuAction::Drop => {
            if !header.is_empty() {
              let label = if zh {
                format!("删除此列 · {header}")
              } else {
                format!("Delete column · {header}")
              };
              let _ = self.add_quick_command("drop", &[("selection", header)], &label);
            }
          }
          ColumnMenuAction::Keep => {
            if !header.is_empty() {
              let label = if zh {
                format!("仅保留此列 · {header}")
              } else {
                format!("Keep only this column · {header}")
              };
              let _ = self.add_quick_command("select", &[("selection", header)], &label);
            }
          }
        }
      }
    }

    if panel_clear_editing {
      self.panel_editing = None;
      changed = true;
    }
    if let Some(name) = panel_edit_request {
      self.panel_editing = Some(name);
      changed = true;
    }
    self.canvas_rect = canvas_rect;
    self.control_rects = control_rects;
    self.editing_node = editing_node;

    if let Some(id) = requested_panel {
      self.open_panel(id);
      changed = true;
    }
    if let Some(id) = duplicate_node {
      self.duplicate_node(id);
      changed = true;
    }
    if let Some(id) = delete_node {
      self.delete_node(id);
      changed = true;
    }
    if let Some(id) = rename_node_request {
      let current = self
        .node_by_id(id)
        .map(|node| node.display_title())
        .unwrap_or_default();
      self.node_rename = Some((id, current));
    }
    if panel_close {
      self.panel_node = None;
      self.panel_editing = None;
      self.panel_draft = None;
      changed = true;
    }
    if let Some((id, old_expr)) = edit_change {
      self.record_expression_undo(id, old_expr, now);
      self.touch();
      changed = true;
    }
    if let Some(request) = duckdb_edit_req {
      self.duckdb_edit_request = Some(request);
    }
    if editing_node.is_none() && self.panel_node.is_none() {
      self.edit_group = None;
    }
    if run_submitted {
      self.run_requested = true;
    }

    let pointer_local = pointer.map(|p| (p.0 - canvas_rect.x, p.1 - canvas_rect.y));
    // The canvas sits underneath two floating chrome layers: the 36px tab strip
    // at the top and the bottom dock (height = `bottom_inset`) at the bottom.
    // React lets those DOM layers intercept wheel/pointer input, so the canvas
    // must ignore pointers over them — otherwise scrolling the log drawer also
    // zooms/pans the canvas behind it.
    let canvas_interactive_h = (canvas_rect.h - self.bottom_inset).max(0.0);
    let inside_canvas = pointer_local
      .map(|p| p.0 >= 0.0 && p.1 >= 36.0 && p.0 <= canvas_rect.w && p.1 <= canvas_interactive_h)
      .unwrap_or(false);
    let pointer_on_control = pointer
      .map(|p| {
        self
          .control_rects
          .iter()
          .any(|r| point_in_rect(p, (r.x, r.y, r.w, r.h)))
      })
      .unwrap_or(false);
    let pointer_in_context_menu = self.context_menu.as_ref().is_some_and(|menu| {
      let (mx, my, mh) = context_menu_geometry(menu, (canvas_rect.w, canvas_rect.h));
      pointer_local
        .is_some_and(|p| p.0 >= mx && p.0 <= mx + CONTEXT_MENU_W && p.1 >= my && p.1 <= my + mh)
    });
    if self.context_menu.is_some() && primary_pressed && !pointer_in_context_menu {
      self.context_menu = None;
      changed = true;
    }

    // Keyboard shortcuts (global-ish, suppressed while node editing unless Escape/Ctrl+F).
    let has_shortcut = |shortcut: Shortcut| shortcuts.contains(&shortcut);
    let ctrl_f = has_shortcut(Shortcut::command('f'));
    let esc = keys.contains(&Key::Escape);
    let editing_text = editing_node.is_some()
      || external_text_focus
      || self.node_rename.is_some()
      || self.input_rename_edit.is_some();

    if ctrl_f && !locked {
      self.palette_open = !self.palette_open;
      if self.palette_open {
        self.palette_query.clear();
        self.palette_selected = 0;
        self.palette_pointer = None;
      } else {
        self.palette_query.clear();
        self.palette_selected = 0;
        self.palette_pointer = None;
      }
      changed = true;
    }
    if esc {
      if self.column_menu.is_some() {
        self.column_menu = None;
        changed = true;
      } else if self.input_rename_edit.is_some() {
        self.input_rename_edit = None;
        self.input_rename_focus = false;
        changed = true;
      } else if self.context_menu.is_some() {
        self.context_menu = None;
        changed = true;
      } else if self.node_rename.is_some() {
        self.node_rename = None;
        changed = true;
      } else if self.palette_open {
        if !self.palette_query.is_empty() {
          self.palette_query.clear();
          self.palette_selected = 0;
          self.palette_pointer = None;
          changed = true;
        } else {
          self.palette_open = false;
          self.palette_selected = 0;
          self.palette_pointer = None;
          changed = true;
        }
      } else if self.panel_node.is_some() {
        self.panel_node = None;
        self.panel_editing = None;
        self.panel_draft = None;
      } else if !matches!(self.gesture, Gesture::Idle) {
        self.cancel_gesture();
      }
      if !self.palette_open {
        changed = true;
      }
    }

    if self.palette_open {
      if changed {
        ui.request_repaint();
      }
      ui.set_cursor(CursorIcon::Default);
      return self.take_changed();
    }

    if !locked && !editing_text {
      if has_shortcut(Shortcut::command('z')) && !shift {
        self.undo();
        changed = true;
      }
      if (has_shortcut(Shortcut::command('z')) && shift) || has_shortcut(Shortcut::command('y')) {
        self.redo();
        changed = true;
      }
      if has_shortcut(Shortcut::command('c')) {
        self.copy_selection();
        changed = true;
      }
      if has_shortcut(Shortcut::command('x')) {
        self.cut_selection();
        changed = true;
      }
      if has_shortcut(Shortcut::command('v')) {
        self.paste_clipboard();
        changed = true;
      }
      if keys.contains(&Key::Delete) || keys.contains(&Key::Backspace) {
        self.delete_selection();
        changed = true;
      }
    }

    if inside_canvas {
      if let Some(local) = pointer_local {
        if scroll.abs() > 0.01 && scroll_notches {
          let factor = (1.0 - scroll * 0.0015).clamp(0.6, 1.6);
          self.zoom_about(local, factor);
          changed = true;
        }
      }
      if back_double_clicked {
        self.fit_view();
        changed = true;
      }
    }

    // Right-drag feedback hits are updated from the live pointer each frame.
    let cut_start = if let Gesture::Cut { start } = &self.gesture {
      Some(*start)
    } else {
      None
    };
    if let Some(start) = cut_start {
      let end = pointer_local.map(|p| self.to_flow(p)).unwrap_or(start);
      self.update_cut_hits(start, end);
    }

    // Advance/end the active gesture.
    let gesture = std::mem::take(&mut self.gesture);
    match gesture {
      Gesture::Idle => {}
      Gesture::DragNodes {
        primary,
        start_pointer,
        origins,
        undo_before,
        moved,
      } => {
        let mut next_moved = moved;
        if down {
          if let (Some(local), false) = (pointer_local, locked) {
            let dx = (local.0 - start_pointer.0) / self.view_zoom;
            let dy = (local.1 - start_pointer.1) / self.view_zoom;
            if dx.abs() > 3.0 || dy.abs() > 3.0 {
              next_moved = true;
            }
            if next_moved {
              for (id, orig) in &origins {
                if let Some(node) = self.nodes.iter_mut().find(|n| n.id == *id) {
                  node.pos = (orig.0 + dx, orig.1 + dy);
                }
              }
            }
          }
          self.gesture = Gesture::DragNodes {
            primary,
            start_pointer,
            origins,
            undo_before,
            moved: next_moved,
          };
        } else {
          let _ = primary;
          if next_moved {
            self.record_snapshot_undo(undo_before);
            self.touch();
            changed = true;
          }
        }
      }
      Gesture::Pan {
        start_pointer,
        start_pan,
      } => {
        if down {
          if let Some(local) = pointer_local {
            self.view_pan = (
              start_pan.0 + (local.0 - start_pointer.0),
              start_pan.1 + (local.1 - start_pointer.1),
            );
          }
          self.gesture = Gesture::Pan {
            start_pointer,
            start_pan,
          };
        }
      }
      Gesture::Marquee {
        start_flow,
        cur_flow,
        additive,
        base,
      } => {
        let current = pointer_local.map(|p| self.to_flow(p)).unwrap_or(cur_flow);
        if down {
          self.gesture = Gesture::Marquee {
            start_flow,
            cur_flow: current,
            additive,
            base,
          };
        } else {
          let x0 = start_flow.0.min(current.0);
          let y0 = start_flow.1.min(current.1);
          let x1 = start_flow.0.max(current.0);
          let y1 = start_flow.1.max(current.1);
          let rect = (x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0));
          if (x1 - x0) > 4.0 || (y1 - y0) > 4.0 {
            let mut next = if additive { base } else { HashSet::new() };
            for node in &self.nodes {
              if !node.is_step() || self.node_is_falling(node.id) {
                continue;
              }
              let (w, h) = node.size();
              if rects_intersect(rect, (node.pos.0, node.pos.1, w, h)) {
                next.insert(node.id);
              }
            }
            self.selected = next;
            changed = true;
          }
        }
      }
      Gesture::Connect { from } => {
        if secondary_down || secondary {
          self.gesture = Gesture::Connect { from };
        } else if secondary_released || !secondary_down {
          let moved = self.secondary_press_flow.take().is_some_and(|start| {
            let end = pointer_local.map(|p| self.to_flow(p)).unwrap_or(start);
            (end.0 - start.0).abs() > 4.0 || (end.1 - start.1).abs() > 4.0
          });
          if !moved {
            if let Some(local) = pointer_local {
              self.context_menu = Some(ContextMenu {
                x: local.0,
                y: local.1,
                node: Some(from),
              });
              changed = true;
            }
          } else if let (Some(local), false) = (pointer_local, locked) {
            let flow = self.to_flow(local);
            if let Some(target) = self.node_at(flow).map(|n| n.id) {
              if target != from {
                let duplicate = self.edges.iter().any(|e| e.from == from && e.to == target);
                if duplicate {
                  self.set_notice(t(locale, "flow_notice_duplicate"), now);
                } else if would_create_cycle(&self.edges, from, target) {
                  self.set_notice(t(locale, "flow_notice_cycle"), now);
                } else {
                  self.record_undo();
                  self.edges.push(FlowEdge { from, to: target });
                  self.touch();
                  changed = true;
                }
              }
            }
          }
        }
      }
      Gesture::Cut { start } => {
        if secondary_down || secondary {
          self.gesture = Gesture::Cut { start };
        } else if secondary_released || !secondary_down {
          let moved = self.secondary_press_flow.take().is_some_and(|start_point| {
            let end = pointer_local.map(|p| self.to_flow(p)).unwrap_or(start);
            (end.0 - start_point.0).abs() > 4.0 || (end.1 - start_point.1).abs() > 4.0
          });
          if !moved {
            if let Some(local) = pointer_local {
              self.context_menu = Some(ContextMenu {
                x: local.0,
                y: local.1,
                node: None,
              });
              changed = true;
            }
          } else {
            let end = pointer_local.map(|p| self.to_flow(p)).unwrap_or(start);
            self.finish_cut(start, end, &theme, now);
            changed = true;
          }
        }
      }
    }

    // Start new gestures only when idle and not interacting with palette/controls.
    if matches!(self.gesture, Gesture::Idle)
      && inside_canvas
      && pointer_local.is_some()
      && !self.palette_open
    {
      let local = pointer_local.unwrap();
      let flow = self.to_flow(local);
      let over_control = pointer_on_control;
      if secondary && !over_control && !locked {
        self.context_menu = None;
        self.column_menu = None;
        self.secondary_press_flow = Some(flow);
        if let Some(node) = self.node_at(flow) {
          let from = node.id;
          self.gesture = Gesture::Connect { from };
        } else {
          self.clear_cut_pending();
          self.gesture = Gesture::Cut { start: flow };
          self.cut_started = Some(now);
          self.cut_closing = None;
        }
      } else if pressed && !over_control {
        let hit = self.node_at(flow).map(|n| (n.id, n.kind, n.pos));
        if let Some((id, kind, pos)) = hit {
          if kind != NodeKind::Input {
            if shift || command {
              if !self.selected.remove(&id) {
                self.selected.insert(id);
              }
              changed = true;
            } else {
              if !self.selected.contains(&id) {
                self.selected.clear();
                self.selected.insert(id);
              }
              if !locked {
                let origins: Vec<(NodeId, (f32, f32))> = self
                  .selected
                  .iter()
                  .filter_map(|sid| self.node_by_id(*sid).map(|n| (*sid, n.pos)))
                  .collect();
                let undo_before = self.snapshot();
                self.gesture = Gesture::DragNodes {
                  primary: id,
                  start_pointer: local,
                  origins,
                  undo_before,
                  moved: false,
                };
              }
            }
          } else if kind == NodeKind::Input {
            self.selected.clear();
            if !locked {
              let undo_before = self.snapshot();
              self.gesture = Gesture::DragNodes {
                primary: id,
                start_pointer: local,
                origins: vec![(id, pos)],
                undo_before,
                moved: false,
              };
            }
          }
        } else if !locked {
          if self.tool == Tool::Marquee {
            let additive = shift || command;
            let base = if additive {
              self.selected.clone()
            } else {
              self.selected.clear();
              HashSet::new()
            };
            self.gesture = Gesture::Marquee {
              start_flow: flow,
              cur_flow: flow,
              additive,
              base,
            };
          } else {
            if !(shift || command) {
              self.selected.clear();
            }
            self.gesture = Gesture::Pan {
              start_pointer: local,
              start_pan: self.view_pan,
            };
          }
        }
      }
    }

    let old_hovered = self.hovered;
    self.hovered = if inside_canvas && !pointer_on_control {
      pointer.and_then(|p| {
        let local = (p.0 - canvas_rect.x, p.1 - canvas_rect.y);
        self.node_at(self.to_flow(local)).map(|n| n.id)
      })
    } else {
      None
    };
    if self.hovered != old_hovered {
      changed = true;
    }

    // Cursor feedback.
    let cursor = match &self.gesture {
      Gesture::Connect { .. } | Gesture::Cut { .. } => CursorIcon::Crosshair,
      Gesture::DragNodes { moved: true, .. } => CursorIcon::Grabbing,
      Gesture::Pan { .. } => CursorIcon::Grabbing,
      Gesture::Marquee { .. } => CursorIcon::Crosshair,
      _ => {
        if pointer_on_control {
          CursorIcon::Text
        } else if self.hovered.is_some() {
          CursorIcon::Grab
        } else if inside_canvas {
          if self.tool == Tool::Marquee {
            CursorIcon::Crosshair
          } else {
            CursorIcon::Default
          }
        } else {
          CursorIcon::Default
        }
      }
    };
    ui.set_cursor(cursor);

    // Keep frames flowing for animations, live gestures, notices and cut sweep.
    let sweep_active = self
      .cut_started
      .map(|t| now.duration_since(t).as_secs_f32() * 1000.0 < SWEEP_MS + 40.0)
      .unwrap_or(false);
    let animating = self.cut_anim.is_some()
      || self.cut_closing.is_some()
      || matches!(self.gesture, Gesture::Cut { .. })
      || sweep_active
      || self.notice.is_some();
    let graph_changed = self.take_changed();
    if changed || animating || !matches!(self.gesture, Gesture::Idle) {
      ui.request_repaint();
    }
    graph_changed
  }

  fn paint_back(&self, p: &mut Painter<'_>) {
    let (w, h) = p.size();
    let theme = p.theme().clone();
    // Warm paper-grey desk (--canvas-bg), not the white page background.
    p.rect(Rect::new(0.0, 0.0, w, h), crate::theme::canvas(&theme));

    // Dotted grid: 22px gap, 2px dot, --canvas-dot (React Background Dots);
    // can be switched off from the canvas rail's menu.
    if self.show_dots {
      let step = (22.0 * self.view_zoom).max(12.0);
      let dot_color = crate::theme::canvas_dot(&theme);
      let mut y = self.view_pan.1.rem_euclid(step);
      while y < h {
        let mut x = self.view_pan.0.rem_euclid(step);
        while x < w {
          p.circle((x, y), 1.0, 0.0, dot_color);
          x += step;
        }
        y += step;
      }
    }

    // Edges.
    for (i, edge) in self.edges.iter().enumerate() {
      let (Some(a), Some(b)) = (self.node_by_id(edge.from), self.node_by_id(edge.to)) else {
        continue;
      };
      let (start, c1, c2, t) = edge_curve(a, b);
      let ss = self.to_screen(start);
      let c1s = self.to_screen(c1);
      let c2s = self.to_screen(c2);
      let ts = self.to_screen(t);

      let mut color = crate::theme::flow_line(&theme);
      let mut width = 1.5_f32;
      let mut dashed: Option<&'static [f32]> = None;
      let mut alpha = 1.0_f32;

      if self.pending_edges.contains(&i) {
        color = theme.danger.alpha(0.55);
        dashed = Some(&[3.0, 4.0]);
      }
      if let Some(anim) = &self.cut_anim {
        if !anim.edges_removed && anim.hit_edges.contains(edge) {
          let elapsed = anim.started.elapsed().as_secs_f32() * 1000.0;
          alpha = (1.0 - elapsed / EDGE_FADE_MS).clamp(0.0, 1.0);
          dashed = Some(&[10.0, 10.0]);
        }
      }
      if alpha <= 0.0 {
        continue;
      }
      let color = color.alpha(color.a * alpha);
      let mut path = Path::new();
      path.move_to(ss.0, ss.1);
      path.cubic_to(c1s.0, c1s.1, c2s.0, c2s.1, ts.0, ts.1);
      let style = if let Some(dash) = dashed {
        StrokeStyle::new(width).cap(LineCap::Round).dash(dash, 0.0)
      } else {
        width = (width * self.view_zoom.clamp(0.75, 1.3)).max(1.0);
        StrokeStyle::new(width).cap(LineCap::Round)
      };
      p.stroke_path(&path, style, color);
    }
  }

  fn paint_front(
    &self,
    p: &mut Painter<'_>,
    locale: Locale,
    now: Instant,
    pointer_local: Option<(f32, f32)>,
  ) {
    let (w, h) = p.size();
    let theme = p.theme().clone();

    // Connect preview.
    if let Gesture::Connect { from } = &self.gesture {
      if let (Some(a), Some(local)) = (self.node_by_id(*from), pointer_local) {
        let f = self.to_flow(local);
        let target = self.node_at(f).filter(|n| n.id != *from);
        let (ss, sp, ts, tp, target_rect) = if let Some(tnode) = target {
          let (ss, ts) = resolve_sides(a, tnode);
          let (tw, th) = tnode.size();
          (
            ss,
            anchor(a, ss),
            ts,
            anchor(tnode, ts),
            Some((tnode.pos.0, tnode.pos.1, tw, th)),
          )
        } else {
          let ss = pick_start_side(a, f);
          (ss, anchor(a, ss), opposite(ss), f, None)
        };
        let (c1, c2) = flow_curve(ss, sp, ts, tp);
        let sps = self.to_screen(sp);
        let tps = self.to_screen(tp);
        let c1s = self.to_screen(c1);
        let c2s = self.to_screen(c2);
        if let Some(r) = target_rect {
          let s = self.to_screen((r.0, r.1));
          p.rounded(
            Rect::new(s.0, s.1, r.2 * self.view_zoom, r.3 * self.view_zoom),
            NODE_R * self.view_zoom,
            theme.accent.alpha(0.12),
          );
        }
        let mut path = Path::new();
        path.move_to(sps.0, sps.1);
        path.cubic_to(c1s.0, c1s.1, c2s.0, c2s.1, tps.0, tps.1);
        p.stroke_path(
          &path,
          StrokeStyle::new(1.8)
            .cap(LineCap::Round)
            .dash(&[5.0, 4.0], 0.0),
          theme.accent,
        );
        let r = 4.0 * self.view_zoom.clamp(0.6, 1.5);
        p.rounded(
          Rect::new(sps.0 - r, sps.1 - r, r * 2.0, r * 2.0),
          r,
          theme.accent,
        );
        p.rounded(
          Rect::new(tps.0 - r, tps.1 - r, r * 2.0, r * 2.0),
          r,
          theme.accent,
        );
      }
    }

    // Pending cut nodes: red outline + seam.
    let outline_w = (1.0 * self.view_zoom).max(0.8);
    for &id in &self.pending_nodes {
      if let Some(node) = self.node_by_id(id) {
        let s = self.to_screen(node.pos);
        let (nw, nh) = node.size();
        let w_s = nw * self.view_zoom;
        let h_s = nh * self.view_zoom;
        let off = 2.0 * self.view_zoom;
        let outline = rounded_rect_path(
          s.0 - off,
          s.1 - off,
          w_s + off * 2.0,
          h_s + off * 2.0,
          NODE_R * self.view_zoom + off,
        );
        p.stroke_path(
          &outline,
          StrokeStyle::new(outline_w).cap(LineCap::Round),
          theme.danger.alpha(0.55),
        );
        if let Some(&(p1, p2)) = self.pending_seams.get(&id) {
          let g1 = self.to_screen((node.pos.0 + p1.0, node.pos.1 + p1.1));
          let g2 = self.to_screen((node.pos.0 + p2.0, node.pos.1 + p2.1));
          p.line(g1, g2, outline_w, theme.danger.alpha(0.9));
        }
      }
    }

    // Marquee selection.
    if let Gesture::Marquee {
      start_flow,
      cur_flow,
      ..
    } = &self.gesture
    {
      let a = self.to_screen(*start_flow);
      let b = self.to_screen(*cur_flow);
      let r = Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
      );
      if r.w > 1.0 || r.h > 1.0 {
        p.rounded(r, 2.0, theme.accent.alpha(0.08));
        let mut border = Path::new();
        border.move_to(r.x, r.y);
        border.line_to(r.x + r.w, r.y);
        border.line_to(r.x + r.w, r.y + r.h);
        border.line_to(r.x, r.y + r.h);
        border.close();
        p.stroke_path(
          &border,
          StrokeStyle::new(1.0)
            .cap(LineCap::Round)
            .dash(&[4.0, 3.0], 0.0),
          theme.accent.alpha(0.8),
        );
      }
    }

    // Katana blade (live or closing fade).
    let blade = if let Gesture::Cut { start } = &self.gesture {
      let end = pointer_local.map(|p| self.to_flow(p)).unwrap_or(*start);
      let elapsed = self.cut_started.map_or(1.0, |t| {
        now.duration_since(t).as_secs_f32() * 1000.0 / SWEEP_MS
      });
      Some((*start, end, 1.0, elapsed.clamp(0.0, 1.0)))
    } else if let Some(closing) = &self.cut_closing {
      let elapsed = now.duration_since(closing.started).as_secs_f32() * 1000.0 / CLOSE_MS;
      let alpha = (1.0 - elapsed).clamp(0.0, 1.0);
      if alpha > 0.0 {
        Some((closing.start, closing.end, alpha, 1.0))
      } else {
        None
      }
    } else {
      None
    };
    if let Some((a, b, alpha, sweep)) = blade {
      let s = self.to_screen(a);
      let e = self.to_screen(b);
      draw_katana(p, s, e, alpha, sweep);
    }

    // Canvas status (bottom-left): React FlowPanel status row — step count,
    // saved/unsaved dot + label, relative time since the last save/run.
    let hint_font = Font::ui(11.0);
    let status_y = (h - self.bottom_inset - 22.0).max(8.0);
    let step_count = self.nodes.iter().filter(|n| n.is_step()).count();
    let steps_label = if step_count == 1 {
      format!("{step_count} {}", t(locale, "flow_step"))
    } else {
      format!("{step_count} {}", t(locale, "flow_steps"))
    };
    let mut cursor_x = 12.0;
    p.text(
      hint_font,
      (cursor_x, status_y),
      &steps_label,
      theme.muted_foreground,
    );
    cursor_x += p.measure(hint_font, &steps_label) + 12.0;
    p.rect(
      Rect::new(cursor_x, status_y + 1.0, 1.0, 12.0),
      theme.border.alpha(0.40),
    );
    cursor_x += 13.0;
    let dirty = self.dirty;
    let dot_color = if dirty {
      theme.warning.alpha(0.70)
    } else {
      theme.success.alpha(0.60)
    };
    p.rounded(Rect::new(cursor_x, status_y + 5.0, 6.0, 6.0), 3.0, dot_color);
    cursor_x += 11.0;
    let saved_label = t(locale, if dirty { "flow_unsaved" } else { "flow_saved" });
    p.text(
      hint_font,
      (cursor_x, status_y),
      saved_label,
      theme.muted_foreground,
    );
    cursor_x += p.measure(hint_font, saved_label) + 12.0;
    p.rect(
      Rect::new(cursor_x, status_y + 1.0, 1.0, 12.0),
      theme.border.alpha(0.40),
    );
    cursor_x += 13.0;
    let relative = relative_time_label(locale, self.last_saved_unix);
    p.text(
      hint_font,
      (cursor_x, status_y),
      &relative,
      theme.muted_foreground,
    );

    // Gesture legend (bottom-right): React GestureLegend keycaps; yields to
    // the multi-select tray and toggles with the More menu's legend switch.
    let show_selection_tray = self.selected.len() >= 2;
    if self.show_legend && !show_selection_tray {
      let primary = if self.swap_mouse_buttons {
        t(locale, "mouse_right")
      } else {
        t(locale, "mouse_left")
      };
      let secondary = if self.swap_mouse_buttons {
        t(locale, "mouse_left")
      } else {
        t(locale, "mouse_right")
      };
      let mut items: Vec<(Vec<&str>, &str)> = Vec::new();
      if self.tool == Tool::Marquee {
        items.push((vec![primary], t(locale, "gesture_select")));
      } else {
        items.push((vec![primary], t(locale, "gesture_pan")));
      }
      if !self.canvas_locked {
        items.push((vec![secondary], t(locale, "gesture_cut")));
      }
      items.push((vec![t(locale, "gesture_wheel")], t(locale, "gesture_zoom")));
      let legend_font = Font::ui(10.5);
      let key_font = Font::mono(9.5);
      let plus_font = Font::ui(9.0);
      let mut total = 0.0;
      for (index, (keys, label)) in items.iter().enumerate() {
        if index > 0 {
          total += 12.0 + 1.0 + 12.0;
        }
        for (key_index, key) in keys.iter().enumerate() {
          if key_index > 0 {
            total += 4.0 + p.measure(plus_font, "+") + 4.0;
          }
          total += p.measure(key_font, key) + 12.0;
        }
        total += 4.0 + p.measure(legend_font, label);
      }
      if self.canvas_locked {
        total += 12.0 + 1.0 + 12.0 + p.measure(legend_font, t(locale, "gesture_locked"));
      }
      let mut lx = (w - 12.0 - total).max(12.0);
      let key_y = status_y + 2.0;
      for (index, (keys, label)) in items.iter().enumerate() {
        if index > 0 {
          lx += 12.0;
          p.rect(Rect::new(lx, status_y + 1.0, 1.0, 12.0), theme.border);
          lx += 13.0;
        }
        for (key_index, key) in keys.iter().enumerate() {
          if key_index > 0 {
            lx += 4.0;
            p.text(
              plus_font,
              (lx, status_y + 3.0),
              "+",
              theme.muted_foreground.alpha(0.70),
            );
            lx += p.measure(plus_font, "+") + 4.0;
          }
          lx += draw_keycap(p, key_font, lx, key_y, key, &theme);
        }
        lx += 4.0;
        p.text(
          legend_font,
          (lx, status_y + 2.0),
          label,
          theme.muted_foreground.alpha(0.70),
        );
        lx += p.measure(legend_font, label);
      }
      if self.canvas_locked {
        lx += 12.0;
        p.rect(Rect::new(lx, status_y + 1.0, 1.0, 12.0), theme.border);
        lx += 13.0;
        p.text(
          legend_font,
          (lx, status_y + 2.0),
          t(locale, "gesture_locked"),
          theme.foreground,
        );
      }
    }

    // Transient notice (cycle rejected, duplicate edge, etc.).
    if let Some((text, _)) = &self.notice {
      let font = Font::ui(12.0).bold();
      let tw = p.measure(font, text);
      let box_w = tw + 28.0;
      let x = (w - box_w) / 2.0;
      p.rounded(Rect::new(x, 14.0, box_w, 30.0), 8.0, theme.tooltip);
      p.text(font, (x + 14.0, 21.0), text, theme.tooltip_foreground);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn state_with_two_filters() -> FlowState {
    let mut s = FlowState::new();
    s.add_filter_node();
    s.add_filter_node();
    s
  }

  #[test]
  fn quick_column_command_keeps_advanced_edges_untouched() {
    let mut s = FlowState::new();
    s.add_filter_node();
    let edges_before = s.edges.clone();
    let id = s
      .add_quick_command(
        "search",
        &[
          ("select", "地区".to_string()),
          ("empty", "true".to_string()),
        ],
        "仅保留空值 · 地区",
      )
      .expect("search command should be runnable");
    assert_eq!(s.edges, edges_before);
    let node = s.node_by_id(id).unwrap();
    assert_eq!(node.command_id, "search");
    assert_eq!(node.label, "仅保留空值 · 地区");
    assert_eq!(
      node.params.get("empty").map(String::as_str),
      Some("true")
    );
  }

  #[test]
  fn column_menu_geometry_clamps_inside_the_canvas() {
    let menu = ColumnMenu {
      col: 0,
      x: 580.0,
      y: 700.0,
    };
    let (x, y, h) = column_menu_geometry(&menu, (600.0, 300.0));
    assert!(x + COLUMN_MENU_W <= 600.0 - 4.0 + 0.01);
    assert!((y - 4.0).abs() < 0.01);
    assert!(h > 300.0);
    let (_, y, h) = column_menu_geometry(&menu, (900.0, 700.0));
    assert!(y >= 4.0);
    assert!(y + h <= 700.0 - 4.0 + 0.01);
  }

  #[test]
  fn pipeline_order_follows_edges_and_input_is_excluded() {
    let mut s = state_with_two_filters();
    let ids: Vec<NodeId> = s
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Filter)
      .map(|n| n.id)
      .collect();
    assert_eq!(ids.len(), 2);
    s.edges.push(FlowEdge {
      from: ids[0],
      to: ids[1],
    });
    let order: Vec<NodeId> = s
      .pipeline_expressions()
      .into_iter()
      .map(|(id, _)| id)
      .collect();
    assert_eq!(order, ids);
  }

  #[test]
  fn undo_redo_restores_deleted_filter() {
    let mut s = state_with_two_filters();
    let count_before = s.nodes.len();
    s.selected.clear();
    s.selected.insert(2);
    s.delete_selection();
    assert_eq!(s.nodes.len(), count_before - 1);
    s.undo();
    assert_eq!(s.nodes.len(), count_before);
    s.redo();
    assert_eq!(s.nodes.len(), count_before - 1);
  }

  #[test]
  fn paste_creates_new_ids_and_internal_edges() {
    let mut s = state_with_two_filters();
    let fids: Vec<NodeId> = s
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Filter)
      .map(|n| n.id)
      .collect();
    s.edges.push(FlowEdge {
      from: fids[0],
      to: fids[1],
    });
    s.selected = fids.iter().copied().collect();
    s.copy_selection();
    s.paste_clipboard();
    assert_eq!(
      s.nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Filter)
        .count(),
      4
    );
    assert_eq!(s.edges.len(), 2);
  }

  #[test]
  fn simple_chain_reconnects_around_removed_step() {
    let mut s = FlowState::new();
    s.add_simple_filter();
    s.add_simple_filter();
    let ids: Vec<NodeId> = s.filter_nodes().into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(s.edges.len(), 2);
    assert_eq!(s.edges[0].from, 1);
    assert_eq!(s.edges[0].to, ids[0]);
    assert_eq!(s.edges[1].from, ids[0]);
    assert_eq!(s.edges[1].to, ids[1]);

    s.remove_simple_filter(ids[0]);
    assert_eq!(s.edges.len(), 1);
    assert_eq!(s.edges[0].from, 1);
    assert_eq!(s.edges[0].to, ids[1]);
  }

  #[test]
  fn filter_steps_serialize_through_catalog_metadata() {
    let mut s = state_with_two_filters();
    let ids: Vec<NodeId> = s.filter_nodes().into_iter().map(|(id, _)| id).collect();
    s.set_filter_expression(ids[0], "amount > 1".into());
    let steps = s.step_commands();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].command.name, "filter");
    assert_eq!(steps[0].command.parameters[0].name, "expression");
    assert_eq!(steps[0].command.parameters[0].value, "amount > 1");
    assert_eq!(steps[0].command.parameters[0].is_positional, Some(true));
    assert!(steps[0].missing_required.is_empty());
    assert!(
      steps[1]
        .missing_required
        .contains(&"expression".to_string())
    );
  }

  #[test]
  fn command_nodes_merge_defaults_and_serialize_flags_and_params() {
    let mut s = FlowState::new();
    let id = s.add_command_node("sort").expect("sort is xan runnable");
    assert_eq!(s.panel_node, Some(id));
    let steps = s.step_commands();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].command.name, "sort");
    assert!(steps[0].missing_required.contains(&"select".to_string()));

    s.set_command_param(id, "select", "amount".into());
    s.set_command_param(id, "reverse", "true".into());
    let steps = s.step_commands();
    assert!(steps[0].missing_required.is_empty());
    let params: Vec<(&str, &str)> = steps[0]
      .command
      .parameters
      .iter()
      .map(|param| (param.name.as_str(), param.value.as_str()))
      .collect();
    assert!(params.contains(&("select", "amount")));
    assert!(params.contains(&("reverse", "true")));
    let select = steps[0]
      .command
      .parameters
      .iter()
      .find(|param| param.name == "select")
      .expect("select param");
    assert_ne!(select.is_positional, Some(true));
  }

  #[test]
  fn command_nodes_participate_in_ordering_delete_paste_and_undo() {
    let mut s = FlowState::new();
    let a = s.add_command_node("sort").unwrap();
    let b = s.add_command_node("head").unwrap();
    assert_eq!(s.step_ordinal(a), 1);
    assert_eq!(s.step_ordinal(b), 2);
    let names: Vec<String> = s
      .step_commands()
      .into_iter()
      .map(|step| step.command.name)
      .collect();
    assert_eq!(names, vec!["sort".to_string(), "head".to_string()]);

    s.selected.clear();
    s.selected.insert(a);
    s.copy_selection();
    s.paste_clipboard();
    assert_eq!(s.step_commands().len(), 3);

    s.undo();
    assert_eq!(s.step_commands().len(), 2);

    s.selected.clear();
    s.selected.insert(b);
    s.delete_selection();
    assert_eq!(s.step_commands().len(), 1);
    s.undo();
    assert_eq!(s.step_commands().len(), 2);
  }

  #[test]
  fn native_only_commands_are_rejected_with_notice() {
    let mut s = FlowState::new();
    assert!(s.add_command_node("chart").is_none());
    assert_eq!(s.nodes.len(), 1);
    assert!(s.notice.is_some());
  }

  #[test]
  fn step_commands_resolve_variables_and_keep_unknown_placeholders() {
    let mut s = FlowState::new();
    let sort = s.add_command_node("sort").unwrap();
    s.set_command_param(sort, "select", "{{col}}".into());
    let refs = s.variable_refs();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].0, "col");
    assert_eq!(refs[0].1, sort);
    assert_eq!(refs[0].2, "sort");
    assert_eq!(refs[0].3, "select");

    let mut vars = BTreeMap::new();
    vars.insert("col".to_string(), "金额".to_string());
    let steps = s.step_commands_with_vars(&vars);
    let select = steps[0]
      .command
      .parameters
      .iter()
      .find(|param| param.name == "select")
      .unwrap();
    assert_eq!(select.value, "金额");

    // Unknown placeholders stay verbatim, matching the legacy resolver.
    s.set_filter_expression(1, "true".into());
    s.add_filter_node();
    let filter = s.nodes.last().unwrap().id;
    s.set_filter_expression(filter, "amount > {{min}} and name == {{who}}".into());
    let resolved = s.step_commands_with_vars(&vars);
    let filter_param = resolved
      .last()
      .unwrap()
      .command
      .parameters
      .iter()
      .find(|param| param.name == "expression")
      .unwrap();
    assert_eq!(filter_param.value, "amount > {{min}} and name == {{who}}");
  }

  #[test]
  fn graph_json_round_trips_command_nodes_and_resets_transient_state() {
    let mut source = FlowState::new();
    let sort = source.add_command_node("sort").unwrap();
    source.set_command_param(sort, "select", "金额".into());
    source.set_command_param(sort, "reverse", "true".into());
    let json = source.graph_json();

    let mut restored = FlowState::new();
    restored.selected.insert(99);
    restored.load_graph_json(&json).expect("valid graph");
    assert_eq!(restored.nodes.len(), source.nodes.len());
    assert_eq!(restored.edges.len(), source.edges.len());
    assert!(restored.selected.is_empty());
    assert!(restored.undo_stack.is_empty());
    let before = source.step_commands();
    let after = restored.step_commands();
    assert_eq!(before.len(), after.len());
    assert_eq!(before[0].command.name, after[0].command.name);
    let param_sig = |command: &PipelineCommand| -> Vec<(String, String, Option<bool>)> {
      command
        .parameters
        .iter()
        .map(|param| (param.name.clone(), param.value.clone(), param.is_positional))
        .collect()
    };
    assert_eq!(param_sig(&before[0].command), param_sig(&after[0].command));

    let missing = serde_json::json!({"nodes": []});
    assert!(restored.load_graph_json(&missing).is_err());
    let bad_kind = serde_json::json!({
      "nodes": [{"id": 1, "kind": "mystery", "pos": [0.0, 0.0]}]
    });
    assert!(restored.load_graph_json(&bad_kind).is_err());
  }

  #[test]
  fn branches_split_disconnected_steps_and_join_a_chain() {
    let mut s = state_with_two_filters();
    let ids: Vec<NodeId> = s
      .nodes
      .iter()
      .filter(|node| node.kind == NodeKind::Filter)
      .map(|node| node.id)
      .collect();
    let split = s.branches();
    assert_eq!(split.len(), 2);
    assert_eq!(split[0], vec![ids[0]]);
    assert_eq!(split[1], vec![ids[1]]);

    s.edges.push(FlowEdge {
      from: ids[0],
      to: ids[1],
    });
    let joined = s.branches();
    assert_eq!(joined, vec![vec![ids[0], ids[1]]]);
    assert_eq!(joined, vec![s.step_order()]);
  }

  #[test]
  fn branches_fork_from_shared_root_and_fall_back_on_cycles() {
    let mut s = FlowState::new();
    s.add_filter_node();
    s.add_filter_node();
    s.add_filter_node();
    let ids: Vec<NodeId> = s
      .nodes
      .iter()
      .filter(|node| node.kind == NodeKind::Filter)
      .map(|node| node.id)
      .collect();
    s.edges.push(FlowEdge {
      from: ids[0],
      to: ids[1],
    });
    s.edges.push(FlowEdge {
      from: ids[0],
      to: ids[2],
    });
    let forked = s.branches();
    assert_eq!(forked.len(), 2);
    assert_eq!(forked[0], vec![ids[0], ids[1]]);
    assert_eq!(forked[1], vec![ids[0], ids[2]]);

    let mut cyclic = FlowState::new();
    cyclic.add_filter_node();
    cyclic.add_filter_node();
    let cycle_ids: Vec<NodeId> = cyclic
      .nodes
      .iter()
      .filter(|node| node.kind == NodeKind::Filter)
      .map(|node| node.id)
      .collect();
    cyclic.edges.push(FlowEdge {
      from: cycle_ids[1],
      to: cycle_ids[0],
    });
    cyclic.edges.push(FlowEdge {
      from: cycle_ids[0],
      to: cycle_ids[1],
    });
    let fallback = cyclic.branches();
    assert_eq!(fallback.len(), 1);
    assert_eq!(fallback[0].len(), cycle_ids.len());
  }
}
