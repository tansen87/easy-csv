//! Easy CSV warm-paper theme mapped onto CPUI 0.4.3 `Theme` tokens.

use cpui::{Color, Theme};

/// Build the light and dark themes used by the native shell.
pub fn themes() -> (Theme, Theme) {
  (light(), dark())
}

pub fn light() -> Theme {
  let mut t = Theme::light();
  // Warm ledger paper (design 033/087): desk, paper card, chrome, hairline.
  t.background = Color::hex(0xF4F0E6);
  t.surface = Color::hex(0xFFFDF8);
  t.foreground = Color::hex(0x1F2937);
  t.muted = Color::hex(0xEAE6DC);
  t.muted_foreground = Color::hex(0x6B7280);
  t.border = Color::hex(0xD3CCBE);
  t.border_strong = Color::hex(0xB8AF9E);
  // Brand ink blue (default accent in design 034).
  t.accent = Color::hex(0x34567C);
  t.accent_hover = Color::hex(0x3D638D);
  t.accent_active = Color::hex(0x2B4665);
  t.accent_foreground = Color::hex(0xFFFDF8);
  t.ring = t.accent;
  t.danger = Color::hex(0xDC2626);
  t.danger_hover = Color::hex(0xEF4444);
  t.danger_active = Color::hex(0xB91C1C);
  t.selection = Color::hex(0xDCE6F2);
  t.radius = 8.0;
  t.radius_sm = 5.0;
  t.radius_lg = 12.0;
  t
}

pub fn dark() -> Theme {
  let mut t = Theme::dark();
  t.background = Color::hex(0x191815);
  t.surface = Color::hex(0x23211D);
  t.foreground = Color::hex(0xE8E3D8);
  t.muted = Color::hex(0x2C2A25);
  t.muted_foreground = Color::hex(0xA8A296);
  t.border = Color::hex(0x3A3731);
  t.border_strong = Color::hex(0x504B42);
  t.accent = Color::hex(0x6D9EEB);
  t.accent_hover = Color::hex(0x84ADEF);
  t.accent_active = Color::hex(0x5988D6);
  t.accent_foreground = Color::hex(0x10151F);
  t.ring = t.accent;
  t.danger = Color::hex(0xF87171);
  t.danger_hover = Color::hex(0xFCA5A5);
  t.danger_active = Color::hex(0xEF4444);
  t.selection = Color::hex(0x2A3442);
  t.radius = 8.0;
  t.radius_sm = 5.0;
  t.radius_lg = 12.0;
  t
}

/// Window chrome (title/menu row): one step away from the desk toward the ink,
/// matching the React shell's `--chrome` token.
pub fn chrome(t: &Theme) -> Color {
  t.background.mix(t.foreground, 0.035)
}

/// Hairline under the title/menu row.
pub fn chrome_border(t: &Theme) -> Color {
  t.border.mix(t.background, 0.25)
}
