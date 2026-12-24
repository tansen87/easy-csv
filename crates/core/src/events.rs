//! Event sink shared by core business modules.
//!
//! Tauri used to `app.emit(name, payload)` directly. Core now reports progress through
//! [`EventSink`], and each shell decides how to deliver it:
//! - `src-tauri` wraps `AppHandle` and emits the original event name/payload;
//! - the native CPUI app forwards the event into its UI channel.

use serde_json::Value;

#[derive(Debug, Clone)]
pub enum CoreEvent {
  /// `ai-stream`: one delta / terminal frame of a streaming completion.
  AiStream(Value),
  /// `convert-progress`: per-file progress of the unified format converter.
  ConvertProgress(Value),
  /// `plugin://progress`: download/verify progress of a plugin install.
  PluginProgress(Value),
  /// `gitee-update-progress`: download/install progress of a Gitee update.
  UpdateProgress(Value),
}

impl CoreEvent {
  pub fn name(&self) -> &'static str {
    match self {
      CoreEvent::AiStream(_) => "ai-stream",
      CoreEvent::ConvertProgress(_) => "convert-progress",
      CoreEvent::PluginProgress(_) => "plugin://progress",
      CoreEvent::UpdateProgress(_) => "gitee-update-progress",
    }
  }

  pub fn payload(&self) -> &Value {
    match self {
      CoreEvent::AiStream(payload)
      | CoreEvent::ConvertProgress(payload)
      | CoreEvent::PluginProgress(payload)
      | CoreEvent::UpdateProgress(payload) => payload,
    }
  }
}

pub trait EventSink: Send + Sync + 'static {
  fn emit(&self, event: CoreEvent);
}

/// Discards every event; useful for CLI/tests.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopSink;

impl EventSink for NoopSink {
  fn emit(&self, _event: CoreEvent) {}
}