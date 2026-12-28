//! M5 settings dialog: grouped settings with search and autosave.
//!
//! Mirrors design 091 (no manual save; 300ms per-field debounce, flush on close)
//! and 090/092 (single update source + daily auto check switch). The dialog
//! only edits fields the native shell actually honours; shortcuts/plugin
//! management/AI/theme-accent stay for later M5 cuts.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use cpui::{IconName, Key, KeyCode, Style, Ui};
use easycsv_core::config::AppConfig;
use easycsv_core::plugin_catalog::CatalogView;
use easycsv_core::plugin_install::PluginProgress;
use easycsv_core::update::UpdateInfo;

use crate::i18n::{Locale, t};
use crate::workbench::one_line;
use crate::shortcuts::{
  ShortcutAction, ShortcutMap, combo_from_shortcut, combo_label, is_usable_combo,
};

pub const SETTINGS_DIALOG_KEY: &str = "settings";
pub const SETTINGS_WRITE_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum SettingsGroup {
  General,
  Data,
  Window,
  Shortcuts,
  Plugins,
  Ai,
  Run,
  Update,
  Maintenance,
}

impl SettingsGroup {
  pub const ALL: [SettingsGroup; 9] = [
    SettingsGroup::General,
    SettingsGroup::Data,
    SettingsGroup::Window,
    SettingsGroup::Run,
    SettingsGroup::Shortcuts,
    SettingsGroup::Plugins,
    SettingsGroup::Ai,
    SettingsGroup::Update,
    SettingsGroup::Maintenance,
  ];

  pub fn title_key(self) -> &'static str {
    match self {
      SettingsGroup::General => "settings_group_general",
      SettingsGroup::Data => "settings_group_data",
      SettingsGroup::Window => "settings_group_window",
      SettingsGroup::Shortcuts => "settings_group_shortcuts",
      SettingsGroup::Plugins => "settings_group_plugins",
      SettingsGroup::Ai => "settings_group_ai",
      SettingsGroup::Run => "settings_group_run",
      SettingsGroup::Update => "settings_group_update",
      SettingsGroup::Maintenance => "settings_group_maintenance",
    }
  }
}

/// Built-in AI providers and the model catalogs shown in the settings selects
/// (mirrors React `PROVIDERS` / `AVAILABLE_MODELS` in `services/ai/types.ts`).
pub const AI_PROVIDERS: [(&str, &str); 4] = [
  ("deepseek", "DeepSeek"),
  ("qwen", "Qwen"),
  ("glm", "GLM"),
  ("custom", "Custom"),
];

const AI_MODELS_DEEPSEEK: [(&str, &str); 2] = [
  ("deepseek-v4-flash", "DeepSeek V4 Flash"),
  ("deepseek-v4-pro", "DeepSeek V4 Pro"),
];

const AI_MODELS_QWEN: [(&str, &str); 12] = [
  ("deepseek-v4-flash-0731", "DeepSeek v4 flash 0731"),
  ("deepseek-v4-flash", "DeepSeek v4 flash"),
  ("deepseek-v4-pro", "DeepSeek v4 pro"),
  ("qwen-turbo", "Qwen Turbo"),
  ("qwen-max", "Qwen Max"),
  ("qwen3.7-plus", "Qwen3.7 plus"),
  ("qwen3.6-plus", "Qwen3.6 plus"),
  ("qwen3.6-flash", "Qwen3.6 flash"),
  ("qwen3-8b", "Qwen3 8b"),
  ("glm-5", "GLM 5"),
  ("glm-5.1", "GLM 5.1"),
  ("glm-5.2", "GLM 5.2"),
];

const AI_MODELS_GLM: [(&str, &str); 3] = [
  ("glm-4.7-flash", "GLM4.7 Flash"),
  ("glm-4-flash-250414", "GLM4 Flash 250414"),
  ("glm-4-flash", "GLM4 Flash"),
];

pub fn ai_is_builtin_provider(provider: &str) -> bool {
  matches!(provider, "deepseek" | "qwen" | "glm")
}

pub fn ai_models_for(provider: &str) -> &'static [(&'static str, &'static str)] {
  match provider {
    "deepseek" => &AI_MODELS_DEEPSEEK,
    "qwen" => &AI_MODELS_QWEN,
    "glm" => &AI_MODELS_GLM,
    _ => &[],
  }
}

/// Console links (token, balance) for the built-in providers.
pub fn ai_console_links(provider: &str) -> Option<(&'static str, &'static str)> {
  match provider {
    "deepseek" => Some((
      "https://platform.deepseek.com/api_keys",
      "https://platform.deepseek.com/account_topup",
    )),
    "qwen" => Some((
      "https://bailian.console.aliyun.com/?apiKey=1",
      "https://bailian.console.aliyun.com/",
    )),
    "glm" => Some((
      "https://bigmodel.cn/usercenter/proj-mgmt/apikeys",
      "https://bigmodel.cn/usercenter/proj-mgmt/apikeys",
    )),
    _ => None,
  }
}

pub fn ai_parse_models(raw: &str) -> Vec<String> {
  serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

pub fn ai_serialize_models(models: &[String]) -> String {
  serde_json::to_string(models).unwrap_or_else(|_| "[]".to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsValues {
  pub default_delimiter: String,
  pub no_headers: bool,
  pub auto_detect_delimiter: bool,
  pub max_concurrent_runs: u32,
  pub double_click_fit_view: bool,
  pub log_retention_days: u32,
  pub auto_show_log_panel: bool,
  pub show_execution_notification: bool,
  pub minimize_to_tray: bool,
  pub plugin_download_prefix: String,
  pub update_source: String,
  pub auto_check_update: bool,
  pub shortcuts: ShortcutMap,
  /// `"system"` | `"light"` | `"dark"`
  pub appearance: String,
  /// `"system"` | `"zh"` | `"en"`
  pub language: String,
  /// Accent preset id (see `theme::ACCENTS`)
  pub accent: String,
}

impl SettingsValues {
  pub fn from_config(config: &AppConfig) -> Self {
    SettingsValues {
      default_delimiter: config
        .default_delimiter
        .clone()
        .unwrap_or_else(|| ",".to_string()),
      no_headers: config.no_headers.unwrap_or(false),
      auto_detect_delimiter: config.auto_detect_delimiter.unwrap_or(true),
      max_concurrent_runs: config
        .max_concurrent_runs
        .unwrap_or(crate::workbench::DEFAULT_MAX_CONCURRENT as u32)
        .clamp(1, crate::workbench::MAX_CONCURRENT_LIMIT as u32),
      double_click_fit_view: config.double_click_fit_view.unwrap_or(true),
      log_retention_days: config.log_retention_days.unwrap_or(7).min(365),
      auto_show_log_panel: config.auto_show_log_panel.unwrap_or(false),
      show_execution_notification: config.show_execution_notification.unwrap_or(true),
      minimize_to_tray: config.minimize_to_tray.unwrap_or(false),
      plugin_download_prefix: config.plugin_download_prefix.clone().unwrap_or_default(),
      update_source: match config.update_source.as_deref() {
        Some("gitee") => "gitee".to_string(),
        _ => "github".to_string(),
      },
      auto_check_update: config.auto_check_update.unwrap_or(true),
      shortcuts: ShortcutMap::from_json(config.shortcuts.as_deref()),
      appearance: match config.appearance.as_deref() {
        Some("light") => "light".to_string(),
        Some("dark") => "dark".to_string(),
        _ => "system".to_string(),
      },
      language: match config.language.as_deref() {
        Some("zh") => "zh".to_string(),
        Some("en") => "en".to_string(),
        _ => "system".to_string(),
      },
      accent: config
        .accent
        .clone()
        .filter(|value| crate::theme::ACCENTS.iter().any(|(id, _, _)| id == value))
        .unwrap_or_else(|| "ink".to_string()),
    }
  }

  pub fn default_values() -> Self {
    Self::from_config(&AppConfig::default())
  }

  /// Applies edited fields onto the loaded config so unknown/not-yet-UI fields
  /// (`plugin_download_prefix`, `shortcuts`, ...) are preserved.
  pub fn to_config(&self, base: &AppConfig) -> AppConfig {
    let mut config = base.clone();
    config.default_delimiter = Some(self.default_delimiter.clone());
    config.no_headers = Some(self.no_headers);
    config.auto_detect_delimiter = Some(self.auto_detect_delimiter);
    config.max_concurrent_runs = Some(self.max_concurrent_runs.clamp(1, 16));
    config.double_click_fit_view = Some(self.double_click_fit_view);
    config.log_retention_days = Some(self.log_retention_days.min(365));
    config.auto_show_log_panel = Some(self.auto_show_log_panel);
    config.show_execution_notification = Some(self.show_execution_notification);
    config.minimize_to_tray = Some(self.minimize_to_tray);
    let prefix = self.plugin_download_prefix.trim();
    config.plugin_download_prefix = if prefix.is_empty() {
      None
    } else {
      Some(prefix.to_string())
    };
    config.update_source = Some(self.update_source.clone());
    config.auto_check_update = Some(self.auto_check_update);
    config.shortcuts = Some(self.shortcuts.to_json());
    config.appearance = Some(self.appearance.clone());
    config.language = Some(self.language.clone());
    config.accent = Some(self.accent.clone());
    config
  }
}

/// Per-field debounce timestamps. A field marked again inside the window only
/// moves that field's timestamp; the first field to reach the delay triggers
/// one full-config save that also persists any later pending values.
#[derive(Default, Debug)]
pub struct DebounceQueue {
  pending: std::collections::BTreeMap<&'static str, Instant>,
}

impl DebounceQueue {
  pub fn mark(&mut self, field: &'static str, now: Instant) {
    self.pending.insert(field, now);
  }

  pub fn has_pending(&self) -> bool {
    !self.pending.is_empty()
  }

  pub fn next_due(&self, delay: Duration) -> Option<Duration> {
    self
      .pending
      .values()
      .map(|at| delay.saturating_sub(at.elapsed()))
      .min()
  }

  /// Removes and returns all entries that have reached `delay`.
  pub fn take_ready(&mut self, now: Instant, delay: Duration) -> Vec<&'static str> {
    let ready: Vec<&'static str> = self
      .pending
      .iter()
      .filter(|(_, at)| now.duration_since(**at) >= delay)
      .map(|(field, _)| *field)
      .collect();
    for field in &ready {
      self.pending.remove(field);
    }
    ready
  }

  /// Close/flush: returns whether anything was pending and clears the queue.
  pub fn flush(&mut self) -> bool {
    let had = !self.pending.is_empty();
    self.pending.clear();
    had
  }

  pub fn clear(&mut self) {
    self.pending.clear();
  }
}

pub enum SettingsAction {
  Load,
  Save(AppConfig),
  CheckUpdate(String),
  OpenUrl(String),
  ClearHistory,
  OpenLogsDir,
  ClearRecentFiles,
  LoadPluginCatalog(bool),
  InstallPlugin(String),
  CancelPluginInstall(String),
  UninstallPlugin(String),
  OpenPath(String),
  LoadAiKey(String),
  SaveAiKey(String, String),
  ClearAiKey(String),
  /// Provider/model/base URL/custom model list changed on disk; the shell
  /// should invalidate the AI panel's cached config.
  AiConfigChanged,
}

pub struct SettingsState {
  pub loaded: bool,
  pub loading: bool,
  pub saving: bool,
  pub values: SettingsValues,
  pub base: AppConfig,
  pub queue: DebounceQueue,
  pub last_saved_at: Option<String>,
  pub error: Option<String>,
  pub search: String,
  pub group: SettingsGroup,
  pub checking_update: bool,
  pub update_result: Option<UpdateInfo>,
  pub update_error: Option<String>,
  pub recording: Option<ShortcutAction>,
  pub shortcut_error: Option<String>,
  /// AI provider config loaded from / saved to the `ai_config` table.
  pub ai_provider: String,
  pub ai_model: String,
  pub ai_base_url: String,
  pub ai_name: String,
  pub ai_models: String,
  pub ai_error: Option<String>,
  /// Custom-provider sub-section expanded in the AI group.
  pub ai_custom_open: bool,
  /// API key management for the current AI provider (stored encrypted in
  /// `ai_api_keys` by core::config).
  pub ai_api_key: String,
  /// Last key confirmed by the backend; `ai_api_key` differs while editing.
  pub ai_saved_key: String,
  pub ai_key_loaded: bool,
  pub ai_key_loading: bool,
  pub ai_key_saved: bool,
  pub ai_key_error: Option<String>,
  /// Signed plugin catalog and in-app install/uninstall state.
  pub plugin_view: Option<CatalogView>,
  pub plugin_loading: bool,
  pub plugin_refreshing: bool,
  pub plugin_error: Option<String>,
  pub plugin_attempted: bool,
  pub plugin_progress: BTreeMap<String, PluginProgress>,
  pub plugin_busy: BTreeSet<String>,
  pub plugin_cancelling: BTreeSet<String>,
  pub plugin_uninstall_confirm: Option<String>,
  /// Actions queued by the group renderer (plugin install/uninstall, AI key).
  pub pending_actions: Vec<SettingsAction>,
  /// After "restore defaults" the button shows a confirmation label until this
  /// instant (React shows a Check icon for 3s).
  pub reset_ack_until: Option<Instant>,
  /// Armed destructive maintenance action (first click only asks for confirm).
  pub confirm_maintenance: Option<&'static str>,
  /// Groups that produced at least one search hit in the last rendered frame
  /// (used to dim unmatched entries in the directory while searching).
  matched_groups: std::collections::BTreeSet<SettingsGroup>,
}

impl Default for SettingsState {
  fn default() -> Self {
    SettingsState {
      loaded: false,
      loading: false,
      saving: false,
      values: SettingsValues::default_values(),
      base: AppConfig::default(),
      queue: DebounceQueue::default(),
      last_saved_at: None,
      error: None,
      search: String::new(),
      group: SettingsGroup::Data,
      checking_update: false,
      update_result: None,
      update_error: None,
      recording: None,
      shortcut_error: None,
      ai_provider: "deepseek".to_string(),
      ai_model: "deepseek-v4-flash".to_string(),
      ai_base_url: String::new(),
      ai_name: String::new(),
      ai_models: "[]".to_string(),
      ai_error: None,
      ai_custom_open: false,
      ai_api_key: String::new(),
      ai_saved_key: String::new(),
      ai_key_loaded: false,
      ai_key_loading: false,
      ai_key_saved: false,
      ai_key_error: None,
      plugin_view: None,
      plugin_loading: false,
      plugin_refreshing: false,
      plugin_error: None,
      plugin_attempted: false,
      plugin_progress: BTreeMap::new(),
      plugin_busy: BTreeSet::new(),
      plugin_cancelling: BTreeSet::new(),
      plugin_uninstall_confirm: None,
      pending_actions: Vec::new(),
      reset_ack_until: None,
      confirm_maintenance: None,
      matched_groups: std::collections::BTreeSet::new(),
    }
  }
}

impl SettingsState {
  pub fn open(&mut self) {
    // Loading is kicked off by the first render of the open sheet; resetting
    // here would suppress that render-time trigger.
    self.ai_custom_open = false;
    self.plugin_uninstall_confirm = None;
    self.pending_actions.clear();
  }

  pub fn apply_loaded(&mut self, result: Result<AppConfig, String>) {
    self.loading = false;
    self.loaded = true;
    match result {
      Ok(config) => {
        self.values = SettingsValues::from_config(&config);
        self.base = config;
        self.error = None;
        if let Ok((provider, model, base_url, name, models)) =
          easycsv_core::config::load_ai_config()
        {
          self.ai_provider = provider;
          self.ai_model = model;
          self.ai_base_url = base_url;
          self.ai_name = name;
          self.ai_models = models;
        }
        self.ai_error = None;
        self.ai_custom_open = false;
        self.ai_api_key.clear();
        self.ai_saved_key.clear();
        self.ai_key_loaded = false;
        self.ai_key_loading = false;
        self.ai_key_saved = false;
        self.ai_key_error = None;
        self.reset_ack_until = None;
        self.confirm_maintenance = None;
      }
      Err(error) => {
        self.error = Some(error);
      }
    }
  }

  pub fn apply_ai_key(&mut self, provider: String, result: Result<String, String>) {
    if provider != self.ai_provider.trim() {
      return;
    }
    self.ai_key_loaded = true;
    self.ai_key_loading = false;
    match result {
      Ok(key) => {
        self.ai_saved_key = key.clone();
        self.ai_api_key = key;
        self.ai_key_saved = !self.ai_api_key.is_empty();
        self.ai_key_error = None;
      }
      Err(error) => {
        self.ai_key_error = Some(error);
      }
    }
  }

  pub fn apply_plugin_catalog(&mut self, result: Result<CatalogView, String>) {
    self.plugin_loading = false;
    self.plugin_refreshing = false;
    match result {
      Ok(view) => {
        self.plugin_view = Some(view);
        self.plugin_error = None;
      }
      Err(error) => {
        self.plugin_error = Some(error);
      }
    }
  }

  pub fn plugin_progress(&mut self, progress: PluginProgress) {
    if progress.phase == "downloading" || progress.phase == "verifying" {
      self.plugin_progress.insert(progress.name.clone(), progress);
    } else {
      self.plugin_progress.remove(&progress.name);
    }
  }

  pub fn apply_plugin_install(
    &mut self,
    name: String,
    result: Result<easycsv_core::plugins::PluginStatus, String>,
  ) {
    self.plugin_busy.remove(&name);
    self.plugin_cancelling.remove(&name);
    self.plugin_progress.remove(&name);
    match result {
      Ok(_) => {
        self.plugin_error = None;
      }
      Err(error) if error == easycsv_core::plugin_install::CANCELLED_ERROR => {}
      Err(error) => {
        self.plugin_error = Some(error);
      }
    }
  }

  pub fn apply_plugin_uninstall(&mut self, name: String, result: Result<(), String>) {
    self.plugin_busy.remove(&name);
    match result {
      Ok(()) => {
        self.plugin_error = None;
      }
      Err(error) => {
        self.plugin_error = Some(error);
      }
    }
  }

  pub fn apply_saved(&mut self, result: Result<(), String>, config: AppConfig) {
    self.saving = false;
    match result {
      Ok(()) => {
        self.base = config;
        self.last_saved_at = Some(crate::workbench::now_local_string());
        self.error = None;
      }
      Err(error) => {
        self.error = Some(error);
      }
    }
  }

  pub fn apply_update(&mut self, manual: bool, result: Result<UpdateInfo, String>) {
    self.checking_update = false;
    match result {
      Ok(info) => {
        self.update_result = Some(info);
        self.update_error = None;
      }
      Err(error) => {
        if manual {
          self.update_error = Some(error);
        }
      }
    }
  }

  pub fn mark(&mut self, field: &'static str) {
    self.queue.mark(field, Instant::now());
  }

  fn reset_defaults(&mut self) {
    let now = Instant::now();
    self.values = SettingsValues::default_values();
    for field in [
      "shortcuts",
      "default_delimiter",
      "no_headers",
      "auto_detect_delimiter",
      "max_concurrent_runs",
      "double_click_fit_view",
      "log_retention_days",
      "auto_show_log_panel",
      "show_execution_notification",
      "minimize_to_tray",
      "plugin_download_prefix",
      "update_source",
      "auto_check_update",
      "appearance",
      "language",
      "accent",
    ] {
      self.queue.mark(field, now);
    }
  }

  fn matches(&mut self, group: SettingsGroup, title: &str, desc: &str, keywords: &str) -> bool {
    let query = self.search.trim().to_lowercase();
    if query.is_empty() {
      return true;
    }
    let group_name = t(Locale::En, group.title_key()).to_lowercase();
    let group_zh = t(Locale::Zh, group.title_key()).to_lowercase();
    let hit = format!(
      "{} {} {} {} {}",
      group_name, group_zh, title, desc, keywords
    )
    .to_lowercase()
    .contains(&query);
    if hit {
      self.matched_groups.insert(group);
    }
    hit
  }
}

pub fn render_settings_dialog(
  ui: &mut Ui<'_>,
  state: &mut SettingsState,
  locale: Locale,
  active_tool_running: bool,
) -> Vec<SettingsAction> {
  let mut actions = Vec::new();
  if !ui.is_dialog_open(SETTINGS_DIALOG_KEY) {
    return actions;
  }
  // The sheet is an absolute overlay built outside CPUI's `dialog` widget, so
  // refresh the dialog's "seen" frame on every render. Otherwise the context
  // prunes the key two frames after it was opened and the sheet disappears.
  ui.open_dialog(SETTINGS_DIALOG_KEY);
  let mut escape_cancelled_recording = false;
  if let Some(action) = state.recording {
    if let Some(shortcut) = ui.input().shortcuts.first().copied() {
      if shortcut.key == KeyCode::Named(Key::Escape) && !shortcut.mods.ctrl && !shortcut.mods.cmd {
        state.recording = None;
        state.shortcut_error = None;
        escape_cancelled_recording = true;
      } else if let Some(combo) = combo_from_shortcut(shortcut) {
        if !is_usable_combo(&combo) {
          state.shortcut_error = Some(t(locale, "shortcut_needs_modifier").to_string());
        } else if let Some(other) = state.values.shortcuts.conflict(&combo, action) {
          state.shortcut_error = Some(format!(
            "{}: {}",
            t(locale, "shortcut_conflict"),
            t(locale, other.title_key())
          ));
        } else {
          state.values.shortcuts.set(action, combo);
          state.mark("shortcuts");
          state.recording = None;
          state.shortcut_error = None;
        }
      }
    }
    if state.recording == Some(action) {
      // CPUI only lists modifier combos in `shortcuts`; a bare letter lands in
      // `text`. Keep recording active and tell the user why it was rejected.
      if ui.input().text.chars().any(|ch| !ch.is_control()) {
        state.shortcut_error = Some(t(locale, "shortcut_needs_modifier").to_string());
      }
    }
  }
  if !state.loaded && !state.loading {
    state.loading = true;
    actions.push(SettingsAction::Load);
  }
  if state.loaded {
    let now = Instant::now();
    let ready = state.queue.take_ready(now, SETTINGS_WRITE_DEBOUNCE);
    if !ready.is_empty() {
      // A full-config save persists the ready field plus any newer pending
      // values in the same write.
      state.queue.clear();
      state.saving = true;
      actions.push(SettingsAction::Save(state.values.to_config(&state.base)));
    } else if state.queue.has_pending() {
      if let Some(remaining) = state.queue.next_due(SETTINGS_WRITE_DEBOUNCE) {
        ui.request_repaint_after(remaining);
      }
    }
  }

  let theme = ui.theme();
  let mut close_clicked = false;
  let mut reset_clicked = false;
  let mut retry_clicked = false;
  let mut check_update_clicked = false;
  let mut open_url: Option<String> = None;
  let mut reset_shortcuts_clicked = false;
  let mut clear_history_clicked = false;
  let mut open_logs_dir_clicked = false;
  let mut clear_recent_clicked = false;

  // React SettingsDialog: a wide centred modal over a dim scrim (960×620,
  // 56% of the window size), group directory on the left, scrolling content
  // column on the right. CPUI's `dialog` is capped at ~480px, so the panel is
  // drawn as an absolute stack overlay while `is_dialog_open` keeps modal
  // shortcut suppression/state in sync.
  ui.stack().absolute().inset(0.0).children(|ui| {
    ui.container(
      Style::column()
        .w_fill()
        .h_fill()
        .bg(theme.foreground.alpha(0.28)),
    )
    .children(|ui| {
      ui.row()
        .w_fill()
        .h_fill()
        .justify_center()
        .items_center()
        .children(|ui| {
          ui.column()
            .w(960.0)
            .h(620.0)
            .p(16.0)
            .gap(10.0)
            .rounded(12.0)
            .bg(theme.background)
            .border(1.0, theme.border)
            .shadow(40.0, 16.0, theme.foreground.alpha(0.22))
            .children(|ui| {
              ui.row().w_fill().items_center().children(|ui| {
                ui.text(t(locale, "settings_title"))
                  .font_medium()
                  .text_size(15.0)
                  .text_color(theme.foreground);
                ui.spacer();
                if ui
                  .button("×")
                  .small()
                  .ghost()
                  .tooltip(t(locale, "convert_close"))
                  .clicked()
                {
                  close_clicked = true;
                }
              });
      if state.loading {
        ui.row().gap(8).items_center().children(|ui| {
          let _ = ui.spinner();
          ui.text(t(locale, "settings_loading")).muted();
        });
      }
      let query_empty = state.search.trim().is_empty();
      ui.row().w_fill().fill().gap(14).children(|ui| {
        ui.column().w(176.0).h_fill().gap(2.0).children(|ui| {
          for group in SettingsGroup::ALL {
            let label = t(locale, group.title_key());
            let selected = query_empty && state.group == group;
            let dimmed = !query_empty && !state.matched_groups.contains(&group);
            let ((), resp) = ui
              .container(
                Style::row()
                  .w_fill()
                  .h(30.0)
                  .px(8.0)
                  .items_center()
                  .rounded(8.0)
                  .border(
                    1.0,
                    if selected {
                      theme.border
                    } else {
                      theme.surface.alpha(0.0)
                    },
                  )
                  .bg(if selected {
                    theme.surface
                  } else {
                    theme.surface.alpha(0.0)
                  }),
              )
              .hover(|s| {
                if selected {
                  s
                } else {
                  s.bg(theme.muted.alpha(0.45))
                }
              })
              .children_with_response(|ui| {
                let mut text = ui.text(label).text_size(12.5).text_color(if selected {
                  theme.foreground
                } else if dimmed {
                  theme.muted_foreground.alpha(0.40)
                } else {
                  theme.muted_foreground
                });
                if selected {
                  text = text.font_medium();
                }
                drop(text);
              });
            if resp.clicked() {
              state.group = group;
              state.search.clear();
            }
          }
        });
        ui.column().fill().h_fill().gap(8.0).children(|ui| {
          // React layout: directory on the left, search + scrolling content
          // in the right column.
          let mut search_input = ui
            .text_input(&mut state.search)
            .placeholder(t(locale, "settings_search_placeholder"))
            .w_fill();
          // React SettingsDialog focuses the search box when opened.
          if state.recording.is_none() {
            search_input = search_input.autofocus();
          }
          let _ = search_input.response();
          ui.scroll().w_fill().fill().gap(10.0).children(|ui| {
            render_groups(
              ui,
              state,
              locale,
              query_empty,
              &mut check_update_clicked,
              &mut open_url,
              &mut reset_shortcuts_clicked,
              &mut clear_history_clicked,
              &mut open_logs_dir_clicked,
              &mut clear_recent_clicked,
            );
          });
        });
      });
      if let Some(message) = &state.error {
        ui.text(format!(
          "{}: {}",
          t(locale, "settings_save_failed"),
          message
        ))
        .text_sm()
        .text_color(theme.danger);
      }
      // Footer band (React SettingsDialog): 56px tall, full border on top,
      // left "changes take effect immediately" note, right only the reset
      // button — every change writes itself, so there is no Save/Close here.
      ui.container(
        Style::row()
          .w_fill()
          .h(1.0)
          .bg(theme.border),
      )
      .children(|_| {});
      let now = Instant::now();
      let reset_ack = state.reset_ack_until.is_some_and(|until| now < until);
      if let Some(until) = state.reset_ack_until {
        if now >= until {
          state.reset_ack_until = None;
        } else {
          ui.request_repaint_after(until.saturating_duration_since(now));
        }
      }
      ui.row().w_fill().h(56.0).gap(8).items_center().children(|ui| {
        ui.text(t(locale, "settings_live_note"))
          .text_size(11.5)
          .muted();
        if let Some(_message) = &state.error {
          if ui
            .button(t(locale, "settings_retry_save"))
            .small()
            .outline()
            .clicked()
          {
            retry_clicked = true;
          }
        }
        ui.spacer();
        let label = if reset_ack {
          t(locale, "settings_reset_done")
        } else {
          t(locale, "settings_reset_defaults")
        };
        if ui
          .button(label)
          .small()
          .outline()
          .disabled(state.loading || state.saving || active_tool_running)
          .clicked()
        {
          reset_clicked = true;
          state.reset_ack_until = Some(Instant::now() + Duration::from_secs(3));
          ui.request_repaint_after(Duration::from_secs(3));
        }
      });
            });
        });
    });
  });

  // Uninstall confirmation: centred modal over the settings sheet, matching
  // the v0.8.10 PluginSection confirm dialog.
  if let Some(name) = state.plugin_uninstall_confirm.clone() {
    let installed_path = state
      .plugin_view
      .as_ref()
      .and_then(|view| view.entries.iter().find(|entry| entry.name == name))
      .and_then(|entry| entry.installed_path.clone())
      .unwrap_or_default();
    let mut cancel = false;
    let mut confirm = false;
    ui.stack().absolute().inset(0.0).children(|ui| {
      ui.container(
        Style::column()
          .w_fill()
          .h_fill()
          .justify_center()
          .items_center()
          .bg(theme.foreground.alpha(0.28)),
      )
      .children(|ui| {
        ui.container(
          Style::column()
            .w(400.0)
            .p(16.0)
            .gap(8.0)
            .rounded(10.0)
            .bg(theme.background)
            .border(1.0, theme.border)
            .shadow(40.0, 16.0, theme.foreground.alpha(0.22)),
        )
        .children(|ui| {
          ui.text(t(locale, "plugin_uninstall_confirm_title"))
            .font_medium()
            .text_size(16.0)
            .text_color(theme.foreground);
          ui.text(t(locale, "plugin_uninstall_confirm_desc"))
            .w_fill()
            .text_size(12.5)
            .text_color(theme.muted_foreground);
          if !installed_path.is_empty() {
            ui.text(installed_path)
              .w_fill()
              .text_size(11.5)
              .text_color(theme.muted_foreground);
          }
          ui.row().w_fill().gap(8.0).justify_end().children(|ui| {
            if ui
              .button(t(locale, "cancel"))
              .small()
              .outline()
              .clicked()
            {
              cancel = true;
            }
            if ui
              .button(t(locale, "confirm"))
              .small()
              .danger()
              .clicked()
            {
              confirm = true;
            }
          });
        });
      });
    });
    if cancel {
      state.plugin_uninstall_confirm = None;
    }
    if confirm {
      state.plugin_uninstall_confirm = None;
      state.plugin_busy.insert(name.clone());
      actions.push(SettingsAction::UninstallPlugin(name));
    }
  }

  if reset_clicked && state.loaded {
    state.reset_defaults();
    ui.request_repaint_after(SETTINGS_WRITE_DEBOUNCE);
  }
  if retry_clicked && state.loaded {
    state.saving = true;
    state.error = None;
    actions.push(SettingsAction::Save(state.values.to_config(&state.base)));
  }
  if check_update_clicked {
    state.checking_update = true;
    state.update_error = None;
    actions.push(SettingsAction::CheckUpdate(
      state.values.update_source.clone(),
    ));
  }
  if let Some(url) = open_url {
    actions.push(SettingsAction::OpenUrl(url));
  }
  if reset_shortcuts_clicked {
    state.values.shortcuts.reset_defaults();
    state.shortcut_error = None;
    state.mark("shortcuts");
    ui.request_repaint_after(SETTINGS_WRITE_DEBOUNCE);
  }
  if clear_history_clicked {
    actions.push(SettingsAction::ClearHistory);
  }
  if open_logs_dir_clicked {
    actions.push(SettingsAction::OpenLogsDir);
  }
  if clear_recent_clicked {
    actions.push(SettingsAction::ClearRecentFiles);
  }
  actions.append(&mut state.pending_actions);

  let esc_pressed = ui.input().keys.contains(&Key::Escape) && !escape_cancelled_recording;
  // React SettingsDialog: the first Escape clears an active search query;
  // a second Escape (with the search empty) closes the dialog.
  let mut dismissed = false;
  if esc_pressed {
    if !state.search.trim().is_empty() && !escape_cancelled_recording {
      state.search.clear();
    } else {
      dismissed = true;
    }
  }
  if (close_clicked || dismissed) && state.loaded {
    if state.queue.flush() {
      state.saving = true;
      actions.push(SettingsAction::Save(state.values.to_config(&state.base)));
    } else if state.loaded {
      // Persist the latest values even if the timer already fired and cleared
      // the queue but the async save has not finished yet? The in-flight save
      // already carries the last values, so nothing extra is needed.
    }
  }
  if close_clicked {
    ui.close_dialog(SETTINGS_DIALOG_KEY);
  }
  actions
}

fn accent_label_key(id: &str) -> &'static str {
  match id {
    "teal" => "accent_teal",
    "clay" => "accent_clay",
    "graphite" => "accent_graphite",
    "pink" => "accent_pink",
    "purple" => "accent_purple",
    "olive" => "accent_olive",
    "indigo" => "accent_indigo",
    _ => "accent_ink",
  }
}

#[allow(unused_assignments)]
fn render_groups(
  ui: &mut Ui<'_>,
  state: &mut SettingsState,
  locale: Locale,
  query_empty: bool,
  check_update_clicked: &mut bool,
  open_url: &mut Option<String>,
  reset_shortcuts_clicked: &mut bool,
  clear_history_clicked: &mut bool,
  open_logs_dir_clicked: &mut bool,
  clear_recent_clicked: &mut bool,
) {
  state.matched_groups.clear();
  if query_empty && state.group != SettingsGroup::Plugins {
    state.plugin_attempted = false;
  }
  for group in SettingsGroup::ALL {
    if query_empty && state.group != group {
      continue;
    }
    let group_title = t(locale, group.title_key());
    let mut shown = query_empty;
    if shown {
      if group == SettingsGroup::Plugins {
        plugin_heading(ui, state, locale, group_title);
      } else {
        state_marker(ui, locale, group_title);
      }
    }
    let theme = ui.theme();
    ui.container(
      Style::column()
        .w_fill()
        .p(8.0)
        .gap(4.0)
        .rounded(10.0)
        .bg(theme.surface)
        .border(1.0, theme.border),
    )
    .children(|ui| {
    match group {
      SettingsGroup::General => {
        // Language + appearance + accent preset (React General page; persisted
        // through config.db keys `language` / `appearance` / `accent`).
        let title = t(locale, "language");
        let desc = t(locale, "settings_language_desc");
        if state.matches(group, title, desc, "language locale 语言 中文 英文") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let changed = setting_segmented(
              ui,
              &[
                ("system", t(locale, "language_system")),
                ("zh", t(locale, "language_zh")),
                ("en", t(locale, "language_en")),
              ],
              &mut state.values.language,
            );
            if changed {
              state.mark("language");
            }
          });
        }
        let title = t(locale, "appearance");
        let desc = t(locale, "settings_theme_desc");
        if state.matches(
          group,
          title,
          desc,
          "appearance theme dark light 外观 主题 浅色 深色 跟随系统",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let changed = setting_segmented(
              ui,
              &[
                ("system", t(locale, "appearance_system")),
                ("light", t(locale, "appearance_light")),
                ("dark", t(locale, "appearance_dark")),
              ],
              &mut state.values.appearance,
            );
            if changed {
              state.mark("appearance");
            }
          });
        }
        let title = t(locale, "settings_accent");
        let desc = t(locale, "settings_accent_desc");
        if state.matches(
          group,
          title,
          desc,
          "accent brand colour color 主题色 强调色 品牌色 墨蓝 青碧 赭石 石墨 胭脂 青莲 橄榄 靛青",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let theme = ui.theme();
            let dark = crate::theme::is_dark(&theme);
            let active_border = theme.foreground;
            let normal_border = theme.border;
            let hover_border = theme.foreground.alpha(0.55);
            ui.row().gap(6.0).items_center().children(|ui| {
              for (id, _, _) in crate::theme::ACCENTS {
                let active = state.values.accent == id;
                let color = crate::theme::accent_swatch(id, dark);
                let ((), chip) = ui
                  .container(
                    Style::row()
                      .w(22.0)
                      .h(22.0)
                      .rounded(11.0)
                      .bg(color)
                      .border(
                        if active { 2.0 } else { 1.0 },
                        if active {
                          active_border
                        } else {
                          normal_border
                        },
                      ),
                  )
                  .hover(|s| s.border(2.0, hover_border))
                  .children_with_response(|_| {});
                ui.tooltip(&chip, t(locale, accent_label_key(id)));
                if chip.clicked() && state.values.accent != id {
                  state.values.accent = id.to_string();
                  state.mark("accent");
                }
              }
            });
          });
        }
      }
      SettingsGroup::Data => {
        let title = t(locale, "settings_delimiter");
        let desc = t(locale, "settings_delimiter_desc");
        if state.matches(
          group,
          title,
          desc,
          "delimiter separator tab comma 分隔符 逗号",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let options = vec![
              (",".to_string(), ",".to_string()),
              (";".to_string(), ";".to_string()),
              ("\t".to_string(), "Tab".to_string()),
              ("|".to_string(), "|".to_string()),
            ];
            if ui
              .select(&mut state.values.default_delimiter, &options)
              .w(120.0)
              .changed()
            {
              state.mark("default_delimiter");
            }
          });
        }
        let title = t(locale, "settings_no_headers");
        let desc = t(locale, "settings_no_headers_desc");
        if state.matches(group, title, desc, "header headers 表头 无表头") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.no_headers) {
              state.mark("no_headers");
            }
          });
        }
        let title = t(locale, "settings_auto_detect");
        let desc = t(locale, "settings_auto_detect_desc");
        if state.matches(group, title, desc, "detect delimiter 自动识别 分隔符") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.auto_detect_delimiter) {
              state.mark("auto_detect_delimiter");
            }
          });
        }
        let title = t(locale, "settings_double_click_fit");
        let desc = t(locale, "settings_double_click_fit_desc");
        if state.matches(group, title, desc, "double click fit zoom 双击 适应 画布") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.double_click_fit_view) {
              state.mark("double_click_fit_view");
            }
          });
        }
      }
      SettingsGroup::Shortcuts => {
        let theme = ui.theme();
        let hint_desc = t(locale, "shortcut_hint");
        if state.matches(
          group,
          t(locale, "settings_group_shortcuts"),
          hint_desc,
          "shortcut hotkey 快捷键 键位",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          ui.row().w_fill().gap(8).items_center().children(|ui| {
            ui.text(hint_desc).text_sm().muted();
            if state.values.shortcuts.differs_from_default() {
              ui.spacer();
              if ui
                .button(t(locale, "shortcut_reset_all"))
                .small()
                .outline()
                .clicked()
              {
                *reset_shortcuts_clicked = true;
              }
            }
          });
          if let Some(error) = &state.shortcut_error {
            ui.text(error.clone()).text_sm().text_color(theme.danger);
          }
        }
        for action in ShortcutAction::ALL {
          let title = t(locale, action.title_key());
          let desc = t(locale, "shortcut_desc");
          let keywords = format!(
            "shortcut hotkey shortcut_action 快捷键 键位 {}",
            action.id()
          );
          if state.matches(group, title, desc, &keywords) {
            if !shown {
              state_marker(ui, locale, group_title);
              shown = true;
            }
            let recording = state.recording == Some(action);
            let label = if recording {
              t(locale, "shortcut_recording").to_string()
            } else {
              combo_label(state.values.shortcuts.get(action))
            };
            setting_row(ui, title, desc, |ui| {
              let clicked = if recording {
                ui.button(label).small().primary().w(150.0).clicked()
              } else {
                ui.button(label).small().outline().w(150.0).clicked()
              };
              if clicked {
                state.recording = Some(action);
                state.shortcut_error = None;
              }
            });
          }
        }
      }
      SettingsGroup::Plugins => {
        let plugin_title = t(locale, "settings_plugin_catalog");
        let plugin_desc = t(locale, "settings_plugin_catalog_desc");
        let plugin_matches = state.matches(
          group,
          plugin_title,
          plugin_desc,
          "plugin catalog install uninstall update 插件 清单 安装 卸载 更新 下载",
        );
        if query_empty && !state.plugin_attempted {
          state.plugin_attempted = true;
          state.plugin_loading = state.plugin_view.is_none();
          state.pending_actions.push(SettingsAction::LoadPluginCatalog(false));
        }
        if plugin_matches {
          if !shown {
            plugin_heading(ui, state, locale, group_title);
            shown = true;
          }
          let entries = state
            .plugin_view
            .as_ref()
            .map(|view| view.entries.clone())
            .unwrap_or_default();
          let stale = state.plugin_view.as_ref().is_some_and(|view| view.stale);
          if stale {
            ui.row().w_fill().px(4.0).gap(6.0).items_center().children(|ui| {
              ui.icon(IconName::Alert)
                .size(12.0)
                .text_color(theme.muted_foreground);
              ui.text(t(locale, "plugin_stale_hint"))
                .text_size(11.5)
                .text_color(theme.muted_foreground);
            });
          }
          if let Some(error) = state.plugin_error.clone() {
            ui.row().w_fill().px(4.0).gap(8.0).items_center().children(|ui| {
              ui.text(format!(
                "{} · {}",
                t(locale, "plugin_catalog_failed"),
                one_line(&error)
              ))
              .truncate()
              .w_fill()
              .text_size(11.5)
              .text_color(theme.danger);
              if ui
                .button(t(locale, "plugin_retry"))
                .small()
                .outline()
                .clicked()
              {
                state.plugin_error = None;
                state.plugin_loading = state.plugin_view.is_none();
                state.plugin_attempted = true;
                state
                  .pending_actions
                  .push(SettingsAction::LoadPluginCatalog(false));
              }
              if ui
                .button(t(locale, "cancel"))
                .small()
                .ghost()
                .clicked()
              {
                state.plugin_error = None;
              }
            });
          }
          if state.plugin_loading && entries.is_empty() {
            ui.container(Style::row().w_fill().px(16.0).py(12.0)).children(|ui| {
              ui.text(t(locale, "plugin_loading_catalog"))
                .text_size(12.0)
                .text_color(theme.muted_foreground);
            });
          } else if entries.is_empty() {
            ui.container(Style::row().w_fill().px(16.0).py(12.0)).children(|ui| {
              ui.text(t(locale, "plugin_none"))
                .text_size(12.0)
                .text_color(theme.muted_foreground);
            });
          }
          let mut install_req: Option<String> = None;
          let mut cancel_req: Option<String> = None;
          let mut uninstall_req: Option<String> = None;
          let mut open_url: Option<String> = None;
          let mut open_path: Option<String> = None;
          for entry in &entries {
            let progress = state.plugin_progress.get(&entry.name).cloned();
            let busy = state.plugin_busy.contains(&entry.name);
            let cancelling = state.plugin_cancelling.contains(&entry.name);
            let mut status: Vec<String> = Vec::new();
            status.push(if entry.installed {
              t(locale, "plugin_installed").to_string()
            } else {
              t(locale, "plugin_missing").to_string()
            });
            if let Some(progress) = &progress {
              let phase = if cancelling {
                t(locale, "plugin_cancelling").to_string()
              } else if progress.phase == "verifying" {
                t(locale, "plugin_verifying").to_string()
              } else {
                t(locale, "plugin_downloading").to_string()
              };
              let percent = if progress.total > 0 {
                ((progress.downloaded.saturating_mul(100)) / progress.total).min(100)
              } else {
                0
              };
              status.push(format!("{phase} {percent}%"));
            } else if entry.update_available {
              status.push(t(locale, "plugin_update_available").to_string());
            }
            if progress.is_none() {
              if entry.installed {
                if let Some(version) = &entry.installed_version {
                  status.push(format!("v{version}"));
                }
              } else if let Some(version) = &entry.latest_version {
                status.push(format!("v{version}"));
              }
            }
            if !entry.available {
              status.push(t(locale, "plugin_missing").to_string());
            }
            if let Some(size) = entry.size.filter(|size| *size > 0) {
              status.push(format_bytes(size));
            }
            let row_title = if entry.title.trim().is_empty() {
              entry.name.clone()
            } else {
              entry.title.clone()
            };
            let row_desc = status.join(" · ");
            let installable = entry.available && !entry.installed;
            let updatable = entry.update_available;
            let removable =
              entry.installed && entry.source.as_deref() == Some("registry");
            let homepage = entry.homepage.clone();
            let installed_path = entry.installed_path.clone();
            let name = entry.name.clone();
            let can_cancel = progress
              .as_ref()
              .is_some_and(|progress| progress.phase == "downloading");
            setting_row(ui, &row_title, &row_desc, |ui| {
              ui.row().gap(4.0).items_center().children(|ui| {
                if !homepage.is_empty() {
                  if ui
                    .button("")
                    .icon(IconName::ExternalLink)
                    .small()
                    .ghost()
                    .icon_only()
                    .tooltip(t(locale, "plugin_homepage"))
                    .clicked()
                  {
                    open_url = Some(homepage.clone());
                  }
                }
                if let Some(path) = &installed_path {
                  if ui
                    .button("")
                    .icon(IconName::FolderOpen)
                    .small()
                    .ghost()
                    .icon_only()
                    .tooltip(t(locale, "plugin_open_folder"))
                    .clicked()
                  {
                    open_path = Some(path.clone());
                  }
                }
                if removable
                  && ui
                    .button("")
                    .icon(IconName::Trash)
                    .small()
                    .ghost()
                    .icon_only()
                    .tooltip(t(locale, "plugin_uninstall"))
                    .disabled(busy)
                    .clicked()
                {
                  uninstall_req = Some(name.clone());
                }
                if installable
                  && ui
                    .button(t(locale, "plugin_download"))
                    .small()
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                  install_req = Some(name.clone());
                }
                if updatable
                  && progress.is_none()
                  && ui
                    .button(t(locale, "plugin_update"))
                    .small()
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                  install_req = Some(name.clone());
                }
                if can_cancel
                  && ui
                    .button(t(locale, "plugin_cancel"))
                    .small()
                    .outline()
                    .disabled(cancelling)
                    .clicked()
                {
                  cancel_req = Some(name.clone());
                }
              });
            });
          }
          if let Some(name) = install_req {
            state.plugin_busy.insert(name.clone());
            state.plugin_cancelling.remove(&name);
            state
              .pending_actions
              .push(SettingsAction::InstallPlugin(name));
          }
          if let Some(name) = cancel_req {
            state.plugin_cancelling.insert(name.clone());
            state
              .pending_actions
              .push(SettingsAction::CancelPluginInstall(name));
          }
          if let Some(name) = uninstall_req {
            state.plugin_uninstall_confirm = Some(name);
          }
          if let Some(url) = open_url {
            state.pending_actions.push(SettingsAction::OpenUrl(url));
          }
          if let Some(path) = open_path {
            state.pending_actions.push(SettingsAction::OpenPath(path));
          }
        }
        let title = t(locale, "settings_plugin_prefix");
        let desc = t(locale, "settings_plugin_prefix_desc");
        if state.matches(group, title, desc, "plugin prefix download mirror 插件 下载 前缀 镜像") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          let stored = state
            .base
            .plugin_download_prefix
            .clone()
            .unwrap_or_default();
          let mut save_clicked = false;
          let mut clear_clicked = false;
          let is_dirty =
            state.values.plugin_download_prefix.trim() != stored;
          let has_stored = !stored.is_empty();
          setting_row(ui, title, desc, |ui| {
            ui.row().gap(6.0).items_center().children(|ui| {
              let resp = ui
                .text_input(&mut state.values.plugin_download_prefix)
                .placeholder(t(locale, "plugin_prefix_placeholder"))
                .w(200.0)
                .response();
              if resp.submitted() && is_dirty {
                save_clicked = true;
              }
              if ui
                .button(t(locale, "plugin_prefix_save"))
                .small()
                .outline()
                .disabled(!is_dirty)
                .clicked()
              {
                save_clicked = true;
              }
              if ui
                .button("")
                .icon(IconName::Trash)
                .small()
                .ghost()
                .icon_only()
                .tooltip(t(locale, "plugin_prefix_clear"))
                .disabled(!has_stored)
                .clicked()
              {
                clear_clicked = true;
              }
            });
          });
          if save_clicked {
            state.mark("plugin_download_prefix");
            ui.request_repaint_after(SETTINGS_WRITE_DEBOUNCE);
          }
          if clear_clicked {
            state.values.plugin_download_prefix.clear();
            state.mark("plugin_download_prefix");
            ui.request_repaint_after(SETTINGS_WRITE_DEBOUNCE);
          }
        }
      }
      SettingsGroup::Ai => {
        let mut ai_changed = false;
        let title = t(locale, "settings_ai_provider");
        let desc = t(locale, "settings_ai_provider_desc");
        if state.matches(
          group,
          title,
          desc,
          "ai provider deepseek qwen glm custom 服务商 提供商 供应商",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          let previous_provider = state.ai_provider.trim().to_string();
          let mut changed_provider = false;
          setting_row(ui, title, desc, |ui| {
            let options: Vec<(String, String)> = AI_PROVIDERS
              .iter()
              .map(|(id, name)| (id.to_string(), name.to_string()))
              .collect();
            if ui
              .select(&mut state.ai_provider, &options)
              .w(200.0)
              .changed()
            {
              changed_provider = true;
            }
          });
          if changed_provider {
            let next = state.ai_provider.trim().to_string();
            if next != previous_provider {
              if next != "custom" {
                state.ai_model = ai_models_for(&next)
                  .first()
                  .map(|(id, _)| (*id).to_string())
                  .unwrap_or_default();
                state.ai_base_url.clear();
              }
              state.ai_api_key.clear();
              state.ai_saved_key.clear();
              state.ai_key_loaded = false;
              state.ai_key_loading = true;
              state.ai_key_saved = false;
              state.ai_key_error = None;
              state
                .pending_actions
                .push(SettingsAction::LoadAiKey(next));
              ai_changed = true;
            }
          }
        }
        let title = t(locale, "settings_ai_model");
        let desc = t(locale, "settings_ai_model_desc");
        if state.matches(group, title, desc, "ai model llm 模型") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          let provider = state.ai_provider.trim().to_string();
          let custom_models: Vec<String> = ai_parse_models(&state.ai_models)
            .into_iter()
            .map(|model| model.trim().to_string())
            .filter(|model| !model.is_empty())
            .collect();
          setting_row(ui, title, desc, |ui| {
            if ai_is_builtin_provider(&provider) {
              let options: Vec<(String, String)> = ai_models_for(&provider)
                .iter()
                .map(|(id, name)| (id.to_string(), name.to_string()))
                .collect();
              if ui
                .select(&mut state.ai_model, &options)
                .w(200.0)
                .changed()
              {
                ai_changed = true;
              }
            } else if !custom_models.is_empty() {
              let options: Vec<(String, String)> = custom_models
                .iter()
                .map(|model| (model.clone(), model.clone()))
                .collect();
              if ui
                .select(&mut state.ai_model, &options)
                .w(200.0)
                .changed()
              {
                ai_changed = true;
              }
            } else if ui
              .text_input(&mut state.ai_model)
              .placeholder(t(locale, "settings_ai_select_model"))
              .w(220.0)
              .response()
              .changed()
            {
              ai_changed = true;
            }
          });
        }
        let title = t(locale, "settings_ai_custom");
        let desc = t(locale, "settings_ai_custom_desc");
        if state.matches(
          group,
          title,
          desc,
          "custom base url endpoint models 自定义 提供商 服务商 接口 地址 模型列表",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          let provider_is_custom = state.ai_provider.trim() == "custom";
          setting_row(ui, title, desc, |ui| {
            let label = if state.ai_custom_open {
              t(locale, "settings_collapse")
            } else {
              t(locale, "settings_expand")
            };
            if ui
              .button(label)
              .icon_end(if state.ai_custom_open {
                IconName::ChevronDown
              } else {
                IconName::ChevronRight
              })
              .small()
              .outline()
              .disabled(!provider_is_custom)
              .clicked()
            {
              state.ai_custom_open = !state.ai_custom_open;
            }
          });
          if provider_is_custom && state.ai_custom_open {
            ui.container(
              Style::column()
                .w_fill()
                .p(12.0)
                .gap(10.0)
                .rounded(8.0)
                .bg(theme.muted.alpha(0.35)),
            )
            .children(|ui| {
              ui.column().w_fill().gap(4.0).children(|ui| {
                ui.text(t(locale, "settings_ai_name"))
                  .text_size(12.0)
                  .font_medium()
                  .text_color(theme.foreground);
                if ui
                  .text_input(&mut state.ai_name)
                  .placeholder("Provider")
                  .w(280.0)
                  .response()
                  .changed()
                {
                  ai_changed = true;
                }
              });
              ui.column().w_fill().gap(4.0).children(|ui| {
                ui.text(t(locale, "settings_ai_base_url"))
                  .text_size(12.0)
                  .font_medium()
                  .text_color(theme.foreground);
                if ui
                  .text_input(&mut state.ai_base_url)
                  .placeholder("https://api.example.com/v1")
                  .w(420.0)
                  .response()
                  .changed()
                {
                  ai_changed = true;
                }
              });
              let mut models = ai_parse_models(&state.ai_models);
              if models.is_empty() {
                models.push(String::new());
              }
              let mut changed_models = false;
              let mut remove_index: Option<usize> = None;
              let mut add_model = false;
              ui.column().w_fill().gap(6.0).children(|ui| {
                ui.text(t(locale, "settings_ai_models"))
                  .text_size(12.0)
                  .font_medium()
                  .text_color(theme.foreground);
                for (index, model) in models.iter_mut().enumerate() {
                  ui.row().gap(6.0).items_center().children(|ui| {
                    if ui
                      .text_input(model)
                      .placeholder("Kimi-K2.6")
                      .w(240.0)
                      .response()
                      .changed()
                    {
                      changed_models = true;
                    }
                    if ui
                      .button("")
                      .icon(IconName::Close)
                      .small()
                      .ghost()
                      .icon_only()
                      .tooltip(t(locale, "remove"))
                      .clicked()
                    {
                      remove_index = Some(index);
                    }
                  });
                }
                if ui
                  .button(t(locale, "settings_ai_add_model"))
                  .icon(IconName::Plus)
                  .small()
                  .outline()
                  .clicked()
                {
                  add_model = true;
                }
              });
              if let Some(index) = remove_index {
                if index < models.len() {
                  models.remove(index);
                }
                changed_models = true;
              }
              if add_model {
                models.push(String::new());
                changed_models = true;
              }
              if changed_models {
                let cleaned: Vec<String> = models
                  .iter()
                  .map(|model| model.trim().to_string())
                  .filter(|model| !model.is_empty())
                  .collect();
                state.ai_models = ai_serialize_models(&cleaned);
                if state.ai_provider.trim() == "custom"
                  && !cleaned.iter().any(|model| model == &state.ai_model)
                {
                  state.ai_model = cleaned.first().cloned().unwrap_or_default();
                }
                ai_changed = true;
              }
            });
          }
        }
        let provider = state.ai_provider.trim().to_string();
        let key_pending = state.pending_actions.iter().any(
          |action| matches!(action, SettingsAction::LoadAiKey(name) if name == &provider),
        );
        if !provider.is_empty()
          && !state.ai_key_loaded
          && !state.ai_key_loading
          && !key_pending
        {
          state.ai_key_loading = true;
          state
            .pending_actions
            .push(SettingsAction::LoadAiKey(provider.clone()));
        }
        let title = t(locale, "settings_ai_api_key");
        let desc = t(locale, "settings_ai_api_key_desc");
        if state.matches(
          group,
          title,
          desc,
          "ai api key token sk secret credential 密钥 凭据 令牌",
        ) {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          let mut save_clicked = false;
          let mut clear_clicked = false;
          let saved_now =
            state.ai_key_saved && state.ai_api_key == state.ai_saved_key;
          let can_save = !state.ai_api_key.trim().is_empty()
            && !saved_now
            && !state.ai_key_loading;
          setting_row(ui, title, desc, |ui| {
            ui.row().gap(6.0).items_center().children(|ui| {
              ui.text_input(&mut state.ai_api_key)
                .password()
                .revealable()
                .placeholder("sk-xxxxxxxxxxxxxxxxxxxxxxxx")
                .w(260.0);
              if ui
                .button(t(locale, "save"))
                .small()
                .primary()
                .disabled(!can_save)
                .clicked()
              {
                save_clicked = true;
              }
              if ui
                .button(t(locale, "settings_ai_key_clear"))
                .small()
                .outline()
                .disabled(!state.ai_key_saved && state.ai_api_key.is_empty())
                .clicked()
              {
                clear_clicked = true;
              }
            });
          });
          ui.row()
            .w_fill()
            .pl(162.0)
            .gap(16.0)
            .items_center()
            .children(|ui| {
              let dirty = state.ai_api_key != state.ai_saved_key;
              let (status, color) = if state.ai_key_loading {
                (
                  t(locale, "settings_ai_key_loading").to_string(),
                  theme.muted_foreground,
                )
              } else if dirty && !state.ai_api_key.trim().is_empty() {
                (
                  t(locale, "settings_ai_key_unsaved").to_string(),
                  theme.warning,
                )
              } else if state.ai_key_saved {
                (
                  t(locale, "settings_ai_key_saved").to_string(),
                  theme.success,
                )
              } else {
                (
                  t(locale, "settings_ai_key_missing").to_string(),
                  theme.muted_foreground,
                )
              };
              ui.text(status).text_size(11.5).text_color(color);
              if let Some((token_url, balance_url)) = ai_console_links(&provider) {
                if ui
                  .button(t(locale, "settings_ai_get_token"))
                  .link()
                  .small()
                  .icon_end(IconName::ExternalLink)
                  .clicked()
                {
                  *open_url = Some(token_url.to_string());
                }
                if ui
                  .button(t(locale, "settings_ai_check_balance"))
                  .link()
                  .small()
                  .icon_end(IconName::ExternalLink)
                  .clicked()
                {
                  *open_url = Some(balance_url.to_string());
                }
              }
            });
          if let Some(error) = state.ai_key_error.clone() {
            ui.row().w_fill().pl(162.0).children(|ui| {
              ui.text(format!("{}: {}", t(locale, "settings_save_failed"), error))
                .text_size(11.5)
                .text_color(theme.danger);
            });
          }
          if save_clicked {
            let key = state.ai_api_key.trim().to_string();
            state.ai_key_error = None;
            state.ai_key_loading = true;
            state
              .pending_actions
              .push(SettingsAction::SaveAiKey(provider.clone(), key));
          }
          if clear_clicked {
            state.ai_api_key.clear();
            state.ai_saved_key.clear();
            state.ai_key_saved = false;
            state.ai_key_error = None;
            state.ai_key_loading = true;
            state
              .pending_actions
              .push(SettingsAction::ClearAiKey(provider.clone()));
          }
        }
        if ai_changed {
          let models = ai_serialize_models(
            &ai_parse_models(&state.ai_models)
              .into_iter()
              .map(|model| model.trim().to_string())
              .filter(|model| !model.is_empty())
              .collect::<Vec<_>>(),
          );
          state.ai_models = models.clone();
          let result = easycsv_core::config::save_ai_config(
            state.ai_provider.trim(),
            state.ai_model.trim(),
            state.ai_base_url.trim(),
            state.ai_name.trim(),
            &models,
          );
          state.ai_error = result.err();
          if state.ai_error.is_none() {
            state
              .pending_actions
              .push(SettingsAction::AiConfigChanged);
          }
        }
        if let Some(error) = &state.ai_error {
          ui.text(format!("{}: {}", t(locale, "settings_save_failed"), error))
            .text_sm()
            .text_color(theme.danger);
        }
      }
      SettingsGroup::Run => {
        let title = t(locale, "settings_max_concurrent");
        let desc = t(locale, "settings_max_concurrent_desc");
        if state.matches(group, title, desc, "concurrency parallel queue 并发 队列") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_stepper(
              ui,
              &mut state.values.max_concurrent_runs,
              1,
              16,
            ) {
              state.mark("max_concurrent_runs");
            }
          });
        }
        let title = t(locale, "settings_log_retention");
        let desc = t(locale, "settings_log_retention_desc");
        if state.matches(group, title, desc, "log retention days 日志 保留 天") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_stepper(
              ui,
              &mut state.values.log_retention_days,
              0,
              365,
            ) {
              state.mark("log_retention_days");
            }
          });
        }
        let title = t(locale, "settings_auto_log_panel");
        let desc = t(locale, "settings_auto_log_panel_desc");
        if state.matches(group, title, desc, "log drawer auto 日志 自动 展开") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.auto_show_log_panel) {
              state.mark("auto_show_log_panel");
            }
          });
        }
      }
      SettingsGroup::Window => {
        let title = t(locale, "settings_minimize_to_tray");
        let desc = t(locale, "settings_minimize_to_tray_desc");
        if state.matches(group, title, desc, "tray minimize close window 托盘 最小化 关闭 窗口") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.minimize_to_tray) {
              state.mark("minimize_to_tray");
            }
          });
        }
        let title = t(locale, "settings_notifications");
        let desc = t(locale, "settings_notifications_desc");
        if state.matches(group, title, desc, "notification toast 通知 提示") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.show_execution_notification) {
              state.mark("show_execution_notification");
            }
          });
        }
      }
      SettingsGroup::Update => {
        let title = t(locale, "settings_update_source");
        let desc = t(locale, "settings_update_source_desc");
        if state.matches(group, title, desc, "update source github gitee 更新源") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let options = vec![
              ("github".to_string(), "GitHub".to_string()),
              ("gitee".to_string(), "Gitee".to_string()),
            ];
            if ui
              .select(&mut state.values.update_source, &options)
              .w(140.0)
              .changed()
            {
              state.mark("update_source");
            }
          });
        }
        let title = t(locale, "settings_auto_check_update");
        let desc = t(locale, "settings_auto_check_update_desc");
        if state.matches(group, title, desc, "update auto daily check 自动 更新 每天") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if setting_switch(ui, &mut state.values.auto_check_update) {
              state.mark("auto_check_update");
            }
          });
        }
        let title = t(locale, "settings_check_update");
        let desc = t(locale, "settings_check_update_desc");
        if state.matches(group, title, desc, "update check now 检查 更新 版本") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if state.checking_update {
              let _ = ui.spinner();
            } else if ui
              .button(t(locale, "settings_check_update_now"))
              .small()
              .primary()
              .clicked()
            {
              *check_update_clicked = true;
            }
          });
          render_update_status(ui, state, locale, open_url);
        }
      }
      SettingsGroup::Maintenance => {
        let title = t(locale, "settings_clear_history");
        let desc = t(locale, "settings_clear_history_desc");
        if state.matches(group, title, desc, "history clear runs 历史 清空 执行") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let armed = state.confirm_maintenance == Some("history");
            if ui
              .button(if armed {
                t(locale, "maintenance_confirm")
              } else {
                t(locale, "maintenance_clear")
              })
              .small()
              .danger()
              .clicked()
            {
              if armed {
                state.confirm_maintenance = None;
                *clear_history_clicked = true;
              } else {
                state.confirm_maintenance = Some("history");
              }
            }
          });
        }
        let title = t(locale, "settings_open_logs_dir");
        let desc = t(locale, "settings_open_logs_dir_desc");
        if state.matches(group, title, desc, "logs folder open 日志 目录 打开") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if ui
              .button(t(locale, "maintenance_open"))
              .small()
              .outline()
              .clicked()
            {
              *open_logs_dir_clicked = true;
            }
          });
        }
        let title = t(locale, "settings_clear_recent");
        let desc = t(locale, "settings_clear_recent_desc");
        if state.matches(group, title, desc, "recent files clear 最近 文件 清除") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            let armed = state.confirm_maintenance == Some("recent");
            if ui
              .button(if armed {
                t(locale, "maintenance_confirm")
              } else {
                t(locale, "maintenance_clear")
              })
              .small()
              .danger()
              .clicked()
            {
              if armed {
                state.confirm_maintenance = None;
                *clear_recent_clicked = true;
              } else {
                state.confirm_maintenance = Some("recent");
              }
            }
          });
        }
      }
    }
    });
  }
}

fn render_update_status(
  ui: &mut Ui<'_>,
  state: &SettingsState,
  locale: Locale,
  open_url: &mut Option<String>,
) {
  let theme = ui.theme();
  if let Some(error) = &state.update_error {
    ui.text(format!(
      "{}: {}",
      t(locale, "settings_update_failed"),
      error
    ))
    .text_sm()
    .text_color(theme.danger);
  }
  if let Some(info) = &state.update_result {
    ui.row().w_fill().gap(6).items_center().children(|ui| {
      let summary = if info.available {
        format!(
          "{} v{} ({} {})",
          t(locale, "settings_update_available"),
          info.version,
          t(locale, "settings_current_version"),
          info.current_version
        )
      } else {
        format!(
          "{} ({})",
          t(locale, "settings_update_latest"),
          info.current_version
        )
      };
      ui.text(summary).text_sm().text_color(theme.foreground);
      if info.available {
        ui.spacer();
        if ui
          .button(t(locale, "settings_open_release_page"))
          .small()
          .outline()
          .clicked()
        {
          *open_url = Some(info.page_url.clone());
        }
      }
    });
    if info.available && !info.notes.trim().is_empty() {
      ui.text(info.notes.clone()).text_sm().muted();
    }
  }
}

fn format_bytes(bytes: u64) -> String {
  if bytes >= 1024 * 1024 {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
  } else if bytes >= 1024 {
    format!("{:.1} KB", bytes as f64 / 1024.0)
  } else {
    format!("{bytes} B")
  }
}
/// Plugin group heading: title on the left, installed/total count and the
/// open-folder / refresh icon buttons on the right (v0.8.10 PluginSection).
fn plugin_heading(
  ui: &mut Ui<'_>,
  state: &mut SettingsState,
  locale: Locale,
  group_title: &str,
) {
  let theme = ui.theme().clone();
  let (count_text, plugin_dir) = match &state.plugin_view {
    Some(view) => {
      let installed = view.entries.iter().filter(|entry| entry.installed).count();
      let count = if view.entries.is_empty() {
        String::new()
      } else {
        format!("{installed}/{}", view.entries.len())
      };
      (count, Some(view.plugin_dir.clone()))
    }
    None => (String::new(), None),
  };
  let mut open_folder = false;
  let mut refresh = false;
  ui.row().w_fill().gap(8.0).items_center().children(|ui| {
    ui.text(group_title).font_medium().muted();
    ui.spacer();
    if !count_text.is_empty() {
      ui.text(count_text)
        .mono()
        .tabular_nums(true)
        .text_size(11.0)
        .text_color(theme.muted_foreground);
    }
    if ui
      .button("")
      .icon(IconName::FolderOpen)
      .small()
      .ghost()
      .icon_only()
      .tooltip(t(locale, "plugin_open_folder"))
      .disabled(plugin_dir.is_none())
      .clicked()
    {
      open_folder = true;
    }
    if ui
      .button("")
      .icon(IconName::Refresh)
      .small()
      .ghost()
      .icon_only()
      .tooltip(t(locale, "plugin_refresh_hint"))
      .disabled(state.plugin_refreshing || !state.plugin_busy.is_empty())
      .clicked()
    {
      refresh = true;
    }
  });
  if open_folder {
    if let Some(dir) = plugin_dir {
      state
        .pending_actions
        .push(SettingsAction::OpenPath(dir));
    }
  }
  if refresh {
    state.plugin_refreshing = true;
    state.plugin_error = None;
    state.plugin_attempted = true;
    state
      .pending_actions
      .push(SettingsAction::LoadPluginCatalog(true));
  }
}

fn state_marker(ui: &mut Ui<'_>, locale: Locale, group_title: &str) {
  ui.text(group_title).font_medium().muted();
  let _ = locale;
}

/// Number stepper: minus icon button · number input · plus icon button.
fn setting_stepper(ui: &mut Ui<'_>, value: &mut u32, min: u32, max: u32) -> bool {
  let mut changed = false;
  ui.row().gap(4.0).items_center().children(|ui| {
    if ui
      .button("")
      .icon(IconName::Minus)
      .small()
      .outline()
      .icon_only()
      .disabled(*value <= min)
      .clicked()
    {
      *value = (*value).saturating_sub(1).max(min);
      changed = true;
    }
    if ui.number_input(value, min..=max).w(72.0).changed() {
      changed = true;
    }
    if ui
      .button("")
      .icon(IconName::Plus)
      .small()
      .outline()
      .icon_only()
      .disabled(*value >= max)
      .clicked()
    {
      *value = (*value + 1).min(max);
      changed = true;
    }
  });
  changed
}

/// React-style segmented control (one active pill inside a subtle track).
fn setting_segmented(
  ui: &mut Ui<'_>,
  options: &[(&str, &str)],
  value: &mut String,
) -> bool {
  let theme = ui.theme().clone();
  let mut changed = false;
  ui.container(
    Style::row()
      .p(2.0)
      .gap(2.0)
      .rounded(8.0)
      .bg(theme.foreground.alpha(0.04)),
  )
  .children(|ui| {
    for (id, label) in options {
      let active = value == id;
      let ((), resp) = ui
        .container(
          Style::row()
            .h(28.0)
            .px(10.0)
            .items_center()
            .justify_center()
            .rounded(6.0)
            .bg(if active {
              theme.surface
            } else {
              theme.surface.alpha(0.0)
            })
            .shadow(
              if active { 1.0 } else { 0.0 },
              1.0,
              theme.foreground.alpha(0.08),
            ),
        )
        .hover(|s| {
          if active {
            s
          } else {
            s.bg(theme.muted.alpha(0.45))
          }
        })
        .children_with_response(|ui| {
          let mut text = ui.text(*label).text_size(11.5).text_color(if active {
            theme.foreground
          } else {
            theme.muted_foreground
          });
          if active {
            text = text.font_medium();
          }
          drop(text);
        });
      if resp.clicked() && *value != *id {
        *value = (*id).to_string();
        changed = true;
      }
    }
  });
  changed
}

/// React-style switch used for boolean settings rows.
fn setting_switch(ui: &mut Ui<'_>, value: &mut bool) -> bool {
  let theme = ui.theme().clone();
  let on = *value;
  let ((), resp) = ui
    .container(
      Style::row()
        .w(34.0)
        .h(18.0)
        .rounded(9.0)
        .bg(if on { theme.accent } else { theme.muted })
        .border(
          1.0,
          if on {
            theme.accent
          } else {
            theme.border.alpha(0.9)
          },
        ),
    )
    .hover(|s| s.border(1.0, theme.accent.alpha(0.45)))
    .children_with_response(|ui| {
      ui.container(
        Style::row()
          .absolute()
          .left(if on { 17.0 } else { 1.5 })
          .top(1.5)
          .w(13.0)
          .h(13.0)
          .rounded(6.5)
          .bg(theme.background)
          .shadow(1.0, 1.0, theme.foreground.alpha(0.18)),
      )
      .children(|_| {});
    });
  if resp.clicked() {
    *value = !*value;
    true
  } else {
    false
  }
}

fn setting_row(ui: &mut Ui<'_>, title: &str, desc: &str, control: impl FnOnce(&mut Ui<'_>)) {
  let theme = ui.theme();
  // React settings row: 150px title column · flexible description · right control,
  // with a hairline divider below each row inside the outer group card.
  ui.column().w_fill().children(|ui| {
    ui.row().w_fill().gap(12.0).items_center().children(|ui| {
      ui.container(Style::row().w(150.0)).children(|ui| {
        ui.text(title).font_medium().text_color(theme.foreground);
      });
      ui.text(desc)
        .w_fill()
        .text_sm()
        .text_color(theme.muted_foreground);
      control(ui);
    });
    ui.container(
      Style::row()
        .w_fill()
        .h(1.0)
        .bg(theme.border.alpha(0.45)),
    )
    .children(|_| {});
  });
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn debounce_merges_same_field_and_keeps_fields_independent() {
    let t0 = Instant::now();
    let mut queue = DebounceQueue::default();
    queue.mark("a", t0);
    queue.mark("b", t0 + Duration::from_millis(100));
    queue.mark("a", t0 + Duration::from_millis(150));
    // a was re-marked at +150, so at +300 neither 300ms elapsed for a, but b
    // started at +100 so b is only at 200ms — nothing due yet.
    let ready = queue.take_ready(t0 + Duration::from_millis(400), SETTINGS_WRITE_DEBOUNCE);
    assert_eq!(ready, vec!["b"]);
    assert!(queue.has_pending());
    let ready = queue.take_ready(t0 + Duration::from_millis(500), SETTINGS_WRITE_DEBOUNCE);
    assert_eq!(ready, vec!["a"]);
    assert!(!queue.has_pending());
  }

  #[test]
  fn debounce_flush_writes_pending_immediately() {
    let mut queue = DebounceQueue::default();
    assert!(!queue.flush());
    queue.mark("x", Instant::now());
    assert!(queue.has_pending());
    assert!(queue.flush());
    assert!(!queue.has_pending());
  }

  #[test]
  fn values_round_trip_preserves_unknown_config_fields() {
    let mut base = AppConfig::default();
    base.plugin_download_prefix = Some("https://mirror.example/".to_string());
    base.shortcuts = Some(r#"{"openFile":"Mod+Shift+O"}"#.to_string());
    let mut values = SettingsValues::from_config(&base);
    values.default_delimiter = ";".to_string();
    values.no_headers = true;
    values.max_concurrent_runs = 2;
    values.update_source = "gitee".to_string();
    values.auto_check_update = false;
    values
      .shortcuts
      .set(ShortcutAction::ToggleLogs, "Alt+L".to_string());
    let config = values.to_config(&base);
    assert_eq!(config.default_delimiter.as_deref(), Some(";"));
    assert_eq!(config.no_headers, Some(true));
    assert_eq!(config.max_concurrent_runs, Some(2));
    assert_eq!(config.update_source.as_deref(), Some("gitee"));
    assert_eq!(config.auto_check_update, Some(false));
    assert_eq!(
      config.plugin_download_prefix.as_deref(),
      Some("https://mirror.example/")
    );
    let saved_shortcuts = ShortcutMap::from_json(config.shortcuts.as_deref());
    assert_eq!(saved_shortcuts.get(ShortcutAction::OpenFile), "Mod+Shift+O");
    assert_eq!(saved_shortcuts.get(ShortcutAction::ToggleLogs), "Alt+L");
  }

  #[test]
  fn reset_defaults_marks_queue() {
    let mut state = SettingsState::default();
    state.values.max_concurrent_runs = 9;
    state.values.no_headers = true;
    state
      .values
      .shortcuts
      .set(ShortcutAction::Undo, "Alt+U".to_string());
    state.reset_defaults();
    assert_eq!(state.values, SettingsValues::default_values());
    assert!(!state.values.shortcuts.differs_from_default());
    assert!(state.queue.has_pending());
  }
}
