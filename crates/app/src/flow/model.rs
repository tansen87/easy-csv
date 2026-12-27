use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use cpui::Bitmap;
use easycsv_core::pipeline::PipelineCommand;

use super::snapshot::CardSnapshot;

pub type NodeId = u64;

pub const INPUT_NODE_W: f32 = 500.0;
pub const INPUT_NODE_H: f32 = 236.0;
pub const FILTER_NODE_W: f32 = 220.0;
pub const FILTER_NODE_H: f32 = 88.0;
pub const NODE_R: f32 = 10.0;
pub const CURVATURE: f32 = 0.25;
pub const MIN_ZOOM: f32 = 0.45;
pub const MAX_ZOOM: f32 = 1.8;

pub const CUT_EDGE_PROXIMITY: f32 = 20.0;
pub const SWEEP_MS: f32 = 380.0;
pub const CLOSE_MS: f32 = 220.0;
pub const EDGE_FADE_MS: f32 = 200.0;
pub const NODE_FALL_MS: f32 = 740.0;
pub const HOLD_RATIO: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
  Input,
  Filter,
  Command,
}

#[derive(Clone, Debug)]
pub struct FlowNode {
  pub id: NodeId,
  pub kind: NodeKind,
  /// Flow coordinates of the card's top-left corner.
  pub pos: (f32, f32),
  /// Filter expression (kept for simple mode / legacy filter nodes).
  pub expression: String,
  /// Command id from `easycsv_core::commands` when `kind == Command`.
  pub command_id: String,
  /// Optional user-renamed step title (falls back to the command name).
  pub label: String,
  /// Parameter values keyed by `ParamSpec::name` (flags store `"true"` / `""`).
  pub params: BTreeMap<String, String>,
}

impl FlowNode {
  pub fn input(id: NodeId, pos: (f32, f32)) -> Self {
    FlowNode {
      id,
      kind: NodeKind::Input,
      pos,
      expression: String::new(),
      command_id: String::new(),
      label: String::new(),
      params: BTreeMap::new(),
    }
  }

  pub fn filter(id: NodeId, pos: (f32, f32)) -> Self {
    FlowNode {
      id,
      kind: NodeKind::Filter,
      pos,
      expression: String::new(),
      command_id: String::new(),
      label: String::new(),
      params: BTreeMap::new(),
    }
  }

  pub fn command(id: NodeId, pos: (f32, f32), spec: &easycsv_core::commands::CommandSpec) -> Self {
    FlowNode {
      id,
      kind: NodeKind::Command,
      pos,
      expression: String::new(),
      command_id: spec.id.clone(),
      label: String::new(),
      params: spec.default_params(),
    }
  }

  /// Title shown on the step card: user label when set, otherwise command name.
  pub fn display_title(&self) -> String {
    if !self.label.trim().is_empty() {
      self.label.trim().to_string()
    } else if self.kind == NodeKind::Command {
      easycsv_core::commands::find_command(&self.command_id)
        .map(|spec| spec.name.clone())
        .unwrap_or_else(|| self.command_id.clone())
    } else {
      self.command_name().to_string()
    }
  }

  pub fn is_step(&self) -> bool {
    self.kind != NodeKind::Input
  }

  pub fn command_name(&self) -> &str {
    match self.kind {
      NodeKind::Input => "",
      NodeKind::Filter => "filter",
      NodeKind::Command => &self.command_id,
    }
  }

  pub fn size(&self) -> (f32, f32) {
    match self.kind {
      NodeKind::Input => (INPUT_NODE_W, INPUT_NODE_H),
      NodeKind::Filter | NodeKind::Command => (FILTER_NODE_W, FILTER_NODE_H),
    }
  }

  pub fn center(&self) -> (f32, f32) {
    let (w, h) = self.size();
    (self.pos.0 + w / 2.0, self.pos.1 + h / 2.0)
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct FlowEdge {
  pub from: NodeId,
  pub to: NodeId,
}

#[derive(Clone, Debug)]
pub struct GraphSnapshot {
  pub nodes: Vec<FlowNode>,
  pub edges: Vec<FlowEdge>,
}

pub fn is_valid_variable_name(name: &str) -> bool {
  let mut chars = name.chars();
  match chars.next() {
    Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
    _ => return false,
  }
  chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Extract distinct `{{name}}` placeholders in order of appearance. Names follow
/// the legacy grammar `[A-Za-z_][A-Za-z0-9_]*`; malformed braces are skipped.
pub fn extract_placeholders(value: &str) -> Vec<String> {
  let mut names = Vec::new();
  let mut rest = value;
  let mut offset = 0usize;
  while let Some(rel_start) = rest.find("{{") {
    let start = offset + rel_start;
    let after_open = start + 2;
    let Some(rel_end) = value[after_open..].find("}}") else {
      break;
    };
    let end = after_open + rel_end;
    let name = value[after_open..end].trim();
    if is_valid_variable_name(name) && !names.iter().any(|existing| existing == name) {
      names.push(name.to_string());
    }
    offset = end + 2;
    if offset >= value.len() {
      break;
    }
    rest = &value[offset..];
  }
  names
}

/// Replace `{{name}}` placeholders with values; unknown names are left as-is
/// (mirrors `src/utils/params.ts::resolveValue`).
pub fn resolve_placeholders(value: &str, values: &BTreeMap<String, String>) -> String {
  if values.is_empty() || !value.contains("{{") {
    return value.to_string();
  }
  let mut out = String::with_capacity(value.len());
  let mut cursor = 0usize;
  while let Some(rel_start) = value[cursor..].find("{{") {
    let start = cursor + rel_start;
    let after_open = start + 2;
    let Some(rel_end) = value[after_open..].find("}}") else {
      break;
    };
    let end = after_open + rel_end;
    out.push_str(&value[cursor..start]);
    let name = value[after_open..end].trim();
    if let Some(replacement) = values
      .get(name)
      .filter(|replacement| !replacement.is_empty())
    {
      out.push_str(replacement);
    } else {
      out.push_str(&value[start..end + 2]);
    }
    cursor = end + 2;
  }
  out.push_str(&value[cursor..]);
  out
}

/// One executable step resolved from a canvas node, in pipeline order.
#[derive(Clone, Debug)]
pub struct StepCommand {
  pub node_id: NodeId,
  pub command_id: String,
  pub missing_required: Vec<String>,
  pub command: PipelineCommand,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
  #[default]
  Pan,
  Marquee,
}

#[derive(Clone, Debug, Default)]
pub enum Gesture {
  #[default]
  Idle,
  DragNodes {
    primary: NodeId,
    start_pointer: (f32, f32),
    origins: Vec<(NodeId, (f32, f32))>,
    undo_before: GraphSnapshot,
    moved: bool,
  },
  Pan {
    start_pointer: (f32, f32),
    start_pan: (f32, f32),
  },
  Marquee {
    start_flow: (f32, f32),
    cur_flow: (f32, f32),
    additive: bool,
    base: HashSet<NodeId>,
  },
  Connect {
    from: NodeId,
  },
  /// Cutting is a straight line from the start point to the current pointer.
  Cut {
    start: (f32, f32),
  },
}

/// The blade fading out for 220ms after release.
pub struct ClosingCut {
  pub start: (f32, f32),
  pub end: (f32, f32),
  pub started: Instant,
}

#[derive(Clone)]
pub struct CutPart {
  pub node_id: NodeId,
  /// Local polygon in node flow coordinates (0..width, 0..height).
  pub polygon: Vec<(f32, f32)>,
  pub fall_dx: f32,
  pub fall_dy: f32,
  pub fall_rotation: f32,
}

pub struct CutAnim {
  pub started: Instant,
  pub hit_nodes: Vec<NodeId>,
  pub hit_edges: Vec<FlowEdge>,
  pub parts: Vec<CutPart>,
  pub snapshots: HashMap<NodeId, CardSnapshot>,
  pub edges_removed: bool,
  pub nodes_removed: bool,
}

/// A rotated + polygon-clipped card half, ready to draw with `ui.image`.
pub struct FallingHalf {
  pub bitmap: Bitmap,
  pub x: f32,
  pub y: f32,
  pub w: f32,
  pub h: f32,
}
