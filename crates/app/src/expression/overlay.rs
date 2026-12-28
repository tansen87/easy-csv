//! Foreground syntax-coloring overlay for CPUI text inputs (pattern ported from
//! mysql2csv): CPUI 0.4 text inputs only draw one text color, so the editor
//! keeps an unframed textarea for editing and paints colored tokens on a
//! passive `custom_area` above it, using the caret rect to align scrolling.

use std::ops::Range;

use cpui::{Color, Font, Frame, Rect, TextDirection, Theme};

use super::duckdb::{SqlTokenKind, tokenize_sql};
use super::{TokenKind, tokenize};

pub const SQL_PAINT_TAG: u32 = 0x4553_514c;
pub const EXPR_PAINT_TAG: u32 = 0x4553_5850;

#[derive(Clone)]
pub struct SyntaxPaint {
  pub text: String,
  pub caret: usize,
  pub anchor: usize,
  pub caret_rect: Rect,
  pub focused: bool,
  pub font_size: f32,
  pub background: Color,
  pub foreground: Color,
  pub keyword: Color,
  pub function: Color,
  pub string: Color,
  pub number: Color,
  pub operator: Color,
  pub comment: Color,
  pub column: Color,
  pub selection: Color,
  pub accent: Color,
}

#[derive(Clone, Copy)]
pub struct SyntaxColors {
  pub keyword: Color,
  pub function: Color,
  pub string: Color,
  pub number: Color,
  pub operator: Color,
  pub comment: Color,
  pub column: Color,
}

fn dark_progress(theme: &Theme) -> f32 {
  const LIGHT_SURFACE_R: f32 = 0xFF as f32 / 255.0;
  const DARK_SURFACE_R: f32 = 0x23 as f32 / 255.0;
  ((LIGHT_SURFACE_R - theme.surface.r) / (LIGHT_SURFACE_R - DARK_SURFACE_R)).clamp(0.0, 1.0)
}

impl SyntaxColors {
  pub fn from_theme(theme: &Theme) -> Self {
    let d = dark_progress(theme);
    let mix = |light: u32, dark: u32| Color::hex(light).mix(Color::hex(dark), d);
    SyntaxColors {
      // v0.8.10 `--syntax-*` oklch tokens converted to sRGB hex.
      keyword: mix(0x764297, 0xcfa1f1),
      function: mix(0x1f689d, 0x86beee),
      string: mix(0x3b723e, 0x8aca8b),
      number: mix(0xa35e16, 0xefa464),
      operator: mix(0x147175, 0x6fc1c5),
      comment: mix(0x6d7277, 0x82878c),
      column: mix(0x886116, 0xe0b771),
    }
  }
}

fn rows_of(text: &str) -> Vec<(usize, usize)> {
  let mut rows = Vec::new();
  let mut start = 0;
  for (at, byte) in text.bytes().enumerate() {
    if byte == b'\n' {
      rows.push((start, at));
      start = at + 1;
    }
  }
  rows.push((start, text.len()));
  rows
}

fn caret_row_of(rows: &[(usize, usize)], caret: usize) -> usize {
  rows
    .iter()
    .position(|&(a, b)| caret >= a && caret <= b)
    .unwrap_or(rows.len().saturating_sub(1))
}

fn baseline_in(metrics: &cpui::Metrics, line: f32) -> f32 {
  if metrics.cap_height > 0.0 {
    (line + metrics.cap_height) / 2.0
  } else {
    (line - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent
  }
}

fn round_half_up(v: f32) -> f32 {
  let floor = v.floor();
  if v - floor >= 0.5 { floor + 1.0 } else { floor }
}

fn paint_with_tokens(
  frame: &mut Frame<'_>,
  area: Rect,
  p: &SyntaxPaint,
  tokens: &[(Range<usize>, Color)],
) {
  let text = p.text.as_str();
  let face = Font::mono(p.font_size);
  let metrics = frame.metrics(face);
  let line = (metrics.ascent + metrics.descent).ceil();
  let advance = (p.font_size * 1.5).max(line).round();
  let dir = TextDirection::Ltr;
  let scale = frame.scale();
  let clip = area;

  frame.rect_clipped(area, 0.0, p.background, clip);

  let rows = rows_of(text);
  let caret = p.caret.min(text.len());
  let caret_row = caret_row_of(&rows, caret);
  let (line_start, _) = rows[caret_row];
  let caret_x = frame.measure_line(face, &text[line_start..caret.max(line_start)], dir);
  let scroll_x = area.x + caret_x - p.caret_rect.x;
  let scroll_y = area.y + caret_row as f32 * advance - p.caret_rect.y;

  let sel_lo = p.caret.min(p.anchor);
  let sel_hi = p.caret.max(p.anchor);
  let baseline_in = baseline_in(&metrics, line);

  for (index, &(a, b)) in rows.iter().enumerate() {
    let top = area.y + index as f32 * advance - scroll_y;
    if top + line < clip.y || top > clip.bottom() {
      continue;
    }
    let row = &text[a..b];
    let x0 = area.x - scroll_x;
    let baseline = round_half_up((top + baseline_in) * scale) / scale;

    let lo = sel_lo.max(a);
    let hi = sel_hi.min(b);
    if sel_lo < sel_hi && lo < hi {
      let x1 = x0 + frame.measure_line(face, &row[..lo - a], dir);
      let x2 = x0 + frame.measure_line(face, &row[..hi - a], dir);
      frame.rect_clipped(Rect::new(x1, top, x2 - x1, line), 0.0, p.selection, clip);
    }

    let mut token = tokens.partition_point(|(range, _)| range.end <= a);
    let mut pos = a;
    while pos < b {
      while token < tokens.len() && tokens[token].0.end <= pos {
        token += 1;
      }
      let (end, color) = match tokens.get(token) {
        Some((range, color)) if range.start <= pos => (range.end.min(b), *color),
        Some((range, _)) => (range.start.min(b), p.foreground),
        None => (b, p.foreground),
      };
      if end <= pos {
        break;
      }
      let x = x0 + frame.measure_line(face, &row[..pos - a], dir);
      frame.text_line_in(
        face,
        (x, baseline),
        (row, pos - a..end - a),
        dir,
        color,
        clip,
      );
      pos = end;
    }
  }

  if p.focused {
    let bar = Rect::new(p.caret_rect.x, p.caret_rect.y, 1.5, line);
    frame.rect_clipped(bar, 0.0, p.accent, clip);
  }
}

pub fn paint_sql_overlay(frame: &mut Frame<'_>, area: Rect, p: &SyntaxPaint) {
  let colors = SyntaxColors {
    keyword: p.keyword,
    function: p.function,
    string: p.string,
    number: p.number,
    operator: p.operator,
    comment: p.comment,
    column: p.column,
  };
  let tokens: Vec<(Range<usize>, Color)> = tokenize_sql(&p.text)
    .into_iter()
    .filter_map(|token| {
      let color = match token.kind {
        SqlTokenKind::Keyword => colors.keyword,
        SqlTokenKind::Function => colors.function,
        SqlTokenKind::String => colors.string,
        SqlTokenKind::Number => colors.number,
        SqlTokenKind::Operator => colors.operator,
        SqlTokenKind::Comment => colors.comment,
        SqlTokenKind::Column => colors.column,
        _ => return None,
      };
      Some((token.start..token.end, color))
    })
    .collect();
  paint_with_tokens(frame, area, p, &tokens);
}

pub fn paint_expression_overlay(frame: &mut Frame<'_>, area: Rect, p: &SyntaxPaint) {
  let colors = SyntaxColors {
    keyword: p.keyword,
    function: p.function,
    string: p.string,
    number: p.number,
    operator: p.operator,
    comment: p.comment,
    column: p.column,
  };
  let tokens: Vec<(Range<usize>, Color)> = tokenize(&p.text)
    .into_iter()
    .filter_map(|token| {
      let color = match token.kind {
        TokenKind::Keyword => colors.keyword,
        TokenKind::Function => colors.function,
        TokenKind::String => colors.string,
        TokenKind::Number => colors.number,
        TokenKind::Operator => colors.operator,
        TokenKind::Comment => colors.comment,
        TokenKind::Column => colors.column,
        _ => return None,
      };
      Some((token.start..token.end, color))
    })
    .collect();
  paint_with_tokens(frame, area, p, &tokens);
}

pub fn build_paint(
  text: String,
  caret: usize,
  anchor: usize,
  caret_rect: Rect,
  focused: bool,
  theme: &Theme,
) -> SyntaxPaint {
  let colors = SyntaxColors::from_theme(theme);
  SyntaxPaint {
    text,
    caret,
    anchor,
    caret_rect,
    focused,
    font_size: theme.font_size,
    background: theme.background,
    foreground: theme.foreground,
    keyword: colors.keyword,
    function: colors.function,
    string: colors.string,
    number: colors.number,
    operator: colors.operator,
    comment: colors.comment,
    column: colors.column,
    selection: theme.selection,
    accent: theme.accent,
  }
}
