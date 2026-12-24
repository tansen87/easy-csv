//! M4 batch file tools. First slice: unified format conversion (design 093).

pub mod convert;
pub mod simple;

use convert::{ConvertToolState, LastConvertRecord};
use simple::SimpleToolsState;

pub struct ToolsState {
  pub convert: ConvertToolState,
  pub simple: SimpleToolsState,
}

impl ToolsState {
  pub fn new(last_convert: Option<LastConvertRecord>) -> Self {
    ToolsState {
      convert: ConvertToolState::new(last_convert),
      simple: SimpleToolsState::new(),
    }
  }
}
