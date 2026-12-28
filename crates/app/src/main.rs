mod ai_parse;
mod app;
mod expression;
mod flow;
mod history_dialog;
mod i18n;
mod panel_state;
mod recent;
mod settings;
mod shortcuts;
mod task;
mod theme;
mod tools;
mod workbench;
mod workflow;

use app::NativeApp;

fn main() -> Result<(), cpui::Error> {
  let config = easycsv_core::config::load_config().unwrap_or_default();
  let accent = config.accent.as_deref().unwrap_or("ink");
  let (light, dark) = theme::themes_for(accent);
  let options = cpui::Options::new("Easy Csv")
    .size(1200.0, 800.0)
    .min_size(640.0, 420.0)
    .centered()
    .decorations(false)
    .themes(light, dark);
  cpui::run(options, NativeApp::new())
}
