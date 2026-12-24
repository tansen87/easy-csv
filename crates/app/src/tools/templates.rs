//! M4 pipeline template dialog: list/save/apply/delete canvas templates via
//! core `storage::{load,save,delete}_pipeline_template`.

use cpui::Ui;

use crate::i18n::{Locale, t};

pub const TEMPLATES_DIALOG_KEY: &str = "tool-templates";

#[derive(Clone, Debug)]
pub struct TemplateEntry {
  pub id: String,
  pub name: String,
  pub description: String,
  pub created: String,
  pub updated: String,
  pub graph: serde_json::Value,
}

impl TemplateEntry {
  pub fn from_json(value: &serde_json::Value) -> Option<Self> {
    let id = value.get("id")?.as_str()?.to_string();
    let graph = value.get("graph")?.clone();
    if !graph.is_object() {
      return None;
    }
    let text = |key: &str| {
      value
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
    };
    Some(TemplateEntry {
      id,
      name: text("name"),
      description: text("description"),
      created: text("created"),
      updated: text("updated"),
      graph,
    })
  }

  pub fn to_json(&self) -> serde_json::Value {
    serde_json::json!({
      "id": self.id,
      "name": self.name,
      "description": self.description,
      "created": self.created,
      "updated": self.updated,
      "graph": self.graph,
    })
  }
}

pub fn parse_templates(json: &str) -> Result<Vec<TemplateEntry>, String> {
  let raw: serde_json::Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
  let list = raw
    .as_array()
    .ok_or_else(|| "templates payload is not an array".to_string())?;
  Ok(list.iter().filter_map(TemplateEntry::from_json).collect())
}

#[derive(Default)]
pub struct TemplatesState {
  pub templates: Vec<TemplateEntry>,
  pub loaded: bool,
  pub loading: bool,
  pub name: String,
  pub description: String,
  pub message: Option<String>,
}

pub enum TemplateAction {
  Load,
  SaveCurrent { name: String, description: String },
  Delete(String),
  Apply(serde_json::Value),
}

impl TemplatesState {
  pub fn apply_loaded(&mut self, result: Result<String, String>) {
    self.loading = false;
    self.loaded = true;
    match result {
      Ok(json) => match parse_templates(&json) {
        Ok(list) => {
          self.templates = list;
          self.message = None;
        }
        Err(error) => {
          self.templates.clear();
          self.message = Some(error);
        }
      },
      Err(error) => {
        self.templates.clear();
        self.message = Some(error);
      }
    }
  }
}

pub fn render_templates_dialog(
  ui: &mut Ui<'_>,
  state: &mut TemplatesState,
  locale: Locale,
  active_running: bool,
) -> Vec<TemplateAction> {
  let mut actions = Vec::new();
  if !ui.is_dialog_open(TEMPLATES_DIALOG_KEY) {
    return actions;
  }
  if !state.loaded && !state.loading {
    state.loading = true;
    actions.push(TemplateAction::Load);
  }
  let theme = ui.theme();
  let mut save_clicked = false;
  let mut apply_graph: Option<serde_json::Value> = None;
  let mut delete_id: Option<String> = None;
  let mut close_clicked = false;

  ui.dialog(TEMPLATES_DIALOG_KEY)
    .title(t(locale, "tool_templates"))
    .children(|ui| {
      ui.column().w(480.0).gap(8).children(|ui| {
        ui.text(t(locale, "templates_sub"))
          .text_sm()
          .text_color(theme.muted_foreground);
        ui.text(t(locale, "templates_save_section"))
          .font_medium()
          .text_color(theme.foreground);
        ui.text_input(&mut state.name)
          .placeholder(t(locale, "templates_name_placeholder"))
          .w_fill()
          .response();
        ui.text_input(&mut state.description)
          .placeholder(t(locale, "templates_desc_placeholder"))
          .w_fill()
          .response();
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          ui.spacer();
          if ui
            .button(t(locale, "templates_save_current"))
            .small()
            .primary()
            .disabled(active_running)
            .clicked()
          {
            save_clicked = true;
          }
        });
        if let Some(message) = &state.message {
          ui.text(message.clone()).text_sm().muted();
        }
        ui.text(format_args!(
          "{} ({})",
          t(locale, "templates_list_section"),
          state.templates.len()
        ))
        .font_medium()
        .text_color(theme.foreground);
        ui.scroll().w_fill().h(300.0).gap(6.0).children(|ui| {
          if state.loading && state.templates.is_empty() {
            ui.row().gap(8).items_center().children(|ui| {
              let _ = ui.spinner();
              ui.text(t(locale, "templates_loading")).text_sm().muted();
            });
          } else if state.templates.is_empty() {
            ui.text(t(locale, "templates_empty")).text_sm().muted();
          }
          for entry in &state.templates {
            ui.column()
              .w_fill()
              .gap(2)
              .p(8)
              .rounded(8)
              .border(1.0, theme.border)
              .children(|ui| {
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                  ui.text(entry.name.clone())
                    .font_medium()
                    .text_color(theme.foreground);
                  ui.spacer();
                  ui.text(entry.updated.clone()).text_sm().muted();
                });
                if !entry.description.is_empty() {
                  ui.text(entry.description.clone()).text_sm().muted();
                }
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                  if ui
                    .button(t(locale, "templates_apply"))
                    .small()
                    .outline()
                    .disabled(active_running)
                    .clicked()
                  {
                    apply_graph = Some(entry.graph.clone());
                  }
                  if ui
                    .button(t(locale, "versions_delete"))
                    .small()
                    .outline()
                    .disabled(active_running)
                    .clicked()
                  {
                    delete_id = Some(entry.id.clone());
                  }
                });
              });
          }
        });
        ui.row().w_fill().gap(8).items_center().children(|ui| {
          ui.spacer();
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

  if save_clicked {
    actions.push(TemplateAction::SaveCurrent {
      name: state.name.trim().to_string(),
      description: state.description.trim().to_string(),
    });
  }
  if let Some(graph) = apply_graph {
    actions.push(TemplateAction::Apply(graph));
  }
  if let Some(id) = delete_id {
    actions.push(TemplateAction::Delete(id));
  }
  if close_clicked {
    ui.close_dialog(TEMPLATES_DIALOG_KEY);
  }
  actions
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn templates_round_trip_and_parse_rejects_bad_payloads() {
    let entry = TemplateEntry {
      id: "tpl-1".into(),
      name: "clean".into(),
      description: "demo".into(),
      created: "c".into(),
      updated: "u".into(),
      graph: serde_json::json!({"version": 1, "nodes": [], "edges": []}),
    };
    let json = serde_json::json!([entry.to_json()]).to_string();
    let parsed = parse_templates(&json).expect("valid");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "clean");
    assert!(parse_templates("{}").is_err());
    assert!(parse_templates("not json").is_err());
  }
}
