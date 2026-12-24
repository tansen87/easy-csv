mod app;
mod expression;
mod flow;
mod i18n;
mod settings;
mod shortcuts;
mod task;
mod theme;
mod tools;
mod workbench;

use app::NativeApp;

fn main() -> Result<(), cpui::Error> {
  let (light, dark) = theme::themes();
  let options = cpui::Options::new("Easy Csv")
    .size(1200.0, 800.0)
    .min_size(640.0, 420.0)
    .centered()
    .decorations(false)
    .themes(light, dark);
  cpui::run(options, NativeApp::new())
}
