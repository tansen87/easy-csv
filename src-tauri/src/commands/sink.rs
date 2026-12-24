use easycsv_core::events::{CoreEvent, EventSink};
use tauri::{AppHandle, Emitter};

/// Forwards core events to the legacy Tauri frontend using the original event names/payloads.
pub struct TauriSink(pub AppHandle);

impl EventSink for TauriSink {
  fn emit(&self, event: CoreEvent) {
    let name = event.name();
    match event {
      CoreEvent::AiStream(payload)
      | CoreEvent::ConvertProgress(payload)
      | CoreEvent::PluginProgress(payload)
      | CoreEvent::UpdateProgress(payload) => {
        let _ = self.0.emit(name, payload);
      }
    }
  }
}
