//! M5 settings dialog: grouped settings with search and autosave.
//!
//! Mirrors design 091 (no manual save; 300ms per-field debounce, flush on close)
//! and 090/092 (single update source + daily auto check switch). The dialog
//! only edits fields the native shell actually honours; shortcuts/plugin
//! management/AI/theme-accent stay for later M5 cuts.

use std::time::{Duration, Instant};

use cpui::{IconName, Key, KeyCode, Style, Ui};
use easycsv_core::config::AppConfig;
use easycsv_core::update::UpdateInfo;

use crate::i18n::{Locale, t};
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
  /// First click on "restore defaults" arms this; second click resets.
  pub confirm_reset: bool,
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
      confirm_reset: false,
      confirm_maintenance: None,
      matched_groups: std::collections::BTreeSet::new(),
    }
  }
}

impl SettingsState {
  pub fn open(&mut self) {
    // Loading is kicked off by the first render of the open sheet; resetting
    // here would suppress that render-time trigger.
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
        self.confirm_reset = false;
        self.confirm_maintenance = None;
      }
      Err(error) => {
        self.error = Some(error);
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
        ui.column().w(176.0).fill().gap(2.0).children(|ui| {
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
        ui.column().fill().gap(8.0).children(|ui| {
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
      // Footer separator (React settings dialog action bar border-top).
      ui.container(
        Style::row()
          .w_fill()
          .h(1.0)
          .bg(theme.border.alpha(0.65)),
      )
      .children(|_| {});
      ui.row().w_fill().gap(8).items_center().children(|ui| {
        let note = if state.saving {
          t(locale, "settings_auto_save_saving").to_string()
        } else if let Some(at) = &state.last_saved_at {
          format!("{} · {}", t(locale, "settings_auto_save_note"), at)
        } else {
          t(locale, "settings_auto_save_note").to_string()
        };
        ui.text(note).text_sm().muted();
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
        if state.confirm_reset {
          if ui
            .button(t(locale, "settings_reset_confirm"))
            .small()
            .danger()
            .disabled(state.loading || state.saving || active_tool_running)
            .clicked()
          {
            state.confirm_reset = false;
            reset_clicked = true;
          }
        } else if ui
          .button(t(locale, "settings_reset_defaults"))
          .small()
          .outline()
          .disabled(state.loading || state.saving || active_tool_running)
          .clicked()
        {
          state.confirm_reset = true;
        }
        if ui
          .button(t(locale, "convert_close"))
          .small()
          .outline()
          .clicked()
        {
          close_clicked = true;
        }
      });
            });
        });
    });
  });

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
  for group in SettingsGroup::ALL {
    if query_empty && state.group != group {
      continue;
    }
    let group_title = t(locale, group.title_key());
    let mut shown = query_empty;
    if shown {
      state_marker(ui, locale, group_title);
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
        let title = t(locale, "settings_plugin_prefix");
        let desc = t(locale, "settings_plugin_prefix_desc");
        if state.matches(group, title, desc, "plugin prefix download mirror 插件 下载 前缀 镜像") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if ui
              .text_input(&mut state.values.plugin_download_prefix)
              .placeholder("https://")
              .w(280.0)
              .response()
              .changed()
            {
              state.mark("plugin_download_prefix");
            }
          });
        }
        let title = t(locale, "settings_plugin_dir");
        let desc = t(locale, "settings_plugin_dir_desc");
        if state.matches(group, title, desc, "plugin directory folder path 插件 目录 路径") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            ui.text(easycsv_core::plugins::get_plugin_dir().display().to_string())
              .mono()
              .text_size(11.0)
              .text_color(theme.muted_foreground);
          });
        }
        if query_empty {
          ui.container(Style::row().w_fill().px(8.0).py(8.0))
            .children(|ui| {
              ui.text(t(locale, "settings_plugin_note")).text_sm().muted();
            });
        }
      }
      SettingsGroup::Ai => {
        let mut ai_changed = false;
        let title = t(locale, "settings_ai_provider");
        let desc = t(locale, "settings_ai_provider_desc");
        if state.matches(group, title, desc, "ai provider deepseek openai 服务商 供应商") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if ui
              .text_input(&mut state.ai_provider)
              .w(220.0)
              .response()
              .changed()
            {
              ai_changed = true;
            }
          });
        }
        let title = t(locale, "settings_ai_model");
        let desc = t(locale, "settings_ai_model_desc");
        if state.matches(group, title, desc, "ai model 模型") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if ui
              .text_input(&mut state.ai_model)
              .w(220.0)
              .response()
              .changed()
            {
              ai_changed = true;
            }
          });
        }
        let title = t(locale, "settings_ai_base_url");
        let desc = t(locale, "settings_ai_base_url_desc");
        if state.matches(group, title, desc, "ai base url endpoint 接口 地址") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if ui
              .text_input(&mut state.ai_base_url)
              .w(260.0)
              .response()
              .changed()
            {
              ai_changed = true;
            }
          });
        }
        let title = t(locale, "settings_ai_name");
        let desc = t(locale, "settings_ai_name_desc");
        if state.matches(group, title, desc, "ai name display 名称 显示") {
          if !shown {
            state_marker(ui, locale, group_title);
            shown = true;
          }
          setting_row(ui, title, desc, |ui| {
            if ui
              .text_input(&mut state.ai_name)
              .w(220.0)
              .response()
              .changed()
            {
              ai_changed = true;
            }
          });
        }
        if ai_changed {
          let result = easycsv_core::config::save_ai_config(
            state.ai_provider.trim(),
            state.ai_model.trim(),
            state.ai_base_url.trim(),
            state.ai_name.trim(),
            &state.ai_models,
          );
          state.ai_error = result.err();
        }
        if let Some(error) = &state.ai_error {
          ui.text(format!("{}: {}", t(locale, "settings_save_failed"), error))
            .text_sm()
            .text_color(theme.danger);
        }
        if query_empty {
          ui.container(
            Style::row()
              .w_fill()
              .px(8.0)
              .py(8.0),
          )
          .children(|ui| {
            ui.text(t(locale, "settings_ai_note")).text_sm().muted();
          });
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
