//! M4 batch file tools. First slice: unified format conversion (design 093).

pub mod convert;

use convert::{ConvertToolState, LastConvertRecord};

pub struct ToolsState {
  pub convert: ConvertToolState,
}

impl ToolsState {
  pub fn new(last_convert: Option<LastConvertRecord>) -> Self {
    ToolsState {
      convert: ConvertToolState::new(last_convert),
    }
  }
}
