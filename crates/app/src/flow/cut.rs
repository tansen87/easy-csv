//! Cut geometry, falling vectors and the tapered katana blade.

use cpui::{Color, FillRule, Painter, Path};

pub const GLINT_LENGTH: f32 = 56.0;
pub const TAIL_WIDTH: f32 = 1.0;
pub const HEAD_WIDTH: f32 = 9.0;
pub const TIP_LENGTH: f32 = 18.0;
pub const TIP_BELLY_ALONG: f32 = 6.0;
pub const TIP_BELLY_OFFSET: f32 = 7.2;

pub struct FallVector {
  pub dx: f32,
  pub dy: f32,
  pub rotation: f32,
}

/// `getCutIntersectionPoints`: two intersections between the line and the rect
/// (node-local coordinates).
pub fn cut_intersection_points(
  s: (f32, f32),
  e: (f32, f32),
  rw: f32,
  rh: f32,
) -> Option<((f32, f32), (f32, f32))> {
  let (dx, dy) = (e.0 - s.0, e.1 - s.1);
  if dx.abs() < 1e-10 && dy.abs() < 1e-10 {
    return None;
  }
  let edges = [
    ((0.0, 0.0), (rw, 0.0)),
    ((rw, 0.0), (rw, rh)),
    ((0.0, rh), (rw, rh)),
    ((0.0, 0.0), (0.0, rh)),
  ];
  let mut pts: Vec<(f32, f32)> = Vec::new();
  for ((x1, y1), (x2, y2)) in edges {
    let (ex, ey) = (x2 - x1, y2 - y1);
    let denom = dx * ey - dy * ex;
    if denom.abs() < 1e-10 {
      continue;
    }
    let t = ((x1 - s.0) * ey - (y1 - s.1) * ex) / denom;
    let u = ((x1 - s.0) * dy - (y1 - s.1) * dx) / denom;
    if (-0.001..=1.001).contains(&t) && (-0.001..=1.001).contains(&u) {
      let px = (s.0 + t * dx).clamp(0.0, rw);
      let py = (s.1 + t * dy).clamp(0.0, rh);
      if !pts
        .iter()
        .any(|p| (p.0 - px).abs() < 2.0 && (p.1 - py).abs() < 2.0)
      {
        pts.push((px, py));
      }
    }
  }
  if pts.len() >= 2 {
    Some((pts[0], pts[1]))
  } else if pts.len() == 1 {
    let p = pts[0];
    let corners = [(0.0, 0.0), (rw, 0.0), (rw, rh), (0.0, rh)];
    let nearest = *corners
      .iter()
      .min_by(|a, b| {
        let da = (a.0 - p.0).powi(2) + (a.1 - p.1).powi(2);
        let db = (b.0 - p.0).powi(2) + (b.1 - p.1).powi(2);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
      })
      .unwrap();
    Some((p, nearest))
  } else {
    None
  }
}

/// Split the rect into two polygons along the cut. Corners and intersections
/// are ordered around the rect center (avoids the bow-tie self-intersection
/// seen when ordering around p1 for axis-aligned cuts).
pub fn generate_cut_polygons(
  p1: (f32, f32),
  p2: (f32, f32),
  rw: f32,
  rh: f32,
) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
  let line_dx = p2.0 - p1.0;
  let line_dy = p2.1 - p1.1;
  let mut side_a = Vec::new();
  let mut side_b = Vec::new();
  for corner in [(0.0, 0.0), (rw, 0.0), (rw, rh), (0.0, rh)] {
    let c = line_dx * (corner.1 - p1.1) - line_dy * (corner.0 - p1.0);
    if c >= 0.0 {
      side_a.push(corner);
    } else {
      side_b.push(corner);
    }
  }
  let build = |side: Vec<(f32, f32)>| -> Vec<(f32, f32)> {
    if side.is_empty() {
      return Vec::new();
    }
    let mut points = side;
    points.push(p1);
    points.push(p2);
    let mut unique: Vec<(f32, f32)> = Vec::new();
    for pt in points {
      if !unique.iter().any(|u| (u.0 - pt.0).hypot(u.1 - pt.1) < 0.5) {
        unique.push(pt);
      }
    }
    let (cx, cy) = (rw / 2.0, rh / 2.0);
    unique.sort_by(|a, b| {
      let aa = (a.1 - cy).atan2(a.0 - cx);
      let bb = (b.1 - cy).atan2(b.0 - cx);
      aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
    });
    unique
  };
  (build(side_a), build(side_b))
}

/// `calculateFallVector`: 70% gravity + 30% cut direction, rotation ±30°.
pub fn calculate_fall_vector(a: (f32, f32), b: (f32, f32)) -> FallVector {
  let mut cut_dx = b.0 - a.0;
  let mut cut_dy = b.1 - a.1;
  let len = (cut_dx * cut_dx + cut_dy * cut_dy).sqrt();
  if len > 0.0 {
    cut_dx /= len;
    cut_dy /= len;
  }
  let fdx = cut_dx * 0.3 * 120.0;
  let fdy = (0.7 + cut_dy * 0.3) * 200.0;
  let angle = cut_dx.atan2(1.0).to_degrees();
  let rotation = (angle * 0.5).clamp(-30.0, 30.0);
  FallVector {
    dx: fdx,
    dy: fdy,
    rotation,
  }
}

/// CSS `cubic-bezier(0.45, 0, 0.85, 0.4)` used by `cut-part-fall`.
pub fn fall_ease(x: f32) -> f32 {
  let (x1, y1, x2, y2) = (0.45_f32, 0.0_f32, 0.85_f32, 0.4_f32);
  let bx = |u: f32| 3.0 * (1.0 - u).powi(2) * u * x1 + 3.0 * (1.0 - u) * u * u * x2 + u.powi(3);
  let by = |u: f32| 3.0 * (1.0 - u).powi(2) * u * y1 + 3.0 * (1.0 - u) * u * u * y2 + u.powi(3);
  let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
  for _ in 0..24 {
    let mid = (lo + hi) / 2.0;
    if bx(mid) < x {
      lo = mid;
    } else {
      hi = mid;
    }
  }
  by((lo + hi) / 2.0)
}

/// Computes the falling progress (0..1) and opacity for the 740ms animation.
/// First 12% of the timeline holds the halves in place.
pub fn fall_state(elapsed_ms: f32) -> (f32, f32) {
  let raw = (elapsed_ms / super::model::NODE_FALL_MS).clamp(0.0, 1.0);
  if raw <= super::model::HOLD_RATIO {
    (0.0, 1.0)
  } else {
    let local = (raw - super::model::HOLD_RATIO) / (1.0 - super::model::HOLD_RATIO);
    (fall_ease(local), (1.0 - local).clamp(0.0, 1.0))
  }
}

pub fn poly_path(pts: &[(f32, f32)]) -> Path {
  let mut path = Path::new();
  if let Some((x, y)) = pts.first() {
    path.move_to(*x, *y);
    for &(x, y) in &pts[1..] {
      path.line_to(x, y);
    }
    path.close();
  }
  path
}

/// A tapered band, thin at `a` and wide at `b`.
fn ribbon(a: (f32, f32), b: (f32, f32), wa: f32, wb: f32) -> [(f32, f32); 4] {
  let (dx, dy) = (b.0 - a.0, b.1 - a.1);
  let len = (dx * dx + dy * dy).sqrt().max(0.001);
  let (nx, ny) = (-dy / len, dx / len);
  let plus = |p: (f32, f32), w: f32| (p.0 + nx * w / 2.0, p.1 + ny * w / 2.0);
  let minus = |p: (f32, f32), w: f32| (p.0 - nx * w / 2.0, p.1 - ny * w / 2.0);
  [plus(a, wa), plus(b, wb), minus(b, wb), minus(a, wa)]
}

/// Straight tapered katana blade (mirrors CutVisualization.tsx): 1px tail →
/// 9px head, core from 52%, 56px glint sweeping once, curved tip at pointer.
pub fn draw_katana(
  p: &mut Painter<'_>,
  start: (f32, f32),
  end: (f32, f32),
  alpha: f32,
  sweep: f32,
) {
  let (dx, dy) = (end.0 - start.0, end.1 - start.1);
  let length = (dx * dx + dy * dy).sqrt();
  if length < 1.0 {
    return;
  }
  let (dir_x, dir_y) = (dx / length, dy / length);
  let (normal_x, normal_y) = (-dir_y, dir_x);
  let tip_len = TIP_LENGTH.min(length * 0.35);
  let head_base = (end.0 - dir_x * tip_len, end.1 - dir_y * tip_len);
  let half_head = HEAD_WIDTH / 2.0;
  let tip_left = (
    head_base.0 + normal_x * half_head,
    head_base.1 + normal_y * half_head,
  );
  let tip_right = (
    head_base.0 - normal_x * half_head,
    head_base.1 - normal_y * half_head,
  );
  let belly = (
    end.0 - dir_x * TIP_BELLY_ALONG + normal_x * TIP_BELLY_OFFSET,
    end.1 - dir_y * TIP_BELLY_ALONG + normal_y * TIP_BELLY_OFFSET,
  );

  let ink = p.theme().foreground;
  let body = ribbon(start, head_base, TAIL_WIDTH, HEAD_WIDTH);
  p.fill_path(
    &poly_path(&body),
    FillRule::NonZero,
    ink.alpha(0.62 * alpha),
  );

  let core_start = (
    start.0 + (end.0 - start.0) * 0.52,
    start.1 + (end.1 - start.1) * 0.52,
  );
  let core = ribbon(core_start, head_base, 0.4, 3.6);
  p.fill_path(&poly_path(&core), FillRule::NonZero, ink.alpha(alpha));

  let glint_len = GLINT_LENGTH.min(length * 0.45);
  let glint_t = (glint_len / length).max((sweep * (1.0 + glint_len / length)).min(1.0));
  let glint_head = (
    start.0 + (end.0 - start.0) * glint_t,
    start.1 + (end.1 - start.1) * glint_t,
  );
  let tail_t = glint_t - glint_len / length;
  let glint_tail = (
    start.0 + (end.0 - start.0) * tail_t,
    start.1 + (end.1 - start.1) * tail_t,
  );
  let glint = ribbon(glint_tail, glint_head, 0.0, 3.0);
  let bg = p.theme().background;
  let dark = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b < 0.5;
  let glint_color = if dark {
    Color::hex(0xDCE8FF)
  } else {
    Color::hex(0x9FBFFF)
  };
  p.fill_path(
    &poly_path(&glint),
    FillRule::NonZero,
    glint_color.alpha(0.8 * alpha),
  );

  let mut tip_path = Path::new();
  tip_path.move_to(tip_left.0, tip_left.1);
  tip_path.quad_to(belly.0, belly.1, end.0, end.1);
  tip_path.line_to(tip_right.0, tip_right.1);
  tip_path.close();
  p.fill_path(&tip_path, FillRule::NonZero, ink.alpha(alpha));
}

/// Rounded rect outline path for pending-node highlight.
pub fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
  let r = r.min(w / 2.0).min(h / 2.0);
  let mut p = Path::new();
  p.move_to(x + r, y);
  p.line_to(x + w - r, y);
  p.quad_to(x + w, y, x + w, y + r);
  p.line_to(x + w, y + h - r);
  p.quad_to(x + w, y + h, x + w - r, y + h);
  p.line_to(x + r, y + h);
  p.quad_to(x, y + h, x, y + h - r);
  p.line_to(x, y + r);
  p.quad_to(x, y, x + r, y);
  p.close();
  p
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::flow::geometry::point_in_polygon;

  #[test]
  fn vertical_center_cut_produces_two_clean_rectangles() {
    let (a, b) = generate_cut_polygons((105.0, 0.0), (105.0, 104.0), 210.0, 104.0);
    assert_eq!(a.len(), 4);
    assert_eq!(b.len(), 4);
    // Every polygon corner keeps its area; a bow-tie would have zero/negative area.
    let area = |poly: &[(f32, f32)]| -> f32 {
      let mut sum = 0.0;
      for i in 0..poly.len() {
        let (x1, y1) = poly[i];
        let (x2, y2) = poly[(i + 1) % poly.len()];
        sum += x1 * y2 - x2 * y1;
      }
      (sum / 2.0).abs()
    };
    assert!((area(&a) - 105.0 * 104.0).abs() < 0.01);
    assert!((area(&b) - 105.0 * 104.0).abs() < 0.01);
    assert!(point_in_polygon((20.0, 50.0), &a) || point_in_polygon((20.0, 50.0), &b));
    assert!(!(point_in_polygon((20.0, 50.0), &a) && point_in_polygon((20.0, 50.0), &b)));
  }

  #[test]
  fn fall_vector_and_easing_are_sane() {
    let v = calculate_fall_vector((0.0, 0.0), (0.0, 100.0));
    assert_eq!(v.dx, 0.0);
    assert!((v.dy - 200.0).abs() < 0.01);
    assert_eq!(v.rotation, 0.0);
    assert!(fall_ease(0.0).abs() < 1e-4);
    assert!((fall_ease(1.0) - 1.0).abs() < 0.01);
    assert_eq!(fall_state(0.0), (0.0, 1.0));
    assert_eq!(fall_state(740.0).1, 0.0);
  }
}
