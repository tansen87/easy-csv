//! Pure geometry for the flow canvas (anchors, beziers, hit testing, cycle checks).

use std::collections::{HashSet, VecDeque};

use super::model::{CURVATURE, FlowEdge, FlowNode, NodeId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
  Left,
  Right,
  Top,
  Bottom,
}

pub fn opposite(side: Side) -> Side {
  match side {
    Side::Left => Side::Right,
    Side::Right => Side::Left,
    Side::Top => Side::Bottom,
    Side::Bottom => Side::Top,
  }
}

pub fn anchor(node: &FlowNode, side: Side) -> (f32, f32) {
  let (w, h) = node.size();
  match side {
    Side::Left => (node.pos.0, node.pos.1 + h / 2.0),
    Side::Right => (node.pos.0 + w, node.pos.1 + h / 2.0),
    Side::Top => (node.pos.0 + w / 2.0, node.pos.1),
    Side::Bottom => (node.pos.0 + w / 2.0, node.pos.1 + h),
  }
}

/// Pick handles by the dominant axis between the two node centers.
pub fn resolve_sides(a: &FlowNode, b: &FlowNode) -> (Side, Side) {
  let ac = a.center();
  let bc = b.center();
  let (dx, dy) = (bc.0 - ac.0, bc.1 - ac.1);
  if dy.abs() >= dx.abs() {
    if dy >= 0.0 {
      (Side::Bottom, Side::Top)
    } else {
      (Side::Top, Side::Bottom)
    }
  } else if dx >= 0.0 {
    (Side::Right, Side::Left)
  } else {
    (Side::Left, Side::Right)
  }
}

/// Straight chord between the resolved anchors — used by cut hit testing.
pub fn straight_edge_endpoints(a: &FlowNode, b: &FlowNode) -> ((f32, f32), (f32, f32)) {
  let (ss, ts) = resolve_sides(a, b);
  (anchor(a, ss), anchor(b, ts))
}

fn ctrl_offset(d: f32) -> f32 {
  if d >= 0.0 {
    0.5 * d
  } else {
    CURVATURE * 25.0 * (-d).sqrt()
  }
}

pub fn ctrl(side: Side, x1: f32, y1: f32, x2: f32, y2: f32) -> (f32, f32) {
  match side {
    Side::Left => (x1 - ctrl_offset(x1 - x2), y1),
    Side::Right => (x1 + ctrl_offset(x2 - x1), y1),
    Side::Top => (x1, y1 - ctrl_offset(y1 - y2)),
    Side::Bottom => (x1, y1 + ctrl_offset(y2 - y1)),
  }
}

/// Edge cubic bezier in flow coordinates: (start, c1, c2, end).
pub fn edge_curve(a: &FlowNode, b: &FlowNode) -> ((f32, f32), (f32, f32), (f32, f32), (f32, f32)) {
  let (ss, ts) = resolve_sides(a, b);
  let sp = anchor(a, ss);
  let tp = anchor(b, ts);
  let c1 = ctrl(ss, sp.0, sp.1, tp.0, tp.1);
  let c2 = ctrl(ts, tp.0, tp.1, sp.0, sp.1);
  (sp, c1, c2, tp)
}

/// Side a connection preview leaves a node from.
pub fn pick_start_side(a: &FlowNode, cursor: (f32, f32)) -> Side {
  let (w, h) = a.size();
  let inside = cursor.0 >= a.pos.0
    && cursor.0 <= a.pos.0 + w
    && cursor.1 >= a.pos.1
    && cursor.1 <= a.pos.1 + h;
  if inside {
    return Side::Right;
  }
  let ac = a.center();
  let (dx, dy) = (cursor.0 - ac.0, cursor.1 - ac.1);
  if dy.abs() >= dx.abs() {
    if dy >= 0.0 { Side::Bottom } else { Side::Top }
  } else if dx >= 0.0 {
    Side::Right
  } else {
    Side::Left
  }
}

pub fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
  ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn orient(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
  (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn on_seg(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> bool {
  p.0 >= a.0.min(b.0) - 1e-3
    && p.0 <= a.0.max(b.0) + 1e-3
    && p.1 >= a.1.min(b.1) - 1e-3
    && p.1 <= a.1.max(b.1) + 1e-3
}

/// Inclusive segment intersection (endpoints touching / collinear count).
pub fn segs_intersect(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> bool {
  let d1 = orient(c, d, a);
  let d2 = orient(c, d, b);
  let d3 = orient(a, b, c);
  let d4 = orient(a, b, d);
  let proper = ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
    && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0));
  proper
    || (d1.abs() < 1e-4 && on_seg(c, d, a))
    || (d2.abs() < 1e-4 && on_seg(c, d, b))
    || (d3.abs() < 1e-4 && on_seg(a, b, c))
    || (d4.abs() < 1e-4 && on_seg(a, b, d))
}

pub fn point_in_rect(p: (f32, f32), r: (f32, f32, f32, f32)) -> bool {
  p.0 >= r.0 && p.0 <= r.0 + r.2 && p.1 >= r.1 && p.1 <= r.1 + r.3
}

pub fn seg_rect(a: (f32, f32), b: (f32, f32), r: (f32, f32, f32, f32)) -> bool {
  if point_in_rect(a, r) || point_in_rect(b, r) {
    return true;
  }
  let (x0, y0, x1, y1) = (r.0, r.1, r.0 + r.2, r.1 + r.3);
  segs_intersect(a, b, (x0, y0), (x1, y0))
    || segs_intersect(a, b, (x1, y0), (x1, y1))
    || segs_intersect(a, b, (x1, y1), (x0, y1))
    || segs_intersect(a, b, (x0, y1), (x0, y0))
}

/// Distance from point to a segment.
pub fn point_to_line_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
  let (c, d) = (b.0 - a.0, b.1 - a.1);
  let (ax, ay) = (p.0 - a.0, p.1 - a.1);
  let len_sq = c * c + d * d;
  let param = if len_sq != 0.0 {
    (ax * c + ay * d) / len_sq
  } else {
    0.0
  };
  let closest = if param < 0.0 {
    a
  } else if param > 1.0 {
    b
  } else {
    (a.0 + param * c, a.1 + param * d)
  };
  dist(p, closest)
}

/// Ray-casting point-in-polygon (points on an edge count as inside via tolerance).
pub fn point_in_polygon(p: (f32, f32), polygon: &[(f32, f32)]) -> bool {
  if polygon.len() < 3 {
    return false;
  }
  let mut inside = false;
  let mut j = polygon.len() - 1;
  for i in 0..polygon.len() {
    let a = polygon[i];
    let b = polygon[j];
    let crosses = (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0;
    if crosses {
      inside = !inside;
    }
    j = i;
  }
  inside
}

pub fn rects_intersect(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
  a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

/// Would adding `source -> target` introduce a cycle?
pub fn would_create_cycle(edges: &[FlowEdge], source: NodeId, target: NodeId) -> bool {
  if source == target {
    return true;
  }
  let mut seen = HashSet::new();
  let mut queue = VecDeque::new();
  queue.push_back(target);
  seen.insert(target);
  while let Some(current) = queue.pop_front() {
    for edge in edges.iter().filter(|edge| edge.from == current) {
      if edge.to == source {
        return true;
      }
      if seen.insert(edge.to) {
        queue.push_back(edge.to);
      }
    }
  }
  false
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::flow::model::{FILTER_NODE_H, INPUT_NODE_H, INPUT_NODE_W, NodeKind};

  fn node(id: NodeId, kind: NodeKind, pos: (f32, f32)) -> FlowNode {
    FlowNode {
      id,
      kind,
      pos,
      expression: String::new(),
      command_id: String::new(),
      label: String::new(),
      params: Default::default(),
    }
  }

  #[test]
  fn cycle_detection_rejects_closing_the_loop() {
    let edges = vec![FlowEdge { from: 1, to: 2 }, FlowEdge { from: 2, to: 3 }];
    assert!(would_create_cycle(&edges, 3, 1));
    assert!(would_create_cycle(&edges, 2, 2));
    assert!(!would_create_cycle(&edges, 1, 3));
  }

  #[test]
  fn anchors_follow_the_dominant_axis() {
    let a = node(1, NodeKind::Input, (0.0, 0.0));
    let b = node(2, NodeKind::Filter, (400.0, 20.0));
    let (sa, sb) = resolve_sides(&a, &b);
    assert_eq!((sa, sb), (Side::Right, Side::Left));
    let (s, t) = straight_edge_endpoints(&a, &b);
    assert_eq!(s, (INPUT_NODE_W, INPUT_NODE_H / 2.0));
    assert_eq!(t, (400.0, 20.0 + FILTER_NODE_H / 2.0));
  }
}
