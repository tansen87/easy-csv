//! Render a static replica of a filter card offscreen so that the cut
//! animation can rotate, clip and fall the card while keeping its text.

use cpui::{App, Bitmap, Context, Offscreen, Style, Theme, Ui};

use super::geometry::point_in_polygon;
use super::model::{FallingHalf, NODE_R};

pub struct CardSnapshot {
  pub width: u32,
  pub height: u32,
  /// Raw `0xAARRGGBB`, premultiplied alpha in sRGB-encoded space.
  pub pixels: Vec<u32>,
  pub card_w: f32,
  pub card_h: f32,
}

struct CardReplica {
  title: String,
  body: String,
}

fn short_expression(expression: &str) -> String {
  let trimmed = expression.trim();
  if trimmed.is_empty() {
    return "…".to_string();
  }
  let mut chars = trimmed.chars();
  let mut out: String = chars.by_ref().take(34).collect();
  if chars.next().is_some() {
    out.push('…');
  }
  out
}

impl App for CardReplica {
  fn ui(&mut self, ui: &mut Ui<'_>) {
    let theme = ui.theme();
    let chip_bg = theme.muted.mix(theme.surface, 0.35);
    let chip_border = theme.border.alpha(0.65);
    let chips: Vec<&str> = self
      .body
      .split(" · ")
      .filter(|part| !part.is_empty())
      .collect();
    let is_command = chips.len() > 1 || self.body.contains('=') || self.body.starts_with("--");
    ui.column()
      .fill()
      .p(12)
      .gap(4)
      .rounded(NODE_R)
      .bg(theme.surface)
      .border(1.0, theme.border)
      .children(|ui| {
        ui.text(self.title.clone())
          .font_medium()
          .text_size(12.5)
          .text_color(theme.foreground);
        if is_command && !chips.is_empty() {
          ui.column().w_fill().gap(3.0).children(|ui| {
            for row in chips.iter().take(4).collect::<Vec<_>>().chunks(2) {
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
                    ui.text(short_expression(chip))
                      .text_size(10.5)
                      .text_color(theme.muted_foreground);
                  });
                }
              });
            }
          });
        } else {
          ui.text(short_expression(&self.body))
            .text_size(11.5)
            .text_color(theme.foreground);
        }
      });
  }
}

/// Snapshot a step card (filter or command) at 2x for crisp text during the fall.
pub fn snapshot_step_card(
  theme: &Theme,
  index: usize,
  title: &str,
  body: &str,
  width: f32,
  height: f32,
) -> Option<CardSnapshot> {
  let mut target = Offscreen::new_transparent(width, height, 2.0).ok()?;
  let mut ctx = Context::new(theme.clone());
  let _ = index;
  let mut app = CardReplica {
    title: title.to_string(),
    body: body.to_string(),
  };
  let _ = ctx.frame(&mut target, &mut app);
  let snapshot = target.snapshot();
  if snapshot.width == 0 || snapshot.height == 0 || snapshot.pixels.is_empty() {
    return None;
  }
  Some(CardSnapshot {
    width: snapshot.width,
    height: snapshot.height,
    pixels: snapshot.pixels.clone(),
    card_w: width,
    card_h: height,
  })
}

fn sample_premul(pixels: &[u32], width: u32, height: u32, u: f32, v: f32) -> [f32; 4] {
  let max_x = width as i32 - 1;
  let max_y = height as i32 - 1;
  let fx = u * width as f32 - 0.5;
  let fy = v * height as f32 - 0.5;
  let x0 = fx.floor() as i32;
  let y0 = fy.floor() as i32;
  let tx = fx - x0 as f32;
  let ty = fy - y0 as f32;
  let mut out = [0.0_f32; 4];
  let taps = [
    (x0, y0, (1.0 - tx) * (1.0 - ty)),
    (x0 + 1, y0, tx * (1.0 - ty)),
    (x0, y0 + 1, (1.0 - tx) * ty),
    (x0 + 1, y0 + 1, tx * ty),
  ];
  for (x, y, w) in taps {
    if x < 0 || y < 0 || x > max_x || y > max_y || w == 0.0 {
      continue;
    }
    let p = pixels[(y as u32 * width + x as u32) as usize];
    let a = ((p >> 24) & 0xff) as f32;
    let r = ((p >> 16) & 0xff) as f32;
    let g = ((p >> 8) & 0xff) as f32;
    let b = (p & 0xff) as f32;
    out[0] += r * w;
    out[1] += g * w;
    out[2] += b * w;
    out[3] += a * w;
  }
  out
}

/// Render one falling half: inverse-map each screen pixel through the view,
/// the fall affine (translate + rotate about the card center), test the cut
/// polygon, and sample the premultiplied card snapshot.
#[allow(clippy::too_many_arguments)]
pub fn render_falling_half(
  snapshot: &CardSnapshot,
  polygon: &[(f32, f32)],
  node_pos: (f32, f32),
  fall_dx: f32,
  fall_dy: f32,
  fall_rotation: f32,
  opacity: f32,
  view_zoom: f32,
  view_pan: (f32, f32),
) -> Option<FallingHalf> {
  if polygon.len() < 3 || opacity <= 0.0 {
    return None;
  }
  let (nw, nh) = (snapshot.card_w, snapshot.card_h);
  let (cx, cy) = (nw / 2.0, nh / 2.0);
  let (sin, cos) = fall_rotation.to_radians().sin_cos();

  let to_screen = |lx: f32, ly: f32| -> (f32, f32) {
    let vx = lx - cx;
    let vy = ly - cy;
    let rx = vx * cos - vy * sin;
    let ry = vx * sin + vy * cos;
    let fx = node_pos.0 + cx + rx + fall_dx;
    let fy = node_pos.1 + cy + ry + fall_dy;
    (fx * view_zoom + view_pan.0, fy * view_zoom + view_pan.1)
  };

  let mut min_x = f32::INFINITY;
  let mut min_y = f32::INFINITY;
  let mut max_x = f32::NEG_INFINITY;
  let mut max_y = f32::NEG_INFINITY;
  for &(lx, ly) in polygon {
    let (sx, sy) = to_screen(lx, ly);
    if !sx.is_finite() || !sy.is_finite() {
      return None;
    }
    min_x = min_x.min(sx);
    min_y = min_y.min(sy);
    max_x = max_x.max(sx);
    max_y = max_y.max(sy);
  }
  let bx = (min_x - 1.0).floor();
  let by = (min_y - 1.0).floor();
  let bw = ((max_x + 1.0).ceil() - bx).max(1.0) as i32;
  let bh = ((max_y + 1.0).ceil() - by).max(1.0) as i32;
  if bw <= 0 || bh <= 0 || bw > 1600 || bh > 1600 {
    return None;
  }
  let (bw_u, bh_u) = (bw as u32, bh as u32);
  let mut rgba = vec![0_u8; (bw_u * bh_u * 4) as usize];
  let inv_zoom = 1.0 / view_zoom.max(0.01);

  for py in 0..bh {
    let sy = by + py as f32 + 0.5;
    let fy = (sy - view_pan.1) * inv_zoom - node_pos.1 - fall_dy - cy;
    for px in 0..bw {
      let sx = bx + px as f32 + 0.5;
      let fx = (sx - view_pan.0) * inv_zoom - node_pos.0 - fall_dx - cx;
      let lx = fx * cos + fy * sin + cx;
      let ly = -fx * sin + fy * cos + cy;
      if lx < 0.0 || ly < 0.0 || lx > nw || ly > nh {
        continue;
      }
      if !point_in_polygon((lx, ly), polygon) {
        continue;
      }
      let sample = sample_premul(
        &snapshot.pixels,
        snapshot.width,
        snapshot.height,
        lx / nw,
        ly / nh,
      );
      let a = sample[3];
      if a <= 0.5 {
        continue;
      }
      let idx = ((py as u32 * bw_u + px as u32) * 4) as usize;
      let scale = 255.0 / a;
      rgba[idx] = (sample[0] * scale).clamp(0.0, 255.0) as u8;
      rgba[idx + 1] = (sample[1] * scale).clamp(0.0, 255.0) as u8;
      rgba[idx + 2] = (sample[2] * scale).clamp(0.0, 255.0) as u8;
      rgba[idx + 3] = (a * opacity).clamp(0.0, 255.0) as u8;
    }
  }

  let bitmap = Bitmap::from_rgba(bw_u, bh_u, rgba)?;
  Some(FallingHalf {
    bitmap,
    x: bx,
    y: by,
    w: bw as f32,
    h: bh as f32,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn short_expression_truncates_with_ellipsis() {
    assert_eq!(short_expression("  "), "…");
    assert_eq!(short_expression("amount > 10"), "amount > 10");
    let long = "a".repeat(50);
    let short = short_expression(&long);
    assert!(short.ends_with('…'));
    assert_eq!(short.chars().count(), 35);
  }
}
