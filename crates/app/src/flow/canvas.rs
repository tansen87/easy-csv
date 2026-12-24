//! M2 flow canvas: real CPUI node controls on a pan/zoom canvas, bezier
//! edges, right-drag connect, right-drag cut (card text preserved through an
//! offscreen snapshot), marquee selection, undo/redo and clipboard.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use cpui::{
  Color, CursorIcon, FillRule, Font, Key, LineCap, Painter, Path, Rect, Shortcut, Sizing,
  StrokeStyle, Theme, Ui,
};
use easycsv_core::commands::{self, CommandSpec};
use easycsv_core::pipeline::{CommandParameter, PipelineCommand};

use crate::i18n::{Locale, t};

use super::cut::{
  calculate_fall_vector, cut_intersection_points, draw_katana, fall_state, generate_cut_polygons,
  poly_path, rounded_rect_path,
};
use super::geometry::{
  Side, anchor, ctrl, dist, edge_curve, opposite, pick_start_side, point_in_rect,
  point_to_line_distance, rects_intersect, resolve_sides, seg_rect, segs_intersect,
  straight_edge_endpoints, would_create_cycle,
};
use super::model::{
  CLOSE_MS, CUT_EDGE_PROXIMITY, ClosingCut, CutAnim, CutPart, EDGE_FADE_MS, FallingHalf, FlowEdge,
  FlowNode, Gesture, GraphSnapshot, MAX_ZOOM, MIN_ZOOM, NODE_FALL_MS, NODE_R, NodeId, NodeKind,
  SWEEP_MS, StepCommand, Tool, extract_placeholders, resolve_placeholders,
};
use super::snapshot::{render_falling_half, snapshot_step_card};

#[derive(Clone, Debug)]
pub struct FlowFileInfo {
  pub name: String,
  pub rows: usize,
  pub cols: usize,
  pub delimiter: String,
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

fn draw_arrow(p: &mut Painter<'_>, from: (f32, f32), tip: (f32, f32), color: Color) {
  let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
  let len = (dx * dx + dy * dy).sqrt();
  if len < 1.0 {
    return;
  }
  let (ux, uy) = (dx / len, dy / len);
  let (px, py) = (-uy, ux);
  let size = 8.0_f32;
  let base = (tip.0 - ux * size, tip.1 - uy * size);
  let half = 3.8_f32;
  let poly = [
    tip,
    (base.0 + px * half, base.1 + py * half),
    (base.0 - px * half, base.1 - py * half),
  ];
  p.fill_path(&poly_path(&poly), FillRule::NonZero, color);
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
  palette_open: bool,
  palette_query: String,
  panel_node: Option<NodeId>,
  notice: Option<(String, Instant)>,
  edit_group: Option<(NodeId, Instant)>,
  control_rects: Vec<Rect>,
  editing_node: Option<NodeId>,
  canvas_rect: Rect,
  canvas_size: (f32, f32),
  run_requested: bool,
  graph_changed: bool,
  pub expression_edit_request: Option<NodeId>,
  pub duckdb_edit_request: Option<(NodeId, String)>,
}

impl Default for FlowState {
  fn default() -> Self {
    Self::new()
  }
}

fn command_runnable(spec: &commands::CommandSpec) -> bool {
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
      panel_node: None,
      notice: None,
      edit_group: None,
      control_rects: Vec::new(),
      editing_node: None,
      canvas_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
      canvas_size: (800.0, 340.0),
      run_requested: false,
      graph_changed: false,
      expression_edit_request: None,
      duckdb_edit_request: None,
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
    self.panel_node = None;
    self.notice = None;
    self.edit_group = None;
    self.control_rects.clear();
    self.editing_node = None;
    self.view_zoom = 1.0;
    self.view_pan = (0.0, 0.0);
    self.tool = Tool::Pan;
    self.graph_changed = false;
  }

  pub fn open_palette(&mut self) {
    if self.cut_anim.is_none() {
      self.palette_open = true;
      self.palette_query.clear();
    }
  }

  pub fn close_palette(&mut self) {
    self.palette_open = false;
  }

  pub fn take_run_request(&mut self) -> bool {
    std::mem::take(&mut self.run_requested)
  }

  pub fn take_changed(&mut self) -> bool {
    std::mem::take(&mut self.graph_changed)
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
    }
    self.max_id_from_nodes();
    self.gesture = Gesture::Idle;
    self.pending_edges.clear();
    self.pending_nodes.clear();
    self.pending_seams.clear();
    self.cut_anim = None;
    self.cut_closing = None;
    self.graph_changed = true;
  }

  fn max_id_from_nodes(&mut self) {
    let max_id = self.nodes.iter().map(|n| n.id).max().unwrap_or(1);
    self.next_id = self.next_id.max(max_id + 1);
  }

  fn undo(&mut self) {
    if let Some(snap) = self.undo_stack.pop() {
      self.redo_stack.push(self.snapshot());
      self.restore(snap);
      self.edit_group = None;
    }
  }

  fn redo(&mut self) {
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
    self.graph_changed = true;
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
    }
    self.graph_changed = true;
  }

  fn cut_selection(&mut self) {
    if self.selected.iter().any(|id| self.is_step(*id)) {
      self.copy_selection();
      self.delete_selection();
    }
  }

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
    self.graph_changed = true;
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
    self.panel_node = Some(id);
    self.graph_changed = true;
    Some(id)
  }

  pub fn open_panel(&mut self, id: NodeId) {
    if self.is_step(id) {
      self.select_only(id);
      self.panel_node = Some(id);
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

  fn fit_view(&mut self) {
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
  fn step_order(&self) -> Vec<NodeId> {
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

  /// Serialize steps after resolving `{{variable}}` placeholders in parameter
  /// values and filter expressions. Unknown placeholders stay verbatim.
  pub fn step_commands_with_vars(&self, vars: &BTreeMap<String, String>) -> Vec<StepCommand> {
    let mut out = Vec::new();
    for (index, id) in self.step_order().into_iter().enumerate() {
      let Some(node) = self.node_by_id(id) else {
        continue;
      };
      let Some(spec) = commands::find_command(node.command_name()) else {
        continue;
      };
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
      out.push(StepCommand {
        node_id: id,
        command_id: spec.id.clone(),
        missing_required,
        command,
      });
    }
    out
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
      nodes.push(FlowNode {
        id,
        kind,
        pos: (x, y),
        expression,
        command_id,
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
    self.panel_node = None;
    self.notice = None;
    self.graph_changed = true;
    Ok(())
  }

  pub fn select_only(&mut self, id: NodeId) {
    self.selected.clear();
    if self.is_step(id) {
      self.selected.insert(id);
    }
  }

  /// Filter nodes in execution order (simple mode uses the same pipeline as canvas).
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
    self.graph_changed = true;
  }

  pub fn remove_filter_node(&mut self, id: NodeId) {
    if self.cut_anim.is_some() || !self.is_filter(id) {
      return;
    }
    self.record_undo();
    self.nodes.retain(|n| n.id != id);
    self.edges.retain(|e| e.from != id && e.to != id);
    self.selected.remove(&id);
    self.graph_changed = true;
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
    let order: Vec<NodeId> = self.filter_nodes().into_iter().map(|(id, _)| id).collect();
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
    self.graph_changed = true;
  }

  pub fn add_simple_filter(&mut self) {
    self.add_filter_node();
    self.ensure_simple_chain();
  }

  pub fn remove_simple_filter(&mut self, id: NodeId) {
    self.remove_filter_node(id);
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
    self.graph_changed = true;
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
      self.graph_changed = true;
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
    self.graph_changed = true;
  }

  fn cancel_gesture(&mut self) {
    self.gesture = Gesture::Idle;
    self.clear_cut_pending();
    self.cut_started = None;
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
  ) -> bool {
    let now = Instant::now();
    let mut changed = self.advance_animations(now);
    let theme = ui.theme();
    let falling = self.compute_falling(now);

    let pointer = ui.input().pointer;
    let pressed = ui.input().pressed;
    let down = ui.input().down;
    let secondary = ui.input().secondary;
    let secondary_down = ui.input().secondary_down;
    let secondary_released = ui.input().secondary_released;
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
    let mut palette_pick: Option<String> = None;
    let mut palette_close = false;
    let mut requested_panel: Option<NodeId> = None;
    let mut panel_close = false;
    let mut param_edits: Vec<(NodeId, String, String)> = Vec::new();
    let mut duckdb_edit_req: Option<(NodeId, String)> = None;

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
              theme.border_strong
            } else {
              theme.border
            };
            let border_w = if selected { 2.0 } else { 1.0 };
            match kind {
              NodeKind::Input => {
                let rows_cols = match file {
                  Some(info) if locale == Locale::Zh => {
                    format!(
                      "{} 行 × {} 列 · 分隔符 {}",
                      info.rows, info.cols, info.delimiter
                    )
                  }
                  Some(info) => {
                    format!(
                      "{} rows × {} cols · delim {}",
                      info.rows, info.cols, info.delimiter
                    )
                  }
                  None => t(locale, "no_file").to_string(),
                };
                let name = file
                  .map(|info| info.short_name())
                  .unwrap_or_else(|| t(locale, "no_file").to_string());
                ui.column()
                  .absolute()
                  .left(pos.0)
                  .top(pos.1)
                  .w(w)
                  .h(h)
                  .p(12)
                  .gap(6)
                  .rounded(NODE_R)
                  .bg(theme.surface)
                  .border(border_w, border)
                  .shadow_md()
                  .children(|ui| {
                    ui.row().gap(8).items_center().children(|ui| {
                      ui.badge(t(locale, "flow_input_badge")).primary();
                      ui.text(name).font_medium().text_color(theme.foreground);
                      ui.spacer();
                      ui.text("CSV").text_sm().text_color(theme.muted_foreground);
                    });
                    ui.text(rows_cols)
                      .text_sm()
                      .text_color(theme.muted_foreground);
                  });
              }
              NodeKind::Filter => {
                let ordinal = self.step_ordinal(id);
                let expression = &mut self.nodes[i].expression;
                let old_expr = expression.clone();
                let mut input_resp: Option<cpui::Response> = None;
                let mut expression_edit_clicked = false;
                ui.column()
                  .absolute()
                  .left(pos.0)
                  .top(pos.1)
                  .w(w)
                  .h(h)
                  .p(12)
                  .gap(6)
                  .rounded(NODE_R)
                  .bg(theme.surface)
                  .border(border_w, border)
                  .shadow_md()
                  .children(|ui| {
                    ui.row().gap(8).items_center().children(|ui| {
                      ui.badge(format!("{:02}", ordinal)).primary();
                      ui.text("filter").font_medium().text_color(theme.foreground);
                      ui.spacer();
                      ui.text("xan").text_sm().text_color(theme.muted_foreground);
                    });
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
                      if ui.button("ƒx").small().outline().disabled(locked).clicked() {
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
                let ordinal = self.step_ordinal(id);
                let title = self.nodes[i].command_id.clone();
                let zh = locale == Locale::Zh;
                let summary = command_summary(&self.nodes[i], zh);
                let missing = self.nodes[i].params.clone();
                let missing_required = commands::find_command(&title)
                  .map(|spec| spec.missing_required(&missing))
                  .unwrap_or_default();
                let body = if missing_required.is_empty() {
                  summary
                } else {
                  format!(
                    "{}: {}",
                    t(locale, "step_missing_params"),
                    missing_required.join(", ")
                  )
                };
                let body: String = if body.chars().count() > 26 {
                  format!("{}…", body.chars().take(26).collect::<String>())
                } else {
                  body
                };
                let mut params_btn: Option<cpui::Response> = None;
                ui.column()
                  .absolute()
                  .left(pos.0)
                  .top(pos.1)
                  .w(w)
                  .h(h)
                  .p(12)
                  .gap(6)
                  .rounded(NODE_R)
                  .bg(theme.surface)
                  .border(border_w, border)
                  .shadow_md()
                  .children(|ui| {
                    ui.row().gap(6).items_center().children(|ui| {
                      ui.badge(format!("{:02}", ordinal)).primary();
                      ui.text(title.clone())
                        .font_medium()
                        .text_color(theme.foreground);
                      ui.spacer();
                      params_btn = Some(
                        ui.button(t(locale, "params_btn"))
                          .small()
                          .outline()
                          .disabled(locked)
                          .response(),
                      );
                    });
                    ui.text(body.clone())
                      .text_sm()
                      .text_color(if missing_required.is_empty() {
                        theme.muted_foreground
                      } else {
                        theme.danger
                      });
                  });
                if let Some(resp) = params_btn {
                  control_rects.push(resp.rect());
                  if resp.clicked() {
                    requested_panel = Some(id);
                  }
                }
              }
            }
          }
        });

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

      // Command palette (above the overlay so its controls get input first).
      if self.palette_open && !locked {
        ui.stack()
          .absolute()
          .left(12.0)
          .top(12.0)
          .w(480.0)
          .children(|ui| {
            ui.card().w_fill().children(|ui| {
              ui.heading(t(locale, "palette_title"));
              let resp = ui
                .text_input(&mut self.palette_query)
                .placeholder(t(locale, "palette_placeholder"))
                .autofocus()
                .w_fill()
                .response();
              let query = self.palette_query.trim().to_lowercase();
              let matched: Vec<&CommandSpec> = commands::all_commands()
                .iter()
                .filter(|spec| {
                  query.is_empty()
                    || spec.id.to_lowercase().contains(&query)
                    || spec.name.to_lowercase().contains(&query)
                    || spec.description.to_lowercase().contains(&query)
                    || spec
                      .description_cn
                      .as_deref()
                      .is_some_and(|cn| cn.to_lowercase().contains(&query))
                    || spec.category.to_lowercase().contains(&query)
                })
                .collect();
              if resp.submitted() {
                if let Some(first) = matched.iter().find(|spec| command_runnable(spec)) {
                  palette_pick = Some(first.id.clone());
                }
              }
              if matched.is_empty() {
                ui.text(t(locale, "palette_no_match")).text_sm().muted();
              } else {
                let zh = locale == Locale::Zh;
                ui.scroll().w_fill().h(156.0).gap(4.0).children(|ui| {
                  for spec in &matched {
                    let desc = spec.description_for(zh);
                    let mut label = format!("{} · {}", spec.name, desc);
                    if !command_runnable(spec) {
                      label = format!("{} ({})", label, t(locale, "palette_native_tag"));
                    } else if spec.is_plugin() {
                      label = format!("{} ({})", label, t(locale, "palette_plugin_tag"));
                    }
                    let runnable = command_runnable(spec);
                    if ui
                      .button(label)
                      .w_fill()
                      .outline()
                      .disabled(!runnable || locked)
                      .clicked()
                    {
                      palette_pick = Some(spec.id.clone());
                    }
                  }
                });
              }
              ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text(format!(
                  "{} · {} / {}",
                  t(locale, "palette_footnote"),
                  matched.len(),
                  commands::all_commands().len()
                ))
                .text_sm()
                .muted();
                ui.spacer();
                if ui.button(t(locale, "cancel")).small().outline().clicked() {
                  palette_close = true;
                }
              });
            });
          });
      }

      // Parameter panel anchored to the right of the selected command node.
      if !self.palette_open {
        if let Some(pid) = self.panel_node {
          if let Some((command_id, pos, node_w, mut params)) = self.node_by_id(pid).and_then(|n| {
            if n.kind != NodeKind::Command {
              return None;
            }
            Some((n.command_id.clone(), n.pos, n.size().0, n.params.clone()))
          }) {
            if let Some(spec) = commands::find_command(&command_id) {
              let (nx, ny) = self.to_screen(pos);
              let panel_w = 360.0_f32.min((self.canvas_size.0 - 16.0).max(200.0));
              let panel_h = (self.canvas_size.1 - 16.0).clamp(140.0, 244.0);
              let left = (nx + node_w * self.view_zoom + 10.0)
                .clamp(8.0, (self.canvas_size.0 - panel_w - 8.0).max(8.0));
              let top = ny.clamp(8.0, (self.canvas_size.1 - panel_h - 8.0).max(8.0));
              let scroll_h = (panel_h - 92.0).max(48.0);
              let zh = locale == Locale::Zh;
              ui.stack()
                .absolute()
                .left(left)
                .top(top)
                .w(panel_w)
                .children(|ui| {
                  ui.card().w_fill().children(|ui| {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                      ui.text(spec.name.clone())
                        .font_medium()
                        .text_color(theme.foreground);
                      ui.spacer();
                      let close_resp = ui.button("×").small().outline().disabled(locked).response();
                      control_rects.push(close_resp.rect());
                      if close_resp.clicked() {
                        panel_close = true;
                      }
                    });
                    ui.text(spec.description_for(zh))
                      .text_sm()
                      .text_color(theme.muted_foreground);
                    if spec.parameters.is_empty() {
                      ui.text(t(locale, "panel_no_params"))
                        .text_sm()
                        .text_color(theme.muted_foreground);
                    } else {
                      ui.scroll().w_fill().h(scroll_h).gap(6.0).children(|ui| {
                        for param in &spec.parameters {
                          let current = params
                            .get(&param.name)
                            .cloned()
                            .unwrap_or_else(|| param.default_value());
                          let label = if param.required {
                            format!("{} *", param.name)
                          } else {
                            param.name.clone()
                          };
                          if param.is_flag() {
                            let mut checked = current == "true" || current == "1";
                            let resp = ui
                              .checkbox(&mut checked, format!("--{}", param.name))
                              .disabled(locked)
                              .response();
                            control_rects.push(resp.rect());
                            if resp.focused() {
                              editing_node = Some(pid);
                            }
                            if resp.changed() {
                              params.insert(
                                param.name.clone(),
                                if checked { "true" } else { "" }.to_string(),
                              );
                              param_edits.push((
                                pid,
                                param.name.clone(),
                                if checked { "true" } else { "" }.to_string(),
                              ));
                            }
                          } else if param.is_select() {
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
                            ui.column().w_fill().gap(2.0).children(|ui| {
                              ui.text(label.clone())
                                .text_sm()
                                .text_color(theme.muted_foreground);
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
                            });
                          } else {
                            let placeholder = if zh {
                              param
                                .description_cn
                                .clone()
                                .filter(|d| !d.is_empty())
                                .unwrap_or_else(|| param.description.clone())
                            } else {
                              param.description.clone()
                            };
                            let mut value = current;
                            ui.column().w_fill().gap(2.0).children(|ui| {
                              ui.text(label.clone())
                                .text_sm()
                                .text_color(theme.muted_foreground);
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
                              }
                            });
                          }
                        }
                      });
                    }
                  });
                });
              control_rects.push(Rect::new(
                canvas_rect.x + left,
                canvas_rect.y + top,
                panel_w,
                panel_h,
              ));
            }
          }
        }
      }
    });

    self.canvas_rect = canvas_rect;
    self.control_rects = control_rects;
    self.editing_node = editing_node;

    if let Some(id) = requested_panel {
      self.open_panel(id);
      changed = true;
    }
    if panel_close {
      self.panel_node = None;
      changed = true;
    }
    for (id, name, value) in param_edits {
      self.set_command_param(id, &name, value);
      changed = true;
    }
    if let Some((id, old_expr)) = edit_change {
      self.record_expression_undo(id, old_expr, now);
      self.graph_changed = true;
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
    let inside_canvas = pointer_local
      .map(|p| p.0 >= 0.0 && p.1 >= 0.0 && p.0 <= canvas_rect.w && p.1 <= canvas_rect.h)
      .unwrap_or(false);
    let pointer_on_control = pointer
      .map(|p| {
        self
          .control_rects
          .iter()
          .any(|r| point_in_rect(p, (r.x, r.y, r.w, r.h)))
      })
      .unwrap_or(false);

    // Keyboard shortcuts (global-ish, suppressed while node editing unless Escape/Ctrl+F).
    let has_shortcut = |shortcut: Shortcut| shortcuts.contains(&shortcut);
    let ctrl_f = has_shortcut(Shortcut::command('f'));
    let esc = keys.contains(&Key::Escape);
    let editing_text = editing_node.is_some() || external_text_focus;

    if ctrl_f && !locked {
      self.palette_open = !self.palette_open;
      if self.palette_open {
        self.palette_query.clear();
      }
      changed = true;
    }
    if esc {
      if self.palette_open {
        self.palette_open = false;
      } else if self.panel_node.is_some() {
        self.panel_node = None;
      } else if !matches!(self.gesture, Gesture::Idle) {
        self.cancel_gesture();
      }
      changed = true;
    }
    if let Some(command_id) = palette_pick {
      self.close_palette();
      self.add_command_node(&command_id);
      changed = true;
    }
    if palette_close {
      self.close_palette();
      changed = true;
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
            self.graph_changed = true;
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
          if let (Some(local), false) = (pointer_local, locked) {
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
                  self.graph_changed = true;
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
          let end = pointer_local.map(|p| self.to_flow(p)).unwrap_or(start);
          self.finish_cut(start, end, &theme, now);
          changed = true;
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
    p.rect(Rect::new(0.0, 0.0, w, h), theme.background);

    // Dot grid.
    let step = (24.0 * self.view_zoom).max(12.0);
    let dot_color = theme.border.alpha(0.55);
    let mut y = self.view_pan.1.rem_euclid(step);
    while y < h {
      let mut x = self.view_pan.0.rem_euclid(step);
      while x < w {
        p.circle((x, y), 0.8, 0.0, dot_color);
        x += step;
      }
      y += step;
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

      let mut color = theme.muted_foreground.alpha(0.72);
      let mut width = 1.6_f32;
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
      draw_arrow(p, c2s, ts, color);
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

    // Help hint (bottom-left) + zoom badge (bottom-right).
    let hint_font = Font::ui(11.0);
    let hint = t(locale, "flow_hint");
    let hint_w = p.measure(hint_font, hint);
    p.rounded(
      Rect::new(12.0, h - 30.0, hint_w + 20.0, 22.0),
      8.0,
      theme.surface.alpha(0.92),
    );
    p.text(hint_font, (22.0, h - 24.0), hint, theme.muted_foreground);
    let zoom_label = format!("{:.0}%", self.view_zoom * 100.0);
    let zw = p.measure(hint_font, &zoom_label);
    p.rounded(
      Rect::new(w - zw - 32.0, h - 30.0, zw + 20.0, 22.0),
      8.0,
      theme.surface.alpha(0.92),
    );
    p.text(
      hint_font,
      (w - zw - 22.0, h - 24.0),
      zoom_label,
      theme.muted_foreground,
    );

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
}
