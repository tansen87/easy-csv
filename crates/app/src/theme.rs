//! Easy CSV theme mapped onto CPUI 0.4.3 `Theme` tokens.
//!
//! Values mirror the Tauri + React 0.8.10 `src/index.css` design tokens
//! (oklch → sRGB). The app keeps a neutral ramp for the page / cards / dock and
//! reserves the warm paper-grey for the canvas, the empty-state table and the
//! window chrome (design 032 / 033 / 087). Eight brand accent presets match the
//! `:root[data-accent=…]` / dark blocks (design 034).

use cpui::{Color, Theme};

/// `(id, light brand, dark brand)` — the eight accent presets in the same order
/// as React's `ACCENTS` (ThemeProvider.tsx).
pub const ACCENTS: [(&str, u32, u32); 8] = [
  ("ink", 0x354F6A, 0xA0BBD3),
  ("teal", 0x1F5A5D, 0x92C2C4),
  ("clay", 0x7D4E33, 0xDAB196),
  ("graphite", 0x2F2D2A, 0xBFBDBB),
  ("pink", 0x82445D, 0xDAABBF),
  ("purple", 0x634B7E, 0xBFAFD4),
  ("olive", 0x505B2C, 0xB6C099),
  ("indigo", 0x4A4D7B, 0xB4B7E1),
];

fn accent_pair(id: &str) -> (Color, Color) {
  let (_, light, dark) = ACCENTS
    .iter()
    .find(|(name, _, _)| *name == id)
    .copied()
    .unwrap_or(ACCENTS[0]);
  (Color::hex(light), Color::hex(dark))
}

/// Swatch colour shown in Settings → General → Accent chips.
pub fn accent_swatch(id: &str, dark: bool) -> Color {
  let (light, dark_color) = accent_pair(id);
  if dark { dark_color } else { light }
}

/// Build the light and dark themes used by the native shell for an accent preset.
pub fn themes_for(accent: &str) -> (Theme, Theme) {
  (light_for(accent), dark_for(accent))
}

pub fn light_for(accent: &str) -> Theme {
  let mut t = Theme::light();
  // :root — plain white page/cards, neutral greys, ink-blue brand (design 034).
  t.background = Color::hex(0xFFFFFF);
  t.surface = Color::hex(0xFFFFFF);
  t.foreground = Color::hex(0x0A0A0A);
  t.muted = Color::hex(0xF5F5F5);
  t.muted_foreground = Color::hex(0x696969);
  t.border = Color::hex(0xE5E5E5);
  t.border_strong = Color::hex(0xD4D4D4);
  let (brand, _) = accent_pair(accent);
  t.accent = brand;
  t.accent_hover = brand.mix(Color::hex(0xFFFFFF), 0.10);
  t.accent_active = brand.mix(Color::hex(0x000000), 0.12);
  t.accent_foreground = Color::hex(0xFAFAFA);
  t.ring = t.accent;
  t.danger = Color::hex(0xE7000B);
  t.danger_hover = Color::hex(0xC70009);
  t.danger_active = Color::hex(0xA80008);
  t.danger_foreground = Color::hex(0xFFFFFF);
  t.success = Color::hex(0x3F774D);
  t.success_foreground = Color::hex(0xFFFFFF);
  t.warning = Color::hex(0x956725);
  t.warning_foreground = Color::hex(0xFFFFFF);
  t.selection = t.accent.mix(t.surface, 0.22);
  // Tooltip follows the appearance (React `bg-popover` / `text-popover-foreground`):
  // light background with dark text in light mode, dark background with light text
  // in dark mode — not CPUI's default inverted tooltip palette.
  t.tooltip = Color::hex(0xF5F5F5);
  t.tooltip_foreground = Color::hex(0x0A0A0A);
  t.radius_sm = 4.0;
  t.radius = 6.0;
  t.radius_lg = 10.0;
  t
}

pub fn dark_for(accent: &str) -> Theme {
  let mut t = Theme::dark();
  // .dark — warm neutral ramp: page 0.185 / card 0.235 / popover 0.27.
  t.background = Color::hex(0x131311);
  t.surface = Color::hex(0x1F1E1C);
  t.foreground = Color::hex(0xF2F2F0);
  t.muted = Color::hex(0x2F2E2C);
  t.muted_foreground = Color::hex(0xAAA9A6);
  t.border = Color::hex(0xFFFFFF).alpha(0.10);
  t.border_strong = Color::hex(0xFFFFFF).alpha(0.18);
  let (_, brand) = accent_pair(accent);
  t.accent = brand;
  t.accent_hover = brand.mix(Color::hex(0xFFFFFF), 0.10);
  t.accent_active = brand.mix(Color::hex(0x000000), 0.12);
  t.accent_foreground = Color::hex(0x171717);
  t.ring = t.accent;
  t.danger = Color::hex(0xFF6467);
  t.danger_hover = Color::hex(0xFF8588);
  t.danger_active = Color::hex(0xE55256);
  t.danger_foreground = Color::hex(0xFFFFFF);
  t.success = Color::hex(0x7CBD89);
  t.success_foreground = Color::hex(0x171717);
  t.warning = Color::hex(0xE1AD63);
  t.warning_foreground = Color::hex(0x171717);
  t.selection = t.accent.alpha(0.30);
  // Dark popover surface with light text, matching `--popover` (0.27).
  t.tooltip = Color::hex(0x2A2926);
  t.tooltip_foreground = Color::hex(0xF2F2F0);
  t.radius_sm = 4.0;
  t.radius = 6.0;
  t.radius_lg = 10.0;
  t
}

/// Whether the given theme is the dark appearance.
pub fn is_dark(t: &Theme) -> bool {
  t.background.r < 0.5
}

/// Canvas desk: warm paper-grey (`--canvas-bg`), distinct from the white page.
pub fn canvas(t: &Theme) -> Color {
  if is_dark(t) {
    Color::hex(0x181714)
  } else {
    Color::hex(0xF5F3EF)
  }
}

/// Dotted grid colour (`--canvas-dot`).
pub fn canvas_dot(t: &Theme) -> Color {
  t.foreground.alpha(if is_dark(t) { 0.12 } else { 0.16 })
}

/// Empty-state sample table paper (`--paper`).
pub fn paper(t: &Theme) -> Color {
  if is_dark(t) {
    Color::hex(0x201E1A)
  } else {
    Color::hex(0xFFFDFA)
  }
}

/// Pipeline edge colour (`--flow-line-color`).
pub fn flow_line(t: &Theme) -> Color {
  if is_dark(t) {
    Color::hex(0x94928E)
  } else {
    Color::hex(0x888682)
  }
}

/// Floating surface (`--popover`): one step above the card in dark mode.
pub fn popover(t: &Theme) -> Color {
  if is_dark(t) {
    Color::hex(0x272624)
  } else {
    Color::hex(0xFFFFFF)
  }
}

/// Window chrome (title/menu row): one step away from the desk toward the ink,
/// matching the React shell's `--chrome` token.
pub fn chrome(t: &Theme) -> Color {
  canvas(t).mix(t.foreground, 0.035)
}

/// Hairline under the title/menu row (`--chrome-border`): brand 14% in light,
/// foreground 12% in dark.
pub fn chrome_border(t: &Theme) -> Color {
  if is_dark(t) {
    chrome(t).mix(t.foreground, 0.12)
  } else {
    chrome(t).mix(t.accent, 0.14)
  }
}