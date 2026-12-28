//! M4 batch file tools. First slice: unified format conversion (design 093).

pub mod batch_cat;
pub mod convert;
pub mod duckdb;
pub mod modal;
pub mod simple;
pub mod simple_ui;
pub mod templates;

use convert::{ConvertToolState, LastConvertRecord};
use duckdb::DuckdbState;
use simple::SimpleToolsState;
use templates::TemplatesState;

pub struct ToolsState {
  pub convert: ConvertToolState,
  pub simple: SimpleToolsState,
  pub templates: TemplatesState,
  pub duckdb: DuckdbState,
}

impl ToolsState {
  pub fn new(last_convert: Option<LastConvertRecord>) -> Self {
    ToolsState {
      convert: ConvertToolState::new(last_convert),
      simple: SimpleToolsState::new(),
      templates: TemplatesState::default(),
      duckdb: DuckdbState::default(),
    }
  }
}
