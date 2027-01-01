use std::time::Duration;

use cpui::{
  Align, App, Appearance, Color, FileDialog, FileDialogOutcome, Frame, IconName, Key, Rect,
  Response, Shortcut, Side, Style, Theme, Ui, Widget,
};
use easycsv_core::commands::CommandSpec;
use easycsv_core::config::AppConfig;
use easycsv_core::update::UpdateInfo;

use crate::expression::{
  DUCKDB_SQL_DIALOG_KEY, DuckdbSqlAction, DuckdbSqlEditorState, DuckdbSqlTarget, EXPR_PAINT_TAG,
  EXPRESSION_DIALOG_KEY, ExpressionDialogAction, ExpressionEditorState, ExpressionTarget,
  SQL_PAINT_TAG, paint_expression_overlay, paint_sql_overlay, render_duckdb_sql_dialog,
  render_expression_dialog,
};
use crate::flow::{FlowFileInfo, FlowState, Tool};
use crate::history_dialog::{
  HISTORY_DIALOG_KEY, HistoryDialogAction, HistoryDialogState, render_history_dialog,
};
use crate::i18n::{Language, Locale, t, tr};
use crate::settings::{SETTINGS_DIALOG_KEY, SettingsAction, SettingsState, render_settings_dialog};
use crate::shortcuts::{ShortcutAction, ShortcutMap, combo_to_shortcut};
use crate::task::{self, AppEvent, TaskEngine};
use crate::tools::ToolsState;
use crate::tools::convert::{CONVERT_DIALOG_KEY, LastConvertRecord, render_convert_dialog};
use crate::tools::duckdb::{DUCKDB_PICK_FILE_KEY, render_duckdb_dialog};
use crate::tools::simple::{
  PICK_A_KEY, PICK_B_KEY, PICK_OUT_DIR_KEY, PICK_OUT_FILE_KEY, PICK_ROOTS_FILES_KEY,
  PICK_ROOTS_FOLDER_KEY, PickTarget, SimpleTool, render_simple_dialog,
};
use crate::tools::templates::{
  TEMPLATES_DIALOG_KEY, TemplateAction, TemplateEntry, render_templates_dialog,
};
use crate::workbench::render::{
  SimpleActions, SimpleExportDialogResult, SimpleExportDialogState, build_simple_export_path,
  render_bottom_dock, render_simple, render_simple_export_dialog,
};
use crate::workbench::viewdock::{ViewDockActions, render_view_dock};
use crate::workbench::{
  BranchStatus, DockTab, LogLevel, RunPhase, ViewPanel, Workbench, one_line, parse_versions,
};

const ABOUT_DIALOG_KEY: &str = "about-dialog";
const HELP_DIALOG_KEY: &str = "help-dialog";

/// Title-bar menu currently open (React MainMenu `activeMenu` / `execMenuOpen`),
/// used to paint the trigger's expanded state (`bg-primary/12 text-primary`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TitleMenu {
  File,
  Edit,
  Tools,
  Help,
  Run,
}

/// Title-bar menu trigger (MainMenu): 12px medium accent label, px-3 py-1.5,
/// rounded-md, hover accent/10, expanded bg-primary/12 + primary text.
fn menu_trigger<'a>(
  ui: &mut Ui<'a>,
  theme: &Theme,
  label: &str,
  enabled: bool,
  accent: bool,
  open: bool,
) -> Response {
  let color = if !enabled {
    theme.foreground.alpha(0.40)
  } else if accent || open {
    theme.accent
  } else {
    theme.muted_foreground
  };
  let ((), resp) = ui
    .container(
      Style::row()
        .h(26.0)
        .px(12.0)
        .items_center()
        .rounded(6.0)
        .bg(if enabled && open {
          theme.accent.alpha(0.12)
        } else {
          theme.accent.alpha(0.0)
        }),
    )
    .hover(|s| {
      if enabled && !open {
        s.bg(theme.accent.alpha(0.10))
      } else {
        s
      }
    })
    .children_with_response(|ui| {
      ui.text(label)
        .text_size(12.0)
        .font_medium()
        .text_color(color);
    });
  resp
}

/// Execute button (React MainMenu): opens the per-tab run panel; disabled
/// when the current pipeline is empty, muted with a pulsing 2px bottom line
/// while the active tab runs, and a 6px accent dot when another tab is active.
#[allow(clippy::too_many_arguments)]
fn run_menu_trigger<'a>(
  ui: &mut Ui<'a>,
  theme: &Theme,
  label: &str,
  enabled: bool,
  open: bool,
  busy: bool,
  busy_since: Option<std::time::Instant>,
  dot: bool,
) -> Response {
  let color = if !enabled {
    theme.foreground.alpha(0.40)
  } else if open {
    theme.accent
  } else if busy {
    theme.muted_foreground
  } else {
    theme.accent
  };
  let busy_phase = if enabled && busy && !open {
    busy_since.map(|since| {
      let elapsed = since.elapsed().as_secs_f32();
      ui.request_repaint_after(std::time::Duration::from_millis(33));
      (elapsed * 5.5).sin() * 0.5 + 0.5
    })
  } else {
    None
  };
  let ((), resp) = ui
    .container(
      Style::row()
        .h(26.0)
        .px(12.0)
        .gap(6.0)
        .items_center()
        .rounded(6.0)
        .bg(if enabled && open {
          theme.accent.alpha(0.12)
        } else {
          theme.accent.alpha(0.0)
        }),
    )
    .hover(|s| {
      if enabled && !open {
        s.bg(theme.accent.alpha(0.10))
      } else {
        s
      }
    })
    .children_with_response(|ui| {
      ui.text(label)
        .text_size(12.0)
        .font_medium()
        .text_color(color);
      if dot {
        ui.container(
          Style::row()
            .w(6.0)
            .h(6.0)
            .rounded(3.0)
            .bg(theme.accent),
        )
        .children(|_| {});
      }
      if let Some(phase) = busy_phase {
        ui.container(
          Style::row()
            .absolute()
            .left(0.0)
            .right(0.0)
            .bottom(0.0)
            .h(2.0)
            .bg(theme.accent.alpha(0.20 + 0.60 * phase)),
        )
        .children(|_| {});
      }
    });
  resp
}

/// 28px accent icon button in the title bar's right group (command search,
/// bottom dock, sidebar, settings): accent icon, accent/10 hover, accent/12
/// wash when its panel/dialog is active.
fn title_icon_button(
  ui: &mut Ui<'_>,
  theme: &Theme,
  icon: IconName,
  tooltip: &str,
  active: bool,
  enabled: bool,
  badge: bool,
) -> bool {
  let ((), resp) = ui
    .container(
      Style::row()
        .w(28.0)
        .h(28.0)
        .items_center()
        .justify_center()
        .rounded(6.0)
        .bg(if active {
          theme.accent.alpha(0.12)
        } else {
          theme.background.alpha(0.0)
        }),
    )
    .hover(|s| {
      if enabled && !active {
        s.bg(theme.accent.alpha(0.10))
      } else {
        s
      }
    })
    .children_with_response(|ui| {
      if enabled {
        ui.icon(icon).size(16.0).text_color(theme.accent);
      } else {
        ui.icon(icon)
          .size(16.0)
          .text_color(theme.foreground.alpha(0.35));
      }
      if badge {
        ui.container(
          Style::row()
            .absolute()
            .right(4.0)
            .top(4.0)
            .w(6.0)
            .h(6.0)
            .rounded(3.0)
            .bg(theme.danger),
        )
        .children(|_| {});
      }
      if active {
        ui.container(
          Style::row()
            .absolute()
            .left(8.0)
            .bottom(2.0)
            .w(12.0)
            .h(2.0)
            .rounded(1.0)
            .bg(theme.accent),
        )
        .children(|_| {});
      }
    });
  ui.tooltip(&resp, tooltip);
  enabled && resp.clicked()
}

fn rail_button(
  ui: &mut Ui<'_>,
  theme: &Theme,
  icon: IconName,
  tooltip: &str,
  active: bool,
  enabled: bool,
) -> bool {
  let ((), resp) = ui
    .container(
      Style::row()
        .w(26.0)
        .h(26.0)
        .items_center()
        .justify_center()
        .rounded(5.0)
        .bg(if active {
          theme.accent.alpha(0.12)
        } else {
          theme.surface.alpha(0.0)
        }),
    )
    .hover(|s| {
      if active {
        s
      } else {
        s.bg(theme.muted.alpha(0.60))
      }
    })
    .children_with_response(|ui| {
      ui.icon(icon).size(15.0).text_color(if !enabled {
        theme.muted_foreground.alpha(0.45)
      } else if active {
        theme.accent
      } else {
        theme.muted_foreground
      });
    });
  ui.tooltip(&resp, tooltip);
  enabled && resp.clicked()
}

/// Canvas tools rail (React FlowPanel, design 033): 34px floating card at the
/// left edge, vertically centred: box-select / pan toggle, divider, more menu
/// (fit canvas, zoom reset, dot grid). Replaces the old top toolbar row.
fn render_canvas_rail(ui: &mut Ui<'_>, flow: &mut FlowState, theme: &Theme, locale: Locale) {
  let dark = crate::theme::is_dark(theme);
  ui.container(
    Style::row()
      .absolute()
      .left(8.0)
      .top(0.0)
      .bottom(0.0)
      .w(34.0)
      .justify_center(),
  )
  .children(|ui| {
    ui.container(
      Style::column()
        .w(34.0)
        .p(3.0)
        .gap(2.0)
        .items_center()
        .rounded(9.0)
        .bg(theme.surface)
        .border(1.0, theme.border)
        .shadow(
          if dark { 0.0 } else { 2.0 },
          if dark { 0.0 } else { 1.0 },
          theme.foreground.alpha(0.05),
        ),
    )
    .children(|ui| {
      if rail_button(
        ui,
        theme,
        IconName::SquareCheck,
        t(locale, "canvas_tool_select"),
        flow.tool == Tool::Marquee,
        true,
      ) {
        flow.tool = Tool::Marquee;
      }
      if rail_button(
        ui,
        theme,
        IconName::Move,
        t(locale, "canvas_tool_pan"),
        flow.tool == Tool::Pan,
        true,
      ) {
        flow.tool = Tool::Pan;
      }
      if rail_button(
        ui,
        theme,
        if flow.canvas_locked {
          IconName::Lock
        } else {
          IconName::Unlock
        },
        if flow.canvas_locked {
          t(locale, "canvas_unlock")
        } else {
          t(locale, "canvas_lock")
        },
        flow.canvas_locked,
        true,
      ) {
        flow.canvas_locked = !flow.canvas_locked;
      }
      ui.container(Style::row().w(18.0).h(1.0).bg(theme.border))
        .children(|_| {});
      let ((), more_resp) = ui
        .container(
          Style::row()
            .w(26.0)
            .h(26.0)
            .items_center()
            .justify_center()
            .rounded(5.0),
        )
        .hover(|s| s.bg(theme.muted.alpha(0.60)))
        .children_with_response(|ui| {
          ui.icon(IconName::More)
            .size(15.0)
            .text_color(theme.muted_foreground);
        });
      ui.tooltip(&more_resp, t(locale, "canvas_tools"));
      ui.dropdown_menu(&more_resp).children(|ui| {
        if ui.menu_item(t(locale, "canvas_fit")).clicked() {
          flow.fit_view();
        }
        if ui.menu_item(t(locale, "canvas_zoom_reset")).clicked() {
          flow.reset_zoom();
        }
        if ui.menu_item(t(locale, "canvas_tidy")).clicked() {
          let _ = flow.tidy();
        }
        ui.menu_separator();
        if ui
          .menu_item(t(locale, "canvas_swap_buttons"))
          .checked(flow.swap_mouse_buttons)
          .clicked()
        {
          flow.swap_mouse_buttons = !flow.swap_mouse_buttons;
        }
        if ui
          .menu_item(t(locale, "canvas_dots"))
          .checked(flow.show_dots)
          .clicked()
        {
          flow.show_dots = !flow.show_dots;
        }
        if ui
          .menu_item(t(locale, "canvas_legend"))
          .checked(flow.show_legend)
          .clicked()
        {
          flow.show_legend = !flow.show_legend;
        }
      });
    });
  });
}

/// Title-bar close button, 46x36 like the React shell's `.titlebar-btn--close`.
struct TitleCloseButton;

impl Widget for TitleCloseButton {
  fn show(self, ui: &mut Ui<'_>) -> Response {
    let theme = ui.theme();
    let hovered = ui.local("title-shell-close-hover", || false);
    let ((), response) = ui
      .container(
        Style::row()
          .w(46.0)
          .h(36.0)
          .items_center()
          .justify_center()
          .bg(if hovered {
            Color::hex(0xC42B1C)
          } else {
            theme.background.alpha(0.0)
          }),
      )
      .children_with_response(|ui| {
        ui.icon(IconName::Close).size(12.0).text_color(if hovered {
          Color::hex(0xFFFFFF)
        } else {
          theme.muted_foreground
        });
      });
    if response.hovered() != hovered {
      ui.local_mut(
        "title-shell-close-hover",
        || false,
        |value| {
          *value = response.hovered();
        },
      );
      ui.request_repaint_after(Duration::from_millis(16));
    }
    response
  }
}

enum PaletteResult {
  None,
  Close,
  PickCommand(String),
  ShowCommandHelp(String),
  FocusNode(crate::flow::NodeId),
  OpenRecent(String),
  SwitchTab(usize),
}

enum PaletteEntry {
  Command(&'static CommandSpec),
  Step {
    node_id: crate::flow::NodeId,
    label: String,
    description: String,
  },
  Recent {
    path: String,
    label: String,
    description: String,
  },
  Tab {
    index: usize,
    label: String,
    description: String,
  },
}

/// Source ordering for equal search scores (React `SOURCE_ORDER`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PaletteSource {
  Command,
  Step,
  Tab,
  Recent,
}

/// 711 Han characters → pinyin initials, ported from React
/// `src/utils/pinyinInitials.ts` so `dk` matches 「打开文件」.
const PINYIN_CHARS: &str = "一三上下不与且丢两严个中串临为主举么义之也习书乱了二于云互五交享亮什仅今仍从仓他代令以件任份众会传估似但位低体何余作使例供依侧便保信修值假偏做停像允元充先克免兜入全共关其具典兼内再冒写冲决况准减几出击函分切划列则刚创删判别到制刷刻前剩剪割力功加务动助势勾匀包化匹区升单占卡印即卸历压原去参及双反发取变叠口句另只可史右号各合同名后向吗否含启告员周命和咒哈哪售唯商器四回因围国图在地址均坏块型域基堆填增墨声处备复外多够大天夫失头夹套好如始子字存学它安完定容宽密对寻导射将小少尚尝就尽尾屏展嵌工左差己已布希带帮常平年并序库应底度建开异式引张弹强归当录形征径待心必志快忽态怎思性总恢息您情想意慢成我或截户所扁手才打托执扩扫批找把抓折报拆拉拒拖拟择括拷拼拽持指按换据捷掉排接控推描提插搜撤操支收改放效散数整文斜断新方旁无日旧时明星映昨是显景暂暗暴更替最月有服望期未末本机权束杠条来板构析枚果查柱标栏树校样核根格框档检概模次止正此步殊段母每比永求汇没法泳洛流浅测浏浮消涉深混添清渐源溢滚滤点热然照片版牌特状独率环现理生用由画界留略疑白百的盖盘目直相省看着知短石码础确碧磁示禁离种称移程稍稳空突窗竖端符第等筛签简算管箭箱簿类粒粘精糊系素索累纠红级线组细终经结绘给络绝统继绪续缀缓编缘缩缺网置考而耗联聚背胭能脂脚自至致舍航色节英范莲获菜蓝藏虑虚血行补表被装裹要覆见规视览解言警计认记许设访证评诅识词试话询该详语误说请读调象贝败贴赖赭走起超跑距跟路跳踪身车转软轴载较辑输边达过运近返还这进远连述追退送适逆选透逐递途逗通速造遍道避部都配采里重量金钟钥链销锁错键长闭问闲间阅队降限除随隐隔集零需露青静非靠面音页项顺须预频题颜额风饼馈首验骤高默齐";
const PINYIN_INITIALS: &str = "yssxbyqdlygzclwzjmyzyxslleyyhwjxlsjjrcctdlyjrfzhcgsdwdthyzslgycbbxxzjpztxyycxkmdrqggqjdjnzmxcjkzjjcjhfqhlzgcspbdzskqsjglgjwdzsgybhpqsdzkyjxlyyqcjsffqbdkjlzksyhghtmhxmfhqgyzmhzhnswsqshywgtzdzjhkxyjdtzmscbfwdgdtfstjthrszzcxtawdrkmdxdsjxsscjjwpzqgzcjybxdbcpnbxkyddjkysyzdqgdlxzjdxbzkhtzsxzhxnqxymcwhjhsbscdtzkspzbzzbcljtnzkkpzczahjjdpjktmtcscczsgfxsszwxdxfpwrjsmxyzsxjzabgtzyyfwqwmbjqsgtlbgxmgczblsxyhggkdjgmczzcbsdmmbyqhmfyllqclfxsshtqjyygldrrzpbptzdlhxlsyyhjllybbdgpmzxskzzdsmcqbcsjlzcycswktcsdfddsqjsgjxbllzjhxssljhjxzxzjjhgljtjxxzhbysqwzkehljbynzjzzzshsjyflhclclxxxbbbzgyfjgsljyjjrjxsfzpzscshxgxywsqddxbbtlzzqcpjgltzsczrzzjjsbdgyjfhzjylsztssnxtzdtdtszbdbbdpclzljzylxscjzbwxjydjxcsygjlxlqjfkmyyxsxyptyefbksyzgmq";

fn pinyin_initials(text: &str) -> String {
  let mut out = String::new();
  for ch in text.chars() {
    if let Some(initial) = PINYIN_CHARS
      .chars()
      .zip(PINYIN_INITIALS.chars())
      .find(|(candidate, _)| *candidate == ch)
      .map(|(_, initial)| initial)
    {
      out.push(initial);
    }
  }
  out
}

impl PaletteEntry {
  fn label(&self) -> String {
    match self {
      PaletteEntry::Command(spec) => spec.name.clone(),
      PaletteEntry::Step { label, .. }
      | PaletteEntry::Recent { label, .. }
      | PaletteEntry::Tab { label, .. } => label.clone(),
    }
  }

  fn description(&self) -> String {
    match self {
      PaletteEntry::Command(spec) => spec.description.clone(),
      PaletteEntry::Step { description, .. }
      | PaletteEntry::Recent { description, .. }
      | PaletteEntry::Tab { description, .. } => description.clone(),
    }
  }

  fn description_display(&self, zh: bool) -> String {
    match self {
      PaletteEntry::Command(spec) => spec.description_for(zh).to_string(),
      _ => self.description(),
    }
  }

  fn source(&self) -> PaletteSource {
    match self {
      PaletteEntry::Command(_) => PaletteSource::Command,
      PaletteEntry::Step { .. } => PaletteSource::Step,
      PaletteEntry::Tab { .. } => PaletteSource::Tab,
      PaletteEntry::Recent { .. } => PaletteSource::Recent,
    }
  }

  fn source_label_key(&self) -> &'static str {
    match self {
      PaletteEntry::Command(_) => "palette_commands",
      PaletteEntry::Step { .. } => "palette_steps",
      PaletteEntry::Tab { .. } => "palette_tabs",
      PaletteEntry::Recent { .. } => "recent_files",
    }
  }

  fn has_help(&self) -> bool {
    matches!(self, PaletteEntry::Command(_))
  }

  fn keywords(&self) -> String {
    match self {
      PaletteEntry::Command(spec) => format!(
        "{} {} {} {} {}",
        spec.id,
        spec.name,
        spec.category,
        spec.description,
        spec.description_cn.as_deref().unwrap_or("")
      ),
      PaletteEntry::Step {
        label, description, ..
      } => format!("{label} {description}"),
      PaletteEntry::Recent { path, label, .. } => format!("{label} {path}"),
      PaletteEntry::Tab {
        label, description, ..
      } => format!("{label} {description}"),
    }
  }

  /// React `matchItem`: label exact/prefix/contains, pinyin initials, then
  /// description / keywords / group metadata.
  fn match_score(&self, query: &str, locale: Locale, zh: bool) -> Option<i32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
      return Some(0);
    }
    if q.chars().count() > 128 {
      return None;
    }
    let label = self.label().to_lowercase();
    if label == q {
      return Some(100);
    }
    if label.starts_with(&q) {
      return Some(80);
    }
    if label.contains(&q) {
      return Some(60);
    }
    if q.chars().all(|ch| ch.is_ascii_alphabetic()) {
      let initials = pinyin_initials(&self.label()).to_lowercase();
      if initials.len() >= q.len() && initials.contains(&q) {
        return Some(55);
      }
    }
    let meta = format!(
      "{} {} {}",
      self.description_display(zh),
      self.keywords(),
      t(locale, self.source_label_key())
    )
    .to_lowercase();
    if meta.contains(&q) {
      Some(30)
    } else {
      None
    }
  }
}

enum PaletteRow {
  Group {
    index: Option<&'static str>,
    label: String,
    count: usize,
  },
  Item(usize),
}

fn truncate_chars(text: &str, max: usize) -> String {
  let count = text.chars().count();
  let mut out: String = text.chars().take(max).collect();
  if count > max {
    out.push('…');
  }
  out
}

fn palette_keycap(ui: &mut Ui<'_>, label: &str, theme: &Theme) {
  ui.container(
    Style::row()
      .h(18.0)
      .min_w(18.0)
      .px(4.0)
      .items_center()
      .justify_center()
      .rounded(3.0)
      .border(1.0, theme.border),
  )
  .children(|ui| {
    ui.text(label)
      .mono()
      .text_size(10.0)
      .text_color(theme.muted_foreground.alpha(0.70));
  });
}

/// React `CommandPalette` (design 073/074): a 620px panel centred under the
/// menu-bar field, a directory grouped by the 14 command categories when the
/// query is empty, followed by 当前管道 / 最近文件 / 标签页, a ranked result list
/// while searching, hover-follow selection and a keycap footer.
/// Render a palette row label with the query match highlighted in accent.
/// Falls back to a single text run when the query is empty or not a literal
/// substring of the label.
fn palette_label(
  ui: &mut Ui<'_>,
  label: &str,
  query: &str,
  theme: &Theme,
  mono: bool,
) {
  let base_color = theme.foreground;
  let chars: Vec<char> = label.chars().collect();
  let lower: Vec<char> = chars
    .iter()
    .map(|c| c.to_lowercase().next().unwrap_or(*c))
    .collect();
  let needle: Vec<char> = query
    .trim()
    .chars()
    .map(|c| c.to_lowercase().next().unwrap_or(c))
    .collect();
  let mut hit = vec![false; chars.len()];
  let mut found_any = false;
  let mark_occurrences = |token: &[char], hit: &mut Vec<bool>, found: &mut bool| {
    if token.is_empty() || token.len() > lower.len() {
      return;
    }
    for start in 0..=lower.len() - token.len() {
      if lower[start..start + token.len()] == *token {
        for flag in &mut hit[start..start + token.len()] {
          *flag = true;
        }
        *found = true;
      }
    }
  };
  if !needle.is_empty() {
    // Prefer one contiguous match for the whole query, otherwise highlight
    // every whitespace-separated token that appears in the label.
    let before = found_any;
    mark_occurrences(&needle, &mut hit, &mut found_any);
    if !found_any && !before {
      for token in query.trim().split_whitespace() {
        let token: Vec<char> = token
          .chars()
          .map(|c| c.to_lowercase().next().unwrap_or(c))
          .collect();
        mark_occurrences(&token, &mut hit, &mut found_any);
      }
    }
    if !found_any {
      // Non-contiguous subsequence match (React scoreItem fuzzy highlight):
      // walk the label once and highlight the characters completing the query
      // in order.
      let mut positions = Vec::with_capacity(needle.len());
      let mut cursor = 0usize;
      for target in &needle {
        let mut found = None;
        let mut index = cursor;
        while index < lower.len() {
          if lower[index] == *target {
            found = Some(index);
            break;
          }
          index += 1;
        }
        match found {
          Some(index) => {
            positions.push(index);
            cursor = index + 1;
          }
          None => {
            positions.clear();
            break;
          }
        }
      }
      if positions.len() == needle.len() {
        for index in positions {
          hit[index] = true;
        }
        found_any = true;
      }
    }
  }
  if !found_any {
    let mut text = ui.text(label);
    text = if mono {
      text.mono().text_size(12.5).text_color(base_color)
    } else {
      text
        .text_size(13.0)
        .font_medium()
        .text_color(base_color)
    };
    text.truncate();
    return;
  }
  ui.row().gap(0.0).items_center().children(|ui| {
    let mut index = 0;
    while index < chars.len() {
      let matched = hit[index];
      let mut end = index + 1;
      while end < chars.len() && hit[end] == matched {
        end += 1;
      }
      let segment: String = chars[index..end].iter().collect();
      let mut text = ui.text(segment);
      text = if mono {
        text.mono().text_size(12.5)
      } else {
        text.text_size(13.0)
      };
      text = if matched {
        text.font_semibold().text_color(theme.accent)
      } else if mono {
        text.text_color(base_color)
      } else {
        text.font_medium().text_color(base_color)
      };
      index = end;
    }
  });
}

fn render_command_palette(
  ui: &mut Ui<'_>,
  locale: Locale,
  theme: &Theme,
  flow: &mut FlowState,
  recent_files: &[crate::recent::RecentFile],
  tabs: &[(String, String)],
  with_input: bool,
) -> PaletteResult {
  const CATEGORIES: [(&str, &str, &str, &str); 14] = [
    ("Explore & visualize", "01", "探查", "Explore"),
    ("Search & filter", "02", "筛选", "Filter"),
    ("Sort & deduplicate", "03", "排序去重", "Sort"),
    (
      "Add, transform, drop and move columns",
      "04",
      "列操作",
      "Columns",
    ),
    ("Aggregate", "05", "聚合", "Aggregate"),
    ("Transpose & pivot", "06", "转置透视", "Pivot"),
    ("Combine multiple CSV files", "07", "合并文件", "Combine"),
    (
      "Format, convert & recombobulate",
      "08",
      "格式转换",
      "Format",
    ),
    ("Split a CSV file into multiple", "09", "拆分", "Split"),
    ("Generate CSV files", "10", "生成", "Generate"),
    ("Output", "11", "输出", "Output"),
    ("Scripting", "12", "脚本", "Scripting"),
    ("Batch method", "13", "批量", "Batch"),
    ("Plugins", "14", "插件", "Plugins"),
  ];
  let trimmed_query = flow.palette_query.trim().to_string();
  let query = trimmed_query.to_lowercase();
  let searching = !query.is_empty();
  let zh = locale == Locale::Zh;
  let all = easycsv_core::commands::all_commands();

  // Contextual entries: current pipeline steps, recent files, open tabs.
  let mut step_entries: Vec<PaletteEntry> = Vec::new();
  let step_ids = flow.step_order();
  for node_id in step_ids {
    let Some(node) = flow.nodes.iter().find(|node| node.id == node_id) else {
      continue;
    };
    let spec = easycsv_core::commands::find_command(&node.command_id);
    let command_name = spec.map(|spec| spec.name.clone()).unwrap_or_else(|| {
      if node.command_id.is_empty() {
        node.expression.clone()
      } else {
        node.command_id.clone()
      }
    });
    if command_name.trim().is_empty() {
      continue;
    }
    let alias = node.label.trim();
    let label = if alias.is_empty() {
      command_name.clone()
    } else {
      alias.to_string()
    };
    let mut params: Vec<String> = Vec::new();
    if !node.expression.trim().is_empty() {
      params.push(node.expression.trim().to_string());
    }
    for (key, value) in &node.params {
      if !value.trim().is_empty() {
        params.push(format!("{key} {}", truncate_chars(value, 18)));
      }
      if params.len() >= 3 {
        break;
      }
    }
    let description = if params.is_empty() {
      command_name.clone()
    } else {
      format!("{command_name} · {}", params.join(" · "))
    };
    step_entries.push(PaletteEntry::Step {
      node_id,
      label,
      description,
    });
  }
  let tab_entries: Vec<PaletteEntry> = tabs
    .iter()
    .enumerate()
    .map(|(index, (label, description))| PaletteEntry::Tab {
      index,
      label: label.clone(),
      description: description.clone(),
    })
    .collect();
  let recent_entries: Vec<PaletteEntry> = recent_files
    .iter()
    .map(|file| PaletteEntry::Recent {
      path: file.path.clone(),
      label: file.name.clone(),
      description: file.path.clone(),
    })
    .collect();

  // Unified entry list: all commands in catalog order, then steps, tabs and
  // recent files (React `[...steps, ...tabs, ...recent, ...commands]`).
  let mut entries: Vec<PaletteEntry> = Vec::new();
  let mut command_entries: Vec<(usize, &'static CommandSpec)> = Vec::new();
  for spec in all {
    command_entries.push((entries.len(), spec));
    entries.push(PaletteEntry::Command(spec));
  }
  let mut step_indices = Vec::with_capacity(step_entries.len());
  for entry in step_entries {
    step_indices.push(entries.len());
    entries.push(entry);
  }
  let mut tab_indices = Vec::with_capacity(tab_entries.len());
  for entry in tab_entries {
    tab_indices.push(entries.len());
    entries.push(entry);
  }
  let mut recent_indices = Vec::with_capacity(recent_entries.len());
  for entry in recent_entries {
    recent_indices.push(entries.len());
    entries.push(entry);
  }

  let mut rows: Vec<PaletteRow> = Vec::new();
  if searching {
    // A query collapses the directory into one flat ranked list (React
    // `searchItems`): score desc, source order, then catalog order.
    let mut results: Vec<(usize, i32)> = entries
      .iter()
      .enumerate()
      .filter_map(|(index, entry)| {
        entry
          .match_score(&query, locale, zh)
          .map(|score| (index, score))
      })
      .collect();
    results.sort_by(|a, b| {
      b.1.cmp(&a.1)
        .then_with(|| entries[a.0].source().cmp(&entries[b.0].source()))
        .then_with(|| a.0.cmp(&b.0))
    });
    for (index, _) in results {
      rows.push(PaletteRow::Item(index));
    }
  } else {
    let mut known: Vec<&str> = Vec::new();
    for (key, index, zh_label, en_label) in CATEGORIES {
      let group: Vec<usize> = command_entries
        .iter()
        .filter(|(_, spec)| spec.category == key)
        .map(|(entry_index, _)| *entry_index)
        .collect();
      if group.is_empty() {
        continue;
      }
      known.push(key);
      rows.push(PaletteRow::Group {
        index: Some(index),
        label: if zh { zh_label } else { en_label }.to_string(),
        count: group.len(),
      });
      for entry_index in group {
        rows.push(PaletteRow::Item(entry_index));
      }
    }
    let rest: Vec<usize> = command_entries
      .iter()
      .filter(|(_, spec)| !known.iter().any(|key| *key == spec.category))
      .map(|(entry_index, _)| *entry_index)
      .collect();
    if !rest.is_empty() {
      rows.push(PaletteRow::Group {
        index: None,
        label: t(locale, "palette_commands").to_string(),
        count: rest.len(),
      });
      for entry_index in rest {
        rows.push(PaletteRow::Item(entry_index));
      }
    }
    for (label_key, indices) in [
      ("palette_steps", &step_indices),
      ("recent_files", &recent_indices),
      ("palette_tabs", &tab_indices),
    ] {
      if indices.is_empty() {
        continue;
      }
      rows.push(PaletteRow::Group {
        index: None,
        label: t(locale, label_key).to_string(),
        count: indices.len(),
      });
      for entry_index in indices {
        rows.push(PaletteRow::Item(*entry_index));
      }
    }
  }
  let flat_indices: Vec<usize> = rows
    .iter()
    .filter_map(|row| match row {
      PaletteRow::Item(index) => Some(*index),
      PaletteRow::Group { .. } => None,
    })
    .collect();
  let available_count = entries.len();

  let keys = ui.input().keys.clone();
  let preedit = !ui.input().preedit.is_empty();
  let shift = ui.input().shift;
  let flat_len = flat_indices.len();
  let mut selected = flow.palette_selected.min(flat_len.saturating_sub(1));
  if flat_len > 0 {
    if keys.contains(&Key::Down) {
      selected = if selected + 1 >= flat_len {
        0
      } else {
        selected + 1
      };
    }
    if keys.contains(&Key::Up) {
      selected = if selected == 0 {
        flat_len - 1
      } else {
        selected - 1
      };
    }
  }
  let mut picked: Option<usize> = None;
  let mut picked_help: Option<usize> = None;
  if keys.contains(&Key::Enter) && !preedit {
    if let Some(entry_index) = flat_indices.get(selected) {
      if shift && entries[*entry_index].has_help() {
        picked_help = Some(*entry_index);
      } else if !shift {
        picked = Some(*entry_index);
      }
    }
  }

  let mut clicked_item: Option<usize> = None;
  let mut row_rects: Vec<(usize, Rect)> = Vec::new();
  let mut panel_rect = Rect::new(0.0, 0.0, 0.0, 0.0);
  let mut closed = false;
  let mut query_changed = false;
  let window_size = ui.window_size();
  let panel_w = 620.0_f32.min((window_size.0 - 24.0).max(240.0));
  let max_list_h = 352.0_f32.min((window_size.1 - 180.0).max(60.0));
  let list_height = if rows.is_empty() {
    96.0
  } else {
    let mut height: f32 = 12.0;
    for row in &rows {
      height += match row {
        PaletteRow::Group { .. } => 28.0,
        PaletteRow::Item(_) => 34.0,
      };
    }
    height.clamp(60.0, max_list_h)
  };
  let mut item_idx = 0usize;
  ui.stack().absolute().inset(0.0).children(|ui| {
    let ((), backdrop) = ui
      .container(Style::column().w_fill().h_fill())
      .children_with_response(|ui| {
        ui.container(Style::row().w_fill().pt(42.0).justify_center())
          .children(|ui| {
            let ((), panel_resp) = ui
              .container(
                Style::column()
                  .w(panel_w)
                  .rounded(12.0)
                  .bg(crate::theme::popover(&theme))
                  .border(1.0, theme.border)
                  .shadow(36.0, 12.0, theme.foreground.alpha(0.20)),
              )
              .children_with_response(|ui| {
              if with_input {
                ui.row()
                  .w_fill()
                  .h(44.0)
                  .px(12.0)
                  .gap(8.0)
                  .items_center()
                  .children(|ui| {
                    ui.text(">").mono().text_size(14.0).text_color(theme.accent);
                    let resp = ui
                      .text_input(&mut flow.palette_query)
                      .placeholder(t(locale, "palette_placeholder"))
                      .unframed()
                      .mono()
                      .w_fill()
                      .autofocus()
                      .response();
                    if resp.changed() {
                      query_changed = true;
                    }
                    if !resp.focused() {
                      ui.focus(&resp);
                    }
                  });
                ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                  .children(|_| {});
              }
              ui.row()
                .w_fill()
                .h(34.0)
                .px(12.0)
                .gap(12.0)
                .items_center()
                .children(|ui| {
                  let (scope, detail) = if searching {
                    (
                      t(locale, "palette_search_scope").to_string(),
                      trimmed_query.clone(),
                    )
                  } else {
                    (
                      t(locale, "palette_directory").to_string(),
                      t(locale, "palette_directory_hint").to_string(),
                    )
                  };
                  ui.text(scope)
                    .text_size(10.5)
                    .font_medium()
                    .text_color(theme.foreground);
                  ui.text("·")
                    .text_size(10.5)
                    .text_color(theme.muted_foreground);
                  ui.container(Style::row().w_fill().items_center()).children(|ui| {
                    ui.text(detail)
                      .text_size(10.5)
                      .text_color(theme.muted_foreground)
                      .truncate();
                  });
                  if searching {
                    ui.text(format!("{} / {}", flat_indices.len(), available_count))
                      .mono()
                      .text_size(10.0)
                      .text_color(theme.muted_foreground.alpha(0.60));
                  }
                });
              ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                .children(|_| {});

              ui.scroll().w_fill().h(list_height).gap(0.0).children(|ui| {
                if flat_indices.is_empty() {
                  ui.column()
                    .w_fill()
                    .px(10.0)
                    .pt(24.0)
                    .pb(28.0)
                    .gap(6.0)
                    .children(|ui| {
                      ui.text(
                        t(locale, "palette_empty_title")
                          .replace("{query}", &trimmed_query),
                      )
                      .text_size(13.0)
                      .text_color(theme.foreground);
                      ui.text(t(locale, "palette_empty_hint"))
                        .text_size(11.5)
                        .text_color(theme.muted_foreground);
                    });
                } else {
                  for row in &rows {
                    match row {
                      PaletteRow::Group {
                        index,
                        label,
                        count,
                      } => {
                        ui.row()
                          .w_fill()
                          .h(28.0)
                          .px(10.0)
                          .gap(6.0)
                          .items_center()
                          .children(|ui| {
                            if let Some(index) = index {
                              ui.container(Style::row().w(20.0)).children(|ui| {
                                ui.text(*index)
                                  .mono()
                                  .text_size(9.5)
                                  .text_color(theme.muted_foreground.alpha(0.50));
                              });
                            }
                            ui.text(label.clone())
                              .text_size(11.0)
                              .font_medium()
                              .text_color(theme.muted_foreground);
                            ui.spacer();
                            ui.text(count.to_string())
                              .mono()
                              .text_size(10.0)
                              .text_color(theme.muted_foreground.alpha(0.70));
                          });
                      }
                      PaletteRow::Item(entry_index) => {
                        let Some(entry) = entries.get(*entry_index) else {
                          continue;
                        };
                        let is_active = item_idx == selected;
                        let label = entry.label();
                        let desc = one_line(&entry.description_display(zh));
                        let mono = matches!(
                          entry,
                          PaletteEntry::Command(_) | PaletteEntry::Step { .. }
                        );
                        let is_path = matches!(
                          entry,
                          PaletteEntry::Recent { .. } | PaletteEntry::Tab { .. }
                        );
                        let desc_mono = is_path || matches!(entry, PaletteEntry::Step { .. });
                        let ((), row_resp) = ui
                          .container(
                            Style::row()
                              .w_fill()
                              .h(34.0)
                              .px(10.0)
                              .gap(12.0)
                              .items_center()
                              .rounded(6.0)
                              .bg(if is_active {
                                theme.accent.alpha(0.10)
                              } else {
                                theme.surface.alpha(0.0)
                              }),
                          )
                          .children_with_response(|ui| {
                            ui.container(Style::row().w(2.0).h(18.0).rounded(1.0).bg(
                              if is_active {
                                theme.accent
                              } else {
                                theme.surface.alpha(0.0)
                              },
                            ))
                            .children(|_| {});
                            ui.container(Style::row().w_fill().items_center()).children(
                              |ui| {
                                palette_label(ui, &label, &query, &theme, mono);
                              },
                            );
                            ui.container(Style::row().max_w(220.0).items_center()).children(
                              |ui| {
                                let text = ui.text(desc.clone()).truncate();
                                let text = if desc_mono {
                                  text.mono().text_size(10.5)
                                } else {
                                  text.text_size(11.5)
                                };
                                text.text_color(if is_path {
                                  theme.muted_foreground.alpha(0.70)
                                } else {
                                  theme.muted_foreground
                                });
                              },
                            );
                            if searching {
                              ui.container(
                                Style::row().min_w(26.0).justify_end(),
                              )
                              .children(|ui| {
                                ui.text(t(locale, entry.source_label_key()).to_string())
                                  .mono()
                                  .text_size(10.0)
                                  .text_color(theme.muted_foreground.alpha(0.80));
                              });
                            }
                          });
                        row_rects.push((item_idx, row_resp.rect()));
                        if row_resp.clicked() {
                          clicked_item = Some(*entry_index);
                        }
                        item_idx += 1;
                      }
                    }
                  }
                }
              });
              ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.55)))
                .children(|_| {});
              ui.row()
                .w_fill()
                .h(34.0)
                .px(12.0)
                .gap(14.0)
                .items_center()
                .children(|ui| {
                  if flat_len > 0 {
                    ui.row().gap(6.0).items_center().children(|ui| {
                      ui.row().gap(2.0).items_center().children(|ui| {
                        palette_keycap(ui, "↑", theme);
                        palette_keycap(ui, "↓", theme);
                      });
                      ui.text(t(locale, "palette_navigate_hint"))
                        .text_size(11.0)
                        .text_color(theme.muted_foreground);
                    });
                    ui.row().gap(6.0).items_center().children(|ui| {
                      palette_keycap(ui, "↵", theme);
                      ui.text(t(locale, "palette_select_hint"))
                        .text_size(11.0)
                        .text_color(theme.muted_foreground);
                    });
                    let can_docs = flat_indices
                      .get(selected)
                      .is_some_and(|entry_index| entries[*entry_index].has_help());
                    ui.row().gap(6.0).items_center().children(|ui| {
                      palette_keycap(ui, "⇧↵", theme);
                      ui.text(t(locale, "command_docs"))
                        .text_size(11.0)
                        .text_color(if can_docs {
                          theme.muted_foreground
                        } else {
                          theme.muted_foreground.alpha(0.35)
                        });
                    });
                  }
                  ui.row().gap(6.0).items_center().children(|ui| {
                    palette_keycap(ui, "esc", theme);
                    ui.text(t(locale, "palette_close_hint"))
                      .text_size(11.0)
                      .text_color(theme.muted_foreground);
                  });
                });
            });
            panel_rect = panel_resp.rect();
          });
      });
    if backdrop.clicked() {
      closed = true;
    }
  });
  // CPUI's scroll layer captures the hit-tested hot widget, so the rows inside
  // `ui.scroll()` never report `hovered()`. React highlights whichever row the
  // pointer is over (activeIndex follows mouse movement) — reproduce that from
  // the rows' previous-frame rects, clipped to the list viewport, and only
  // when the pointer actually moved so arrow-key navigation is not stolen by a
  // still cursor.
  let pointer = ui.input().pointer;
  let pointer_moved = pointer.is_some() && pointer != flow.palette_pointer;
  // CPUI only reports a pointer on frames that carried pointer input; keep the
  // last known one across keyboard-only frames so a still cursor never counts
  // as "moved" after an arrow key or a query change.
  if pointer.is_some() {
    flow.palette_pointer = pointer;
  }
  if query_changed {
    flow.palette_selected = 0;
    return PaletteResult::None;
  }
  if pointer_moved {
    if let Some((px, py)) = pointer {
      let header_h = if with_input { 80.0 } else { 35.0 };
      let viewport_y = panel_rect.y + header_h;
      let in_viewport = panel_rect.w > 0.0
        && px >= panel_rect.x
        && px <= panel_rect.x + panel_rect.w
        && py >= viewport_y
        && py <= viewport_y + list_height;
      if in_viewport {
        if let Some((index, _)) = row_rects.iter().find(|(_, rect)| {
          rect.w > 0.0
            && px >= rect.x
            && px <= rect.x + rect.w
            && py >= rect.y
            && py <= rect.y + rect.h
        }) {
          if *index != selected {
            selected = *index;
            ui.request_repaint();
          }
        }
      }
    }
  }
  if let Some(entry_index) = picked_help {
    flow.close_palette();
    return match entries.get(entry_index) {
      Some(PaletteEntry::Command(spec)) => {
        PaletteResult::ShowCommandHelp(spec.id.clone())
      }
      _ => PaletteResult::None,
    };
  }
  if let Some(entry_index) = clicked_item.or(picked) {
    flow.palette_selected = flat_indices
      .iter()
      .position(|index| *index == entry_index)
      .unwrap_or(selected);
    let Some(entry) = entries.get(entry_index) else {
      return PaletteResult::None;
    };
    return match entry {
      PaletteEntry::Command(spec) => PaletteResult::PickCommand(spec.id.clone()),
      PaletteEntry::Step { node_id, .. } => PaletteResult::FocusNode(*node_id),
      PaletteEntry::Recent { path, .. } => PaletteResult::OpenRecent(path.clone()),
      PaletteEntry::Tab { index, .. } => PaletteResult::SwitchTab(*index),
    };
  }
  if closed {
    flow.close_palette();
    return PaletteResult::Close;
  }
  flow.palette_selected = selected;
  PaletteResult::None
}

fn kbd_chip(ui: &mut Ui<'_>, theme: &Theme, label: &str) {
  ui.container(
    Style::row()
      .h(18.0)
      .min_w(18.0)
      .px(6.0)
      .items_center()
      .justify_center()
      .rounded(4.0)
      .bg(theme.muted)
      .border(1.0, theme.border),
  )
  .children(|ui| {
    ui.text(label)
      .mono()
      .text_size(11.0)
      .text_color(theme.foreground);
  });
}

/// Run-menu row trailing action (React Execute menu: soft primary / danger).
#[derive(Clone, Copy)]
enum RunActionTone {
  Primary,
  Danger,
}

fn run_action_button(ui: &mut Ui<'_>, label: &str, tone: RunActionTone) -> bool {
  let theme = ui.theme().clone();
  let (bg, hover, fg) = match tone {
    RunActionTone::Primary => (theme.accent.alpha(0.10), theme.accent.alpha(0.15), theme.accent),
    RunActionTone::Danger => (theme.danger.alpha(0.08), theme.danger.alpha(0.14), theme.danger),
  };
  let ((), resp) = ui
    .container(
      Style::row()
        .h(22.0)
        .px(8.0)
        .items_center()
        .rounded(5.0)
        .bg(bg),
    )
    .hover(|s| s.bg(hover))
    .children_with_response(|ui| {
      ui.text(label.to_string())
        .text_size(11.0)
        .font_medium()
        .text_color(fg);
    });
  resp.clicked()
}

/// Tab run state used by the Execute menu groups (React `runs[tab.id].state`).
fn tab_run_state(tab: &crate::workbench::TabState) -> &'static str {
  if let Some(run) = &tab.run {
    match run.phase {
      RunPhase::Running => return "running",
      RunPhase::Queued => return "queued",
    }
  }
  if tab.run_error.is_some()
    || tab
      .branches
      .iter()
      .any(|branch| branch.status == BranchStatus::Failed)
  {
    "failed"
  } else {
    "idle"
  }
}

/// Branch plan labels for a tab (index, `step › step`), shared by the Execute
/// menu's branch picker.
fn tab_branch_names(tab: &crate::workbench::TabState) -> Vec<(usize, String)> {
  tab
    .flow
    .branches()
    .iter()
    .enumerate()
    .map(|(plan_index, ids)| {
      let names: Vec<String> = ids
        .iter()
        .filter_map(|id| {
          tab
            .flow
            .nodes
            .iter()
            .find(|node| node.id == *id)
            .map(|node| node.display_title())
        })
        .collect();
      (plan_index, names.join(" › "))
    })
    .collect()
}

/// React shell's EmptyState (design 032): copy + actions on the left, a paper
/// sample table with its pipeline strip on the right, centred in the page.
#[derive(Default)]
struct TabStripActions {
  switch_tab: Option<usize>,
  close_tab: Option<usize>,
  cancel_clicked: bool,
}

/// Floating document tab strip (React HomeView: absolute left-2 right-2 top-9
/// h-9, i.e. overlaid on the canvas top edge — never a separate layout row).
fn render_tab_strip(
  ui: &mut Ui<'_>,
  wb: &mut Workbench,
  active_idx: usize,
  locale: Locale,
  active_running: bool,
  rename_slot: &mut Option<(usize, String)>,
) -> TabStripActions {
  let mut actions = TabStripActions::default();
  if active_idx >= wb.tabs.len() {
    return actions;
  }
  let theme = ui.theme();
  let dark = crate::theme::is_dark(&theme);
  let mut rename_state = rename_slot.take();
  ui.container(
    Style::row()
      .absolute()
      .left(8.0)
      .right(8.0)
      .top(0.0)
      .h(36.0)
      .pl(6.0)
      .pr(6.0)
      .pt(4.0),
  )
  .children(|ui| {
    ui.row()
      .w_fill()
      .h(24.0)
      .gap(4.0)
      .items_center()
      .children(|ui| {
        let mut rename_start: Option<(usize, String)> = None;
        let mut rename_commit: Option<(usize, String)> = None;
        for idx in 0..wb.tabs.len() {
          let tab = &wb.tabs[idx];
          let label = tab.display_title(locale);
          let run_phase = tab.run.as_ref().map(|run| run.phase);
          let active = idx == active_idx;
          let mut tab_style = Style::row()
            .h(24.0)
            .max_w(220.0)
            .pl(9.0)
            .pr(4.0)
            .gap(6.0)
            .items_center()
            .rounded(4.0)
            .bg(if active {
              theme.surface.mix(theme.accent, if dark { 0.14 } else { 0.12 })
            } else {
              theme.surface.alpha(0.0)
            });
          if active {
            if dark {
              tab_style = tab_style.ring(1.0, theme.accent.alpha(0.30));
            } else {
              tab_style = tab_style.shadow(2.0, 1.0, theme.foreground.alpha(0.08));
            }
          }
          let renaming_this = rename_state
            .as_ref()
            .is_some_and(|(rename_idx, _)| *rename_idx == idx);
          let mut close_clicked = false;
          let ((), tab_resp) = ui
            .container(tab_style)
            .hover(|s| {
              if active {
                s
              } else {
                s.bg(theme.accent.alpha(0.10))
              }
            })
            .children_with_response(|ui| {
              if renaming_this {
                if let Some((_, buffer)) = rename_state.as_mut() {
                  let input_resp = ui
                    .text_input(buffer)
                    .w(120.0)
                    .h(22.0)
                    .response();
                  if input_resp.submitted() {
                    rename_commit = Some((idx, buffer.trim().to_string()));
                  }
                }
              } else {
                let mut text = ui
                  .text(label.clone())
                  .truncate()
                  .text_size(12.0)
                  .text_color(if active {
                    theme.accent
                  } else {
                    theme.muted_foreground
                  });
                if active {
                  text = text.font_medium();
                }
                drop(text);
                if let Some(phase) = run_phase {
                  let running = phase == RunPhase::Running;
                  let badge_bg = if active {
                    theme.background
                  } else if running {
                    theme.accent.alpha(0.10)
                  } else {
                    theme.muted
                  };
                  ui.container(
                    Style::row()
                      .h(16.0)
                      .px(5.0)
                      .items_center()
                      .rounded(8.0)
                      .bg(badge_bg),
                  )
                  .children(|ui| {
                    if running {
                      let _ = ui.spinner().size(9.0);
                    }
                    ui.text(match phase {
                      RunPhase::Queued => t(locale, "run_queued"),
                      RunPhase::Running => t(locale, "running"),
                    })
                    .text_size(10.0)
                    .font_medium()
                    .text_color(if running {
                      theme.accent
                    } else {
                      theme.muted_foreground
                    });
                    if tab.branches.len() > 1 {
                      let (done, total) = tab.branch_progress();
                      let current = tab
                        .current_branch()
                        .map(|slot| tab.branches[slot].index + 1)
                        .unwrap_or((done + 1).min(total));
                      ui.text(format!(" {current}/{total}"))
                        .mono()
                        .tabular_nums(true)
                        .text_size(10.0)
                        .text_color(if running {
                          theme.accent
                        } else {
                          theme.muted_foreground
                        });
                    }
                  });
                }
              }
              if !renaming_this && run_phase.is_none() {
                // Completion / failure pill (React tab run badge states:
                // success-soft / destructive/10, 10px medium).
                if tab.run_error.is_some() || tab.error.is_some() {
                  let ((), pill) = ui
                    .container(
                      Style::row()
                        .h(16.0)
                        .px(6.0)
                        .items_center()
                        .rounded(8.0)
                        .bg(theme.danger.alpha(0.10)),
                    )
                    .children_with_response(|ui| {
                      ui.text(t(locale, "run_state_failed"))
                        .text_size(10.0)
                        .font_medium()
                        .text_color(theme.danger);
                    });
                  ui.tooltip(&pill, t(locale, "run_failed"));
                } else if tab.result.is_some() {
                  let ((), pill) = ui
                    .container(
                      Style::row()
                        .h(16.0)
                        .px(6.0)
                        .items_center()
                        .rounded(8.0)
                        .bg(theme.success.alpha(0.10)),
                    )
                    .children_with_response(|ui| {
                      ui.text(t(locale, "run_state_done"))
                        .text_size(10.0)
                        .font_medium()
                        .text_color(theme.success);
                    });
                  ui.tooltip(&pill, t(locale, "run_ok"));
                }
                if tab.result_unread {
                  let ((), dot) = ui
                    .container(
                      Style::row()
                        .w(7.0)
                        .h(7.0)
                        .rounded(4.0)
                        .bg(theme.accent),
                    )
                    .children_with_response(|_| {});
                  ui.tooltip(&dot, t(locale, "dock_result"));
                }
              }
              if !renaming_this {
                // React always renders the close button, even for a single tab.
                if ui
                  .button("")
                  .icon(IconName::Close)
                  .small()
                  .ghost()
                  .icon_only()
                  .tooltip(t(locale, "header_close"))
                  .clicked()
                {
                  actions.close_tab = Some(idx);
                  close_clicked = true;
                }
              }
            });
          if tab_resp.double_clicked() && !renaming_this {
            rename_start = Some((idx, label.clone()));
          }
          if tab_resp.clicked() && !close_clicked {
            actions.switch_tab = Some(idx);
          }
        }
        if rename_state.is_some() && ui.input().keys.contains(&Key::Escape) {
          rename_state = None;
        }
        if let Some((idx, title)) = rename_commit {
          if idx < wb.tabs.len() && !title.is_empty() {
            wb.tabs[idx].title = title;
          }
          rename_state = None;
        }
        if let Some((idx, label)) = rename_start {
          rename_state = Some((idx, label));
        }
        // Run readout (design 086): branch elapsed time + cancel sit at the
        // right end of the floating tab strip.
        if active_running {
          if let Some(run) = &wb.tabs[active_idx].run {
            let cancelling = run.cancelling;
            ui.spacer();
            if run.phase == RunPhase::Running {
              let _ = ui.spinner();
              ui.text(format!(
                "{} {:.1}s",
                t(locale, "running"),
                run.started_at.elapsed().as_secs_f32()
              ))
              .mono()
              .tabular_nums(true)
              .text_size(10.5)
              .text_color(theme.muted_foreground);
              let branch_count = wb.tabs[active_idx].branches.len();
              if branch_count > 1 {
                let (done, total) = wb.tabs[active_idx].branch_progress();
                let current = wb.tabs[active_idx]
                  .current_branch()
                  .map(|slot| wb.tabs[active_idx].branches[slot].index + 1)
                  .unwrap_or((done + 1).min(total));
                ui.text(format!("· {current}/{total}"))
                  .mono()
                  .tabular_nums(true)
                  .text_size(10.5)
                  .text_color(theme.muted_foreground);
              }
            } else {
              ui.text(format!("{}…", t(locale, "run_queued")))
                .text_size(10.5)
                .text_color(theme.muted_foreground);
            }
            let ((), cancel_resp) = ui
              .container(
                Style::row()
                  .h(20.0)
                  .px(6.0)
                  .gap(4.0)
                  .items_center()
                  .rounded(4.0),
              )
              .hover(|s| s.bg(theme.danger.alpha(0.10)))
              .children_with_response(|ui| {
                ui.icon(IconName::Stop)
                  .size(10.0)
                  .text_color(if cancelling {
                    theme.danger.alpha(0.45)
                  } else {
                    theme.danger
                  });
                ui.text(t(locale, "cancel"))
                  .text_size(10.0)
                  .font_medium()
                  .text_color(if cancelling {
                    theme.danger.alpha(0.45)
                  } else {
                    theme.danger
                  });
              });
            if !cancelling && cancel_resp.clicked() {
              actions.cancel_clicked = true;
            }
          }
        }
      });
  });
  *rename_slot = rename_state;
  actions
}

/// The pill caption names the step the NEXT click will install (design 027
/// §11.2); once everything is on the canvas it points at the run button.
fn demo_reveal_caption(locale: Locale, revealed: usize) -> &'static str {
  match revealed {
    0 => t(locale, "onboarding_demo_reveal_action1"),
    1 => t(locale, "onboarding_demo_reveal_action2"),
    _ => t(locale, "onboarding_demo_reveal_action3"),
  }
}

fn render_empty_state(
  ui: &mut Ui<'_>,
  locale: Locale,
  theme: &Theme,
  recent_files: &[crate::recent::RecentFile],
  recent_flows: &[crate::tools::templates::TemplateEntry],
  recent_open: &mut Option<String>,
  import_clicked: &mut bool,
  flow_open: &mut Option<String>,
  task_tool: &mut Option<SimpleTool>,
  convert_clicked: &mut bool,
  sample_clicked: &mut bool,
  open_clicked: &mut bool,
) {
  let paper = crate::theme::paper(theme);
  let paper_rule = theme.foreground.mix(paper, 0.08);

  // Every task has a wired callback (React EmptyState TASK_DEFS), so the
  // six-row task index is always shown. Sheet and task card stretch to the
  // same height (React `items-stretch`): 20 padding + 16 heading + 8 gap
  // + 6×48 rows + 5 dividers + 12 gap + 1 rule + 12 pt + 16 hint + 20 padding.
  const CARD_H: f32 = 397.0;
  const TASKS_W: f32 = 300.0;
  const TASKS: [(&str, &str); 6] = [
    ("empty_task_merge", "empty_task_merge_desc"),
    ("empty_task_merge_excel", "empty_task_merge_excel_desc"),
    ("empty_task_batch_search", "empty_task_batch_search_desc"),
    ("empty_task_convert", "empty_task_convert_desc"),
    ("empty_task_diff", "empty_task_diff_desc"),
    ("empty_task_split_bad_rows", "empty_task_split_bad_rows_desc"),
  ];
  const SHEET_COLUMNS: [&str; 8] = ["A", "B", "C", "D", "E", "F", "G", "H"];

  let window = ui.window_size();
  let content_w = (window.0 - 48.0).min(1112.0).max(340.0);
  let has_recent = !recent_files.is_empty() || !recent_flows.is_empty();

  ui.stack().w_fill().fill().children(|ui| {
    ui.row()
      .w_fill()
      .fill()
      .justify_center()
      .items_center()
      .children(|ui| {
        ui.column().w(content_w).children(|ui| {
          ui.row().w_fill().gap(20.0).items_center().children(|ui| {
            // The sheet: a clean raised surface with quiet ledger marks
            // (design 032, reworked by 097).
            let mut sheet = ui
              .column()
              .w_fill()
              .h(CARD_H)
              .rounded(16.0)
              .bg(paper)
              .border(1.0, theme.border);
            if !crate::theme::is_dark(theme) {
              sheet = sheet.shadow(3.0, 1.0, theme.foreground.alpha(0.04));
            }
            sheet.overflow_hidden().children(|ui| {
              // Header: formats left, import + GitHub star links right.
              ui.row()
                .w_fill()
                .h(44.0)
                .px(20.0)
                .gap(12.0)
                .items_center()
                .children(|ui| {
                  ui.text(t(locale, "empty_formats"))
                    .mono()
                    .text_size(11.0)
                    .text_color(theme.muted_foreground);
                  ui.spacer();
                  if ui
                    .button(t(locale, "empty_import_flow"))
                    .small()
                    .link()
                    .clicked()
                  {
                    *import_clicked = true;
                  }
                  ui.container(Style::row().w(1.0).h(12.0).bg(theme.border))
                    .children(|_| {});
                  let ((), github_resp) = ui
                    .container(
                      Style::row()
                        .h(22.0)
                        .px(6.0)
                        .gap(6.0)
                        .items_center()
                        .rounded(5.0),
                    )
                    .hover(|s| s.bg(theme.muted.alpha(0.6)))
                    .children_with_response(|ui| {
                      ui.icon(IconName::Star)
                        .size(14.0)
                        .text_color(theme.muted_foreground);
                      ui.text(t(locale, "star_github"))
                        .text_size(12.0)
                        .text_color(theme.muted_foreground);
                    });
                  if github_resp.clicked() {
                    let _ = easycsv_core::update::open_release_url(
                      "https://github.com/tansen87/easy-csv",
                    );
                  }
                });
              ui.container(Style::row().w_fill().h(1.0).bg(paper_rule))
                .children(|_| {});
              // Body: title, subtitle, entry actions, drop hint.
              ui.column()
                .w_fill()
                .h(CARD_H - 78.0)
                .justify_center()
                .items_start()
                .px(32.0)
                .children(|ui| {
                  ui.text(t(locale, "empty_title"))
                    .text_size(28.0)
                    .line_height(35.0)
                    .letter_spacing(-0.4)
                    .font_medium()
                    .text_color(theme.foreground);
                  ui.container(Style::row().h(10.0)).children(|_| {});
                  ui.text(t(locale, "empty_subtitle"))
                    .w_fill()
                    .text_size(13.0)
                    .line_height(20.0)
                    .text_color(theme.muted_foreground);
                  ui.container(Style::row().h(32.0)).children(|_| {});
                  ui.row().gap(12.0).items_center().children(|ui| {
                    if ui
                      .button(t(locale, "open_file"))
                      .primary()
                      .large()
                      .clicked()
                    {
                      *open_clicked = true;
                    }
                    if ui
                      .button(t(locale, "open_sample"))
                      .outline()
                      .large()
                      .clicked()
                    {
                      *sample_clicked = true;
                    }
                  });
                  ui.container(Style::row().h(20.0)).children(|_| {});
                  ui.row().gap(8.0).items_center().children(|ui| {
                    ui.icon(IconName::UploadLine)
                      .size(14.0)
                      .text_color(theme.muted_foreground);
                    ui.text(t(locale, "empty_drop_hint"))
                      .mono()
                      .text_size(11.0)
                      .text_color(theme.muted_foreground);
                  });
                });
              ui.container(Style::row().w_fill().h(1.0).bg(paper_rule))
                .children(|_| {});
              // Footer: ledger column letters A..H.
              ui.row().w_fill().h(32.0).items_center().children(|ui| {
                for (index, column) in SHEET_COLUMNS.iter().enumerate() {
                  if index > 0 {
                    ui.container(Style::column().w(1.0).h_fill().bg(paper_rule))
                      .children(|_| {});
                  }
                  ui.container(
                    Style::row().w_fill().h_fill().justify_center().items_center(),
                  )
                  .children(|ui| {
                    ui.text(*column)
                      .mono()
                      .text_size(10.0)
                      .text_color(theme.muted_foreground.alpha(0.7));
                  });
                }
              });
            });

            // Task index: every card opens an existing tool, so every card
            // has a working path to an output.
            ui.column()
              .w(TASKS_W)
              .h(CARD_H)
              .p(20.0)
              .rounded(16.0)
              .bg(paper.alpha(0.8))
              .border(1.0, theme.border)
              .children(|ui| {
                ui.text(t(locale, "empty_tasks_title"))
                  .text_size(12.0)
                  .font_medium()
                  .text_color(theme.muted_foreground);
                ui.container(Style::row().h(8.0)).children(|_| {});
                for (index, (title_key, desc_key)) in TASKS.iter().enumerate() {
                  if index > 0 {
                    ui.container(
                      Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.6)),
                    )
                    .children(|_| {});
                  }
                  let ((), row_resp) = ui
                    .container(
                      Style::row()
                        .w_fill()
                        .h(48.0)
                        .px(4.0)
                        .gap(12.0)
                        .items_center()
                        .rounded(6.0),
                    )
                    .hover(|s| s.bg(theme.muted.alpha(0.35)))
                    .children_with_response(|ui| {
                      ui.text(format!("{:02}", index + 1))
                        .mono()
                        .tabular_nums(true)
                        .w(24.0)
                        .text_size(11.0)
                        .text_color(theme.muted_foreground.alpha(0.7));
                      ui.column().w_fill().children(|ui| {
                        ui.text(t(locale, *title_key))
                          .text_size(13.0)
                          .line_height(20.0)
                          .font_medium()
                          .text_color(theme.foreground);
                        ui.text(t(locale, *desc_key))
                          .text_size(12.0)
                          .line_height(16.0)
                          .text_color(theme.muted_foreground);
                      });
                      ui.icon(IconName::ArrowUpRight)
                        .size(14.0)
                        .text_color(theme.muted_foreground);
                    });
                  if row_resp.clicked() {
                    match index {
                      0 => *task_tool = Some(SimpleTool::CatCsv),
                      1 => *task_tool = Some(SimpleTool::MergeExcel),
                      2 => *task_tool = Some(SimpleTool::BatchSearch),
                      3 => *convert_clicked = true,
                      4 => *task_tool = Some(SimpleTool::CsvDiff),
                      _ => *task_tool = Some(SimpleTool::Separate),
                    }
                  }
                }
                ui.spacer();
                ui.container(Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.6)))
                  .children(|_| {});
                ui.container(Style::row().h(12.0)).children(|_| {});
                ui.text(t(locale, "empty_tasks_more_hint"))
                  .text_size(11.0)
                  .line_height(16.0)
                  .text_color(theme.muted_foreground);
              });
          });

          // Recent files and flows (React `hasRecent` section).
          if has_recent {
            ui.container(Style::row().w_fill().h(16.0)).children(|_| {});
            ui.container(Style::row().w_fill().h(1.0).bg(theme.border))
              .children(|_| {});
            ui.container(Style::row().w_fill().h(12.0)).children(|_| {});
            ui.row().w_fill().gap(32.0).items_start().children(|ui| {
              if !recent_files.is_empty() {
                ui.column().w_fill().children(|ui| {
                  ui.text(t(locale, "recent_files"))
                    .text_size(12.0)
                    .font_medium()
                    .text_color(theme.muted_foreground);
                  ui.container(Style::row().h(8.0)).children(|_| {});
                  let visible = recent_files.len().min(crate::recent::MAX_VISIBLE_RECENT);
                  for (index, file) in
          recent_files.iter().take(crate::recent::MAX_VISIBLE_RECENT).enumerate()
        {
                    let ((), row_resp) = ui
                      .container(
                        Style::row()
                          .w_fill()
                          .h(40.0)
                          .px(4.0)
                          .gap(10.0)
                          .items_center()
                          .rounded(7.0),
                      )
                      .hover(|s| s.bg(theme.muted.alpha(0.4)))
                      .children_with_response(|ui| {
                        ui.text(format!("{:02}", index + 1))
                          .mono()
                          .tabular_nums(true)
                          .w(28.0)
                          .text_size(11.0)
                          .text_color(theme.muted_foreground.alpha(0.7));
                        ui.column().w_fill().children(|ui| {
                          ui.text(file.name.clone())
                            .w_fill()
                            .truncate()
                            .text_size(13.0)
                            .line_height(20.0)
                            .text_color(theme.foreground);
                          ui.text(file.path.clone())
                            .w_fill()
                            .truncate()
                            .text_size(12.0)
                            .line_height(16.0)
                            .text_color(theme.muted_foreground);
                        });
                        ui.text(crate::recent::short_time(&file.opened_at))
                          .mono()
                          .tabular_nums(true)
                          .text_size(11.0)
                          .text_color(theme.muted_foreground);
                      });
                    if row_resp.clicked() {
                      *recent_open = Some(file.path.clone());
                    }
                    if index + 1 < visible {
                      ui.container(
                        Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.5)),
                      )
                      .children(|_| {});
                    }
                  }
                });
              }
              if !recent_flows.is_empty() {
                ui.column().w_fill().children(|ui| {
                  ui.text(t(locale, "empty_recent_flows"))
                    .text_size(12.0)
                    .font_medium()
                    .text_color(theme.muted_foreground);
                  ui.container(Style::row().h(8.0)).children(|_| {});
                  let visible = recent_flows.len().min(crate::recent::MAX_VISIBLE_RECENT);
                  for (index, flow) in
          recent_flows.iter().take(crate::recent::MAX_VISIBLE_RECENT).enumerate()
        {
                    let steps = flow
                      .graph
                      .get("nodes")
                      .and_then(|nodes| nodes.as_array())
                      .map(|nodes| nodes.len().saturating_sub(1))
                      .unwrap_or(0);
                    let ((), row_resp) = ui
                      .container(
                        Style::row()
                          .w_fill()
                          .h(40.0)
                          .px(4.0)
                          .gap(10.0)
                          .items_center()
                          .rounded(7.0),
                      )
                      .hover(|s| s.bg(theme.muted.alpha(0.4)))
                      .children_with_response(|ui| {
                        ui.text(flow.name.clone())
                          .w_fill()
                          .truncate()
                          .text_size(13.0)
                          .line_height(20.0)
                          .text_color(theme.foreground);
                        ui.text(format!(
                          "{} {}",
                          steps,
                          t(locale, "simple_step_unit")
                        ))
                        .mono()
                        .tabular_nums(true)
                        .text_size(11.0)
                        .text_color(theme.muted_foreground);
                        ui.text(crate::recent::short_time(&flow.updated))
                          .mono()
                          .tabular_nums(true)
                          .text_size(11.0)
                          .text_color(theme.muted_foreground);
                      });
                    if row_resp.clicked() {
                      *flow_open = Some(flow.id.clone());
                    }
                    if index + 1 < visible {
                      ui.container(
                        Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.5)),
                      )
                      .children(|_| {});
                    }
                  }
                });
              }
            });
          }
        });
      });
  });
}

pub struct NativeApp {
  appearance: Appearance,
  appearance_dirty: bool,
  language: Language,
  accent: String,
  accent_dirty: bool,
  tasks: TaskEngine,
  xan: Option<bool>,
  fallback_delimiter: String,
  force_delimiter: bool,
  wb: Workbench,
  tools: ToolsState,
  settings: SettingsState,
  shortcuts: ShortcutMap,
  expression: ExpressionEditorState,
  duckdb_sql: DuckdbSqlEditorState,
  pending_update_toast: Option<(String, String, bool)>,
  notice: Option<String>,
  recent_files: Vec<crate::recent::RecentFile>,
  /// Inline tab rename `(tab index, edit buffer)` (double-click a tab).
  tab_rename: Option<(usize, String)>,
  about_open: bool,
  /// Landing "Recent flows" replay waiting for the picked file to load.
  pending_replay_flow: Option<PendingReplayFlow>,
  /// Sample reveal pill state (design 027 §11.2), while the demo builds.
  demo_reveal: Option<DemoReveal>,
  help_open: bool,
  /// Command id shown in the help dialog (palette Shift+Enter / panel help).
  command_help: Option<String>,
  /// AI panel "Open settings": opened before the settings dialog renders on
  /// the following frame (CPUI dialog keys are consumed per frame).
  open_settings_from_ai: bool,
  history_dialog: HistoryDialogState,
  export_dialog_tab: Option<String>,
  auto_export_tab: Option<String>,
  simple_export: Option<SimpleExportDialogState>,
  pending_simple_export: Option<PendingSimpleExport>,
  /// Execute menu branch-picker sub-view: the tab whose branches are listed.
  run_picker_tab: Option<usize>,
  /// Open title-bar menu (trigger expanded-state highlight).
  open_menu: Option<TitleMenu>,
  /// Start of the active tab's in-flight run (Execute button busy line).
  run_busy_since: Option<std::time::Instant>,
  panel_state: crate::panel_state::PanelState,
}

#[derive(Clone)]
struct PendingSimpleExport {
  tab_id: String,
  format: String,
  delimiter: String,
  path: String,
  source_delimiter: String,
}

/// Landing "Recent flows" replay: a template graph waiting for the picked
/// CSV to finish loading (both open steps reset the tab's flow, so the
/// graph is applied in the `CsvLoaded` event).
struct PendingReplayFlow {
  tab_id: String,
  name: String,
  graph: serde_json::Value,
}

/// Sample-pipeline reveal (design 027 §11.2, main parity): the demo pipeline
/// installs itself one click at a time via the canvas pill. `revealed` counts
/// the steps already on the canvas; `Running` waits for the CSV load (or the
/// final click) to fire the single automatic run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DemoRevealStage {
  Steps,
  Running,
}

#[derive(Clone)]
struct DemoReveal {
  tab_id: String,
  revealed: usize,
  stage: DemoRevealStage,
  run_started: bool,
}

impl NativeApp {
  /// Install demo step `installed` (1-based) on the tab's canvas: the
  /// pre-configured command node plus the chain edge from the previous step
  /// (or the input node for the first). Mirrors main's builtin demo template:
  /// ① search 金额 non-empty ② dedup ③ groupby 地区 sum(col("金额")).
  fn install_demo_step(&mut self, tab_idx: usize, installed: usize, locale: Locale) {
    const DEMO_STEPS: [(&str, &[(&str, &str)]); 3] = [
      ("search", &[("select", "金额"), ("non-empty", "true")]),
      ("dedup", &[]),
      (
        "groupby",
        &[
          ("columns", "地区"),
          ("expression", "sum(col(\"金额\")) as \"金额合计\""),
        ],
      ),
    ];
    const DEMO_LABELS: [&str; 3] = [
      "builtin_step_search_amount",
      "builtin_step_dedup",
      "builtin_step_group_by_region",
    ];
    if installed == 0 || installed > DEMO_STEPS.len() || tab_idx >= self.wb.tabs.len() {
      return;
    }
    let index = installed - 1;
    let (command_id, params) = DEMO_STEPS[index];
    let label = t(locale, DEMO_LABELS[index]).to_string();
    let params: Vec<(&str, String)> = params
      .iter()
      .map(|(name, value)| (*name, (*value).to_string()))
      .collect();
    let flow = &mut self.wb.tabs[tab_idx].flow;
    let Some(new_id) = flow.add_quick_command(command_id, &params, &label) else {
      return;
    };
    let from = if installed == 1 {
      flow
        .nodes
        .iter()
        .find(|node| node.kind == crate::flow::model::NodeKind::Input)
        .map(|node| node.id)
    } else {
      let order = flow.step_order();
      order.get(installed - 2).copied()
    };
    if let Some(from) = from {
      flow
        .edges
        .push(crate::flow::model::FlowEdge { from, to: new_id });
    }
  }

  /// Fire the demo's single automatic run ("跑一遍" click). If the sample CSV
  /// has not been read yet (or a run is active), the stage moves to `Running`
  /// and the CsvLoaded hook starts the run once the data lands.
  fn demo_start_run(&mut self, locale: Locale, active_running: bool) {
    let Some(demo) = self.demo_reveal.clone() else {
      return;
    };
    if demo.stage != DemoRevealStage::Steps {
      return;
    }
    let Some(idx) = self.wb.tab_index(&demo.tab_id) else {
      self.demo_reveal = None;
      return;
    };
    let ready = self.wb.tabs[idx].file.is_some() && !active_running;
    if ready && self.wb.start_run(&mut self.tasks, idx, locale, self.xan) {
      if let Some(state) = self.demo_reveal.as_mut() {
        state.stage = DemoRevealStage::Running;
        state.run_started = true;
      }
    } else if ready {
      self.demo_reveal = None;
    } else if let Some(state) = self.demo_reveal.as_mut() {
      state.stage = DemoRevealStage::Running;
    }
  }

  pub fn new() -> Self {
    let config = easycsv_core::config::load_config().unwrap_or_default();
    let fallback_delimiter = config.default_delimiter.unwrap_or_else(|| ",".to_string());
    let force_delimiter = config.auto_detect_delimiter == Some(false);
    let no_headers = config.no_headers.unwrap_or(false);
    let max_concurrent = config
      .max_concurrent_runs
      .unwrap_or(crate::workbench::DEFAULT_MAX_CONCURRENT as u32) as usize;
    let mut wb = Workbench::new(max_concurrent);
    // Restore the remembered dock layout (bottom dock open/height/maximized
    // and the active right-side view panel) from `data/panel-state.json`.
    let initial_panel = crate::panel_state::load();
    wb.dock_open = initial_panel.dock_open;
    wb.dock_height = initial_panel.dock_height;
    wb.dock_maximized = initial_panel.dock_maximized;
    wb.view_panel = initial_panel.view_panel;
    wb.view_width = initial_panel.view_width;
    wb.set_no_headers(no_headers);
    let last_convert = easycsv_core::config::get_convert_last_record()
      .and_then(|json| LastConvertRecord::from_json(&json));
    let shortcuts = ShortcutMap::from_json(config.shortcuts.as_deref());
    let mut tasks = TaskEngine::new();
    tasks.check_xan();
    tasks.load_history();
    tasks.schedule_daily_update_check(env!("CARGO_PKG_VERSION").to_string());

    let language = match config.language.as_deref() {
      Some("zh") => Language::Zh,
      Some("en") => Language::En,
      _ => Language::System,
    };
    let appearance = match config.appearance.as_deref() {
      Some("light") => Appearance::Light,
      Some("dark") => Appearance::Dark,
      _ => Appearance::System,
    };
    let accent = config
      .accent
      .clone()
      .filter(|value| crate::theme::ACCENTS.iter().any(|(id, _, _)| id == value))
      .unwrap_or_else(|| "ink".to_string());
    let locale = language.resolve();
    wb.tabs[0].status = format!("{} `{}`", t(locale, "settings_loaded"), fallback_delimiter);
    NativeApp {
      appearance,
      appearance_dirty: true,
      language,
      accent,
      accent_dirty: true,
      tasks,
      xan: None,
      fallback_delimiter,
      force_delimiter,
      wb,
      tools: ToolsState::new(last_convert),
      settings: SettingsState::default(),
      shortcuts,
      expression: ExpressionEditorState::default(),
      duckdb_sql: DuckdbSqlEditorState::default(),
      pending_update_toast: None,
      notice: None,
      recent_files: crate::recent::load(),
      tab_rename: None,
      about_open: false,
      pending_replay_flow: None,
      demo_reveal: None,
      help_open: false,
      command_help: None,
      open_settings_from_ai: false,
      history_dialog: HistoryDialogState::default(),
      export_dialog_tab: None,
      auto_export_tab: None,
      simple_export: None,
      pending_simple_export: None,
      run_picker_tab: None,
      open_menu: None,
      run_busy_since: None,
      panel_state: initial_panel,
    }
  }

  fn apply_settings_runtime(&mut self, config: &AppConfig) {
    self.fallback_delimiter = config
      .default_delimiter
      .clone()
      .unwrap_or_else(|| ",".to_string());
    self.force_delimiter = config.auto_detect_delimiter == Some(false);
    self.wb.set_no_headers(config.no_headers.unwrap_or(false));
    self.wb.max_concurrent = config
      .max_concurrent_runs
      .unwrap_or(crate::workbench::DEFAULT_MAX_CONCURRENT as u32)
      .clamp(1, crate::workbench::MAX_CONCURRENT_LIMIT as u32)
      as usize;
    self.appearance = match config.appearance.as_deref() {
      Some("light") => Appearance::Light,
      Some("dark") => Appearance::Dark,
      _ => Appearance::System,
    };
    self.appearance_dirty = true;
    self.language = match config.language.as_deref() {
      Some("zh") => Language::Zh,
      Some("en") => Language::En,
      _ => Language::System,
    };
    let accent = config
      .accent
      .clone()
      .filter(|value| crate::theme::ACCENTS.iter().any(|(id, _, _)| id == value))
      .unwrap_or_else(|| "ink".to_string());
    if accent != self.accent {
      self.accent = accent;
      self.accent_dirty = true;
    }
  }

  fn drain_events(&mut self) {
    let locale = self.language.resolve();
    let events = self.tasks.drain();
    for event in events {
      match event {
        AppEvent::CsvLoaded {
          tab_id,
          path,
          result,
        } => {
          self
            .wb
            .handle_csv_loaded(&self.tasks, &tab_id, path, result, locale);
          // Replay flow (landing "Recent flows"): the template graph is
          // applied only after the async CSV load settles, because both
          // begin_open and handle_csv_loaded reset the tab's flow.
          let pending = self
            .pending_replay_flow
            .take_if(|pending| pending.tab_id == tab_id);
          if let Some(pending) = pending {
            if let Some(idx) = self.wb.tab_index(&tab_id) {
              match self.wb.tabs[idx].flow.load_graph_json(&pending.graph) {
                Ok(()) => {
                  self.wb.tabs[idx].clear_run_result();
                  self.wb.tabs[idx].title = pending.name;
                }
                Err(error) => {
                  self.notice =
                    Some(format!("{}: {error}", t(locale, "templates_apply_failed")));
                }
              }
            }
          }
          // The demo tab keeps the template's name (main: tab.name =
          // template.name), not the sample file name.
          if let Some(demo) = self.demo_reveal.as_ref() {
            if demo.tab_id == tab_id {
              if let Some(idx) = self.wb.tab_index(&tab_id) {
                self.wb.tabs[idx].title =
                  t(locale, "builtin_tpl_demo_name").to_string();
              }
            }
          }
          // Demo reveal: the "跑一遍" click may land before the sample CSV
          // has been read - start the run now that it has.
          let demo_start = self.demo_reveal.as_ref().and_then(|demo| {
            (demo.tab_id == tab_id
              && demo.stage == DemoRevealStage::Running
              && !demo.run_started)
              .then(|| demo.tab_id.clone())
          });
          if let Some(demo_tab) = demo_start {
            if let Some(idx) = self.wb.tab_index(&demo_tab) {
              if self.wb.start_run(&mut self.tasks, idx, locale, self.xan) {
                if let Some(state) = self.demo_reveal.as_mut() {
                  state.run_started = true;
                }
              } else {
                self.demo_reveal = None;
              }
            } else {
              self.demo_reveal = None;
            }
          }
        }
        AppEvent::XanChecked(installed) => {
          self.xan = Some(installed);
        }
        AppEvent::PipelineFinished {
          run_id,
          result,
          elapsed_ms,
        } => {
          self
            .wb
            .handle_pipeline_finished(&mut self.tasks, locale, run_id, result, elapsed_ms);
        }
        AppEvent::CsvExported {
          tab_id,
          path,
          result,
        } => {
          self
            .wb
            .handle_exported(&self.tasks, locale, &tab_id, path, result);
        }
        AppEvent::SampleReady(result) => {
          // "See an example" (design 027 §4.1, main parity): the sample opens
          // in a NEW tab whose canvas starts empty, and the demo pipeline
          // installs itself step by step via the reveal pill.
          match result {
            Ok(path) => {
              let idx = self.wb.push_empty_tab();
              self.wb.active = idx;
              // The demo owns its data and pins the delimiter it was written
              // with (main: defaultDelimiter ","): a run that starts before
              // the file is read must not fall back to the global default.
              self.wb.begin_open(
                &mut self.tasks,
                idx,
                path,
                ",".to_string(),
                true,
                locale,
              );
              self.wb.tabs[idx].flow.hide_first_guide = true;
              self.wb.tabs[idx].title =
                t(locale, "builtin_tpl_demo_name").to_string();
              let tab_id = self.wb.tabs[idx].id.clone();
              self.demo_reveal = Some(DemoReveal {
                tab_id,
                revealed: 0,
                stage: DemoRevealStage::Steps,
                run_started: false,
              });
            }
            Err(error) => {
              self.notice = Some(format!("{}: {error}", t(locale, "sample_failed")));
            }
          }
        }
        AppEvent::HistoryLoaded(result) => {
          self.history_dialog.loading = false;
          match result {
            Ok(json) => {
              if let Err(error) = self.wb.set_history_from_json(&json) {
                let idx = self.wb.active;
                self.wb.log(
                  &self.tasks,
                  idx,
                  LogLevel::Warn,
                  format!("history: {}", one_line(&error)),
                  None,
                );
              }
            }
            Err(error) => {
              let idx = self.wb.active;
              self.wb.log(
                &self.tasks,
                idx,
                LogLevel::Warn,
                format!("history: {}", one_line(&error)),
                None,
              );
            }
          }
        }
        AppEvent::HistoryCleared(result) => {
          self.history_dialog.loading = false;
          if result.is_ok() {
            self.wb.clear_history_local();
          } else if let Err(error) = result {
            let idx = self.wb.active;
            self.wb.log(
              &self.tasks,
              idx,
              LogLevel::Warn,
              format!("history clear: {}", one_line(&error)),
              None,
            );
          }
        }
        AppEvent::ProfileLoaded { tab_id, result } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            tab.profile_loading = false;
            tab.profile = Some(result);
          }
        }
        AppEvent::VersionsLoaded { tab_id, result } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            tab.versions_loading = false;
            tab.versions_loaded = true;
            match result {
              Ok(json) => match parse_versions(&json) {
                Ok(entries) => tab.versions = entries,
                Err(error) => {
                  tab.versions.clear();
                  tab.versions_message = Some(one_line(&error));
                }
              },
              Err(error) => {
                tab.versions.clear();
                tab.versions_message = Some(one_line(&error));
              }
            }
          }
        }
        AppEvent::VersionsSaved { tab_id, result } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            if let Err(error) = result {
              tab.versions_message = Some(one_line(&error));
            }
          }
        }
        AppEvent::ConvertScanned(result) => {
          self.tools.convert.apply_scan_result(result);
        }
        AppEvent::ConvertProgress(event) => {
          self.tools.convert.apply_progress(event);
        }
        AppEvent::ConvertFinished { run_id, result } => {
          if let Some(json) = self.tools.convert.apply_finished(&run_id, result) {
            self.tasks.save_convert_last_record(json);
          }
        }
        AppEvent::SimpleToolFinished { tool_id, result } => {
          self.tools.simple.apply_finished(&tool_id, result);
        }
        AppEvent::SimpleExportFinished {
          tab_id,
          path,
          result,
        } => {
          if let Some(idx) = self.wb.tab_index(&tab_id) {
            let tab = &mut self.wb.tabs[idx];
            tab.exporting = false;
            match result {
              Ok(_) => {
                tab.run_error = None;
                tab.status = tr(locale, "已导出到 {path}", "Exported to {path}")
                  .replace("{path}", &path);
              }
              Err(error) => {
                tab.run_error = Some(error);
              }
            }
          }
        }
        AppEvent::TemplatesLoaded(result) => {
          self.tools.templates.apply_loaded(result);
        }
        AppEvent::DuckdbTablesLoaded(result) => {
          self.tools.duckdb.apply_tables(result);
        }
        AppEvent::DuckdbPreviewLoaded(result) => {
          self.tools.duckdb.apply_preview(result);
        }
        AppEvent::SettingsLoaded(result) => {
          if let Ok(config) = &result {
            self.apply_settings_runtime(config);
          }
          self.settings.apply_loaded(result);
        }
        AppEvent::SettingsSaved { config, result } => {
          if result.is_err() {
            self.pending_update_toast = Some((
              t(locale, "settings_save_failed").to_string(),
              result.as_ref().err().cloned().unwrap_or_default(),
              false,
            ));
          }
          let ok = result.is_ok();
          if ok {
            self.shortcuts = ShortcutMap::from_json(config.shortcuts.as_deref());
            self.apply_settings_runtime(&config);
          }
          self.settings.apply_saved(result, config);
        }
        AppEvent::UpdateChecked { manual, result } => {
          let info_for_toast: Option<UpdateInfo> = match &result {
            Ok(info) if info.available => Some(info.clone()),
            _ => None,
          };
          let error_for_toast = result.as_ref().err().cloned();
          self.settings.apply_update(manual, result);
          if !manual {
            if let Some(info) = info_for_toast {
              self.pending_update_toast = Some((
                format!("{} v{}", t(locale, "toast_update_available"), info.version),
                t(locale, "toast_update_available_desc").to_string(),
                true,
              ));
            }
            // Silent failures never interrupt the user (design 092).
            let _ = error_for_toast;
          }
        }
        AppEvent::PluginCatalogLoaded(result) => {
          self.settings.apply_plugin_catalog(result);
        }
        AppEvent::PluginProgress(progress) => {
          self.settings.plugin_progress(progress);
        }
        AppEvent::PluginInstallFinished { name, result } => {
          let succeeded = result.is_ok();
          let cancelled = matches!(
            &result,
            Err(error) if error == easycsv_core::plugin_install::CANCELLED_ERROR
          );
          self.settings.apply_plugin_install(name, result);
          if succeeded {
            self.settings.plugin_loading = true;
            self.tasks.load_plugin_catalog(false);
          }
          if !cancelled {
            self.tasks.check_xan();
          }
        }
        AppEvent::PluginUninstalled { name, result } => {
          let succeeded = result.is_ok();
          self.settings.apply_plugin_uninstall(name, result);
          if succeeded {
            self.settings.plugin_loading = true;
            self.tasks.load_plugin_catalog(false);
            self.tasks.check_xan();
          }
        }
        AppEvent::AiKeyLoaded { provider, result } => {
          self.wb.apply_ai_key(provider.clone(), result.clone());
          self.settings.apply_ai_key(provider, result);
        }
        AppEvent::AiStreamDelta { request_id, delta } => {
          self.wb.apply_ai_delta(request_id, &delta);
        }
        AppEvent::AiChatFinished { request_id, result } => {
          if let Some(payload) = self.wb.apply_ai_finished(request_id, result) {
            self.tasks.save_ai_session(payload.0, payload.1, payload.2);
          }
        }
        AppEvent::AiSessionsLoaded(result) => {
          self.wb.apply_ai_sessions(result);
          if let Some(session_id) = self.wb.take_pending_ai_load_session() {
            self.tasks.load_ai_session(session_id);
          }
        }
        AppEvent::AiSessionLoaded {
          session_id,
          result,
        } => {
          self.wb.apply_ai_session_loaded(&session_id, result);
        }
      }
    }
  }

  fn show_export_dialog(&mut self, ui: &mut Ui<'_>, tab_id: &str, locale: Locale) {
    let Some(idx) = self.wb.tab_index(tab_id) else {
      return;
    };
    let Some(path) = self.wb.tabs[idx]
      .file
      .as_ref()
      .map(|file| file.path.clone())
    else {
      return;
    };
    let mut dialog = FileDialog::save_file()
      .title(t(locale, "export_csv"))
      .file_name(task::default_export_name(&path));
    if let Some(directory) = task::parent_dir(&path) {
      dialog = dialog.directory(directory);
    }
    self.export_dialog_tab = Some(tab_id.to_string());
    ui.show_file_dialog("export-csv", dialog);
  }
}

impl Default for NativeApp {
  fn default() -> Self {
    Self::new()
  }
}

fn display_delimiter(delimiter: &str) -> String {
  match delimiter {
    "\t" => "\\t".to_string(),
    other => other.to_string(),
  }
}

impl App for NativeApp {
  fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
    match tag {
      SQL_PAINT_TAG => {
        if let Some(paint) = &self.duckdb_sql.paint {
          paint_sql_overlay(frame, rect, paint);
        }
      }
      EXPR_PAINT_TAG => {
        if let Some(paint) = &self.expression.paint {
          paint_expression_overlay(frame, rect, paint);
        }
      }
      _ => {}
    }
  }

  fn ui(&mut self, ui: &mut Ui<'_>) {
    self.drain_events();
    let locale = self.language.resolve();
    let window_width = ui.window_size().0;

    let mut shortcut_hits: Vec<ShortcutAction> = Vec::new();
    if self.settings.recording.is_none() && !ui.is_dialog_open(SETTINGS_DIALOG_KEY) {
      for action in ShortcutAction::ALL {
        if let Some(shortcut) = combo_to_shortcut(self.shortcuts.get(action)) {
          if ui.shortcut_pressed(shortcut) {
            shortcut_hits.push(action);
          }
        }
      }
    }

    if self.accent_dirty {
      let (light, dark) = crate::theme::themes_for(&self.accent);
      ui.set_themes(light, dark);
      self.accent_dirty = false;
      // set_themes swaps both palettes; re-apply the appearance explicitly.
      self.appearance_dirty = true;
    }
    if self.appearance_dirty {
      ui.set_appearance(self.appearance);
      self.appearance_dirty = false;
    }

    // File dialog outcomes from the previous frame (CPUI dialogs are non-blocking).
    if let Some(outcome) = ui.file_dialog_outcome("open-csv") {
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          if let Some(path) = paths.first() {
            let path_text = path.display().to_string();
            let _ = crate::recent::remember(&mut self.recent_files, &path_text);
            let idx = self.wb.ensure_open_target();
            self.wb.begin_open(
              &mut self.tasks,
              idx,
              path_text,
              self.fallback_delimiter.clone(),
              self.force_delimiter,
              locale,
            );
          }
        }
        FileDialogOutcome::Cancelled => {
          self.wb.active_tab_mut().status = t(locale, "cancelled").to_string();
        }
        FileDialogOutcome::Unavailable => {
          self.wb.active_tab_mut().status = t(locale, "dialog_unavailable").to_string();
        }
        _ => {}
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("replay-flow-csv") {
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          let pending = self.pending_replay_flow.take();
          if let (Some(path), Some(mut pending)) = (paths.first(), pending) {
            let path_text = path.display().to_string();
            let _ = crate::recent::remember(&mut self.recent_files, &path_text);
            let idx = self.wb.push_empty_tab();
            self.wb.active = idx;
            pending.tab_id = self.wb.tabs[idx].id.clone();
            self.pending_replay_flow = Some(pending);
            self.wb.begin_open(
              &mut self.tasks,
              idx,
              path_text,
              self.fallback_delimiter.clone(),
              self.force_delimiter,
              locale,
            );
          }
        }
        _ => {
          self.pending_replay_flow = None;
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("open-csv-new-tab") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          let path_text = path.display().to_string();
          let _ = crate::recent::remember(&mut self.recent_files, &path_text);
          let idx = self.wb.push_empty_tab();
          self.wb.active = idx;
          self.wb.begin_open(
            &mut self.tasks,
            idx,
            path_text,
            self.fallback_delimiter.clone(),
            self.force_delimiter,
            locale,
          );
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("workflow-import") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          match std::fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| crate::workflow::import_workflow_json(&text))
          {
            Ok(imported) => {
              let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
              let step_count = imported
                .graph
                .get("nodes")
                .and_then(|nodes| nodes.as_array())
                .map(|nodes| nodes.len().saturating_sub(1))
                .unwrap_or(0);
              match self.wb.tabs[idx].flow.load_graph_json(&imported.graph) {
                Ok(()) => {
                  self.wb.tabs[idx].clear_run_result();
                  self.wb.tabs[idx].error = None;
                  self.notice = Some(t(locale, "workflow_imported").replace("{count}", &step_count.to_string()));
                  if let Some(input) = imported.input_file {
                    if std::path::Path::new(&input).exists() {
                      let _ = crate::recent::remember(&mut self.recent_files, &input);
                      self.wb.begin_open(
                        &mut self.tasks,
                        idx,
                        input,
                        imported
                          .delimiter
                          .unwrap_or_else(|| self.fallback_delimiter.clone()),
                        self.force_delimiter,
                        locale,
                      );
                    }
                  }
                }
                Err(error) => {
                  self.notice = Some(format!("{}: {error}", t(locale, "workflow_import_failed")));
                }
              }
            }
            Err(error) => {
              self.notice = Some(format!("{}: {error}", t(locale, "workflow_import_failed")));
            }
          }
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("workflow-export") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
          let tab = &self.wb.tabs[idx];
          let name = tab.title.clone();
          let input = tab
            .file
            .as_ref()
            .map(|file| file.path.clone())
            .unwrap_or_default();
          let delimiter = tab
            .file
            .as_ref()
            .map(|file| file.data.delimiter.clone())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| self.fallback_delimiter.clone());
          let content = crate::workflow::export_workflow_json(&name, &input, &delimiter, &tab.flow);
          self.notice = Some(
            match std::fs::write(path, content) {
              Ok(()) => format!("{} {}", t(locale, "workflow_exported"), path.display()),
              Err(error) => format!("{}: {error}", t(locale, "workflow_export_failed")),
            },
          );
          self.wb.tabs[idx].flow.mark_saved();
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("workflow-save") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
          let tab = &self.wb.tabs[idx];
          let input = tab
            .file
            .as_ref()
            .map(|file| file.path.clone())
            .unwrap_or_default();
          let powershell = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("ps1"))
            .unwrap_or(cfg!(windows));
          let script = crate::workflow::build_script(
            &tab.flow,
            &input,
            &crate::workbench::now_local_string(),
            powershell,
          );
          self.notice = Some(match script {
            Some(content) => match std::fs::write(path, content) {
              Ok(()) => format!("{} {}", t(locale, "workflow_saved"), path.display()),
              Err(error) => format!("{}: {error}", t(locale, "workflow_save_failed")),
            },
            None => t(locale, "workflow_no_steps").to_string(),
          });
          self.wb.tabs[idx].flow.mark_saved();
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("export-csv") {
      let target = self
        .export_dialog_tab
        .take()
        .unwrap_or_else(|| self.wb.active_id());
      match outcome {
        FileDialogOutcome::Chosen(paths) => {
          if let Some(path) = paths.first() {
            if let Some(idx) = self.wb.tab_index(&target) {
              let content = self.wb.tabs[idx]
                .result
                .as_ref()
                .map(|result| result.execution.output.clone());
              if let Some(content) = content {
                let path = path.display().to_string();
                self.wb.tabs[idx].exporting = true;
                self.wb.tabs[idx].status = format!("{} {path}", t(locale, "exporting"));
                self.wb.log(
                  &self.tasks,
                  idx,
                  LogLevel::Info,
                  format!("{} {path}", t(locale, "exporting")),
                  None,
                );
                self.tasks.export_csv(target, path, content);
              } else {
                self.wb.tabs[idx].status = t(locale, "no_steps").to_string();
              }
            }
          }
        }
        FileDialogOutcome::Cancelled => {
          if let Some(idx) = self.wb.tab_index(&target) {
            self.wb.tabs[idx].status = t(locale, "cancelled").to_string();
          }
        }
        FileDialogOutcome::Unavailable => {
          if let Some(idx) = self.wb.tab_index(&target) {
            self.wb.tabs[idx].status = t(locale, "dialog_unavailable").to_string();
          }
        }
        _ => {}
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("convert-add-files") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if !paths.is_empty() {
          self
            .tools
            .convert
            .add_roots(paths.iter().map(|path| path.display().to_string()));
          if let Some((roots, recursive)) = self.tools.convert.prepare_scan() {
            self.tasks.scan_convert_sources(roots, recursive);
          }
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("convert-add-folder") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if !paths.is_empty() {
          self
            .tools
            .convert
            .add_roots(paths.iter().map(|path| path.display().to_string()));
          if let Some((roots, recursive)) = self.tools.convert.prepare_scan() {
            self.tasks.scan_convert_sources(roots, recursive);
          }
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome("convert-out-dir") {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          self.tools.convert.out_custom = true;
          self.tools.convert.out_dir = path.display().to_string();
        }
      }
    }
    for (key, target) in [
      (PICK_A_KEY, PickTarget::InputA),
      (PICK_B_KEY, PickTarget::InputB),
      (PICK_ROOTS_FILES_KEY, PickTarget::RootsFiles),
      (PICK_ROOTS_FOLDER_KEY, PickTarget::RootsFolder),
      (PICK_OUT_FILE_KEY, PickTarget::OutPath),
      (PICK_OUT_DIR_KEY, PickTarget::OutDir),
    ] {
      if let Some(outcome) = ui.file_dialog_outcome(key) {
        if let FileDialogOutcome::Chosen(paths) = outcome {
          let paths: Vec<String> = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect();
          self.tools.simple.apply_pick(target, &paths);
        }
      }
    }
    if let Some(outcome) = ui.file_dialog_outcome(DUCKDB_PICK_FILE_KEY) {
      if let FileDialogOutcome::Chosen(paths) = outcome {
        if let Some(path) = paths.first() {
          let path = path.display().to_string();
          self.tools.duckdb.path = path.clone();
          self.tools.duckdb.loading_tables = true;
          self.tools.duckdb.tables_error = None;
          self.tasks.list_duckdb_tables(path);
        }
      }
    }

    let active_idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
    self.wb.active = active_idx;
    let active_running = self.wb.tabs[active_idx].run.is_some();
    let active_error = self.wb.tabs[active_idx].error.clone();
    let active_loading =
      self.wb.tabs[active_idx].status_loading && self.wb.tabs[active_idx].file.is_none();
    let has_file = self.wb.tabs[active_idx].file.is_some();
        let simple_mode = self.wb.simple_mode;

    let mut open_clicked = shortcut_hits.contains(&ShortcutAction::OpenFile);
    let mut sample_clicked = false;
    let mut switch_tab: Option<usize> = None;
    let mut close_tab: Option<usize> = None;
    let mut toggle_simple_to: Option<bool> = None;
    let mut mode_switched_to: Option<bool> = None;
    let mut add_step_palette = false;
    let mut flow_changed = false;
    let mut run_requested = shortcut_hits.contains(&ShortcutAction::Execute)
      && self.wb.tabs[active_idx].flow.step_commands().len() > 0
      && !active_running;
    let mut run_tab: Option<usize> = None;
    let mut cancel_tab: Option<usize> = None;
    let mut run_and_export_clicked = false;
    let mut cancel_clicked = false;
    let mut simple_actions = SimpleActions::default();
    let mut export_logs_text: Option<String> = None;
    let mut open_logs_dir_clicked = false;
    let mut view_toggle: Option<ViewPanel> = None;
    let mut view_actions = ViewDockActions::default();
    let mut open_convert_menu = false;
    let mut open_convert_excel = false;
    let mut open_simple_tool: Option<SimpleTool> = None;
    let mut open_templates = shortcut_hits.contains(&ShortcutAction::OpenTemplates);
    let mut open_settings = false;
    let mut undo_clicked = false;
    let mut redo_clicked = false;
    let mut check_update_clicked = false;
    let mut toggle_logs_clicked = false;
    let mut toggle_panel_clicked = false;
    let mut open_new_tab_file_clicked = shortcut_hits.contains(&ShortcutAction::OpenNewTab);
    let mut recent_open: Option<String> = None;
    let mut save_workflow_clicked = false;
    let mut import_workflow_clicked = false;
    let mut replay_flow_open: Option<String> = None;
    let mut demo_advance_clicked = false;
    let mut demo_skip_clicked = false;
    let mut export_workflow_clicked = false;
    let mut help_center_clicked = false;
    let mut report_issue_clicked = false;
    let mut about_clicked = false;

    for action in &shortcut_hits {
      match action {
        ShortcutAction::ToggleLogs => {
          if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Logs {
            self.wb.dock_open = false;
          } else {
            self.wb.tabs[active_idx].dock_tab = DockTab::Logs;
            self.wb.dock_open = true;
          }
        }
        ShortcutAction::ToggleResults => {
          if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Result {
            self.wb.dock_open = false;
          } else {
            self.wb.tabs[active_idx].dock_tab = DockTab::Result;
            self.wb.dock_open = true;
          }
        }
        ShortcutAction::ToggleAi => {
          if has_file && !simple_mode {
            view_toggle = Some(ViewPanel::Ai);
          }
        }
        _ => {}
      }
    }

    if has_file && !simple_mode {
      let shortcuts = ui.input().shortcuts.clone();
      for (index, panel) in ViewPanel::ALL.iter().enumerate() {
        let key = ['1', '2', '3', '4', '5'][index];
        if shortcuts.contains(&Shortcut::new(key).alt()) {
          view_toggle = Some(*panel);
        }
      }
    }

    let mut open_menu = self.open_menu;
    ui.stack().fill().children(|ui| {
      ui.column().fill().children(|ui| {
        // ---- title bar / menu bar (React shell parity, borderless window chrome) ----
        let theme = ui.theme();
        let chrome_bg = crate::theme::chrome(&theme);
        let hairline = crate::theme::chrome_border(&theme);
        let focused = ui.window_focused();
        let maximized = ui.window_maximized();
        let palette_enabled = has_file && !simple_mode;
        let palette_open_now = self.wb.tabs[active_idx].flow.palette_open;
        let show_search = !simple_mode && window_width >= 960.0;
        let can_undo = self.wb.tabs[active_idx].flow.can_undo();
        let can_redo = self.wb.tabs[active_idx].flow.can_redo();

        ui.container(
          Style::row()
            .w_fill()
            .h(36.0)
            .items_center()
            .pl(12.0)
            .gap(4.0)
            .bg(chrome_bg),
        )
        .drag_window()
        .children(|ui| {
          // Left group: brand (click = Simple/Advanced toggle) + menus + Run.
          // Both side groups fill equally, so the search field in the middle
          // stays exactly centred at every window width.
          ui.container(Style::row().w_fill().items_center().gap(4.0))
            .children(|ui| {
              // ViewModeSwitch (design 089): the brand word toggles the
              // workspace; colour carries the mode — amber = simple, ink =
              // advanced.
              let brand_color = if simple_mode {
                theme.warning
              } else {
                theme.accent
              };
              let brand_hover = if simple_mode {
                theme.warning.alpha(0.10)
              } else {
                theme.accent.alpha(0.10)
              };
              let ((), brand_resp) = ui
                .container(Style::row().h(24.0).px(8.0).items_center().rounded(6.0))
                .hover(|s| s.bg(brand_hover))
                .children_with_response(|ui| {
                  ui.text("Easy Csv")
                    .font_semibold()
                    .text_size(12.0)
                    .text_color(if focused {
                      brand_color
                    } else {
                      brand_color.alpha(0.72)
                    });
                });
              if brand_resp.clicked() {
                toggle_simple_to = Some(!simple_mode);
                mode_switched_to = Some(!simple_mode);
              }
              ui.tooltip(&brand_resp, t(locale, "header_toggle_mode"));

              // File
              let file_open = open_menu == Some(TitleMenu::File);
              let file_btn = menu_trigger(
                ui,
                &theme,
                t(locale, "menu_file"),
                true,
                true,
                file_open,
              );
              if file_btn.clicked() {
                open_menu = if file_open {
                  None
                } else {
                  Some(TitleMenu::File)
                };
              }
              let file_panel = ui.dropdown_menu(&file_btn).children(|ui| {
                if ui
                  .menu_item(t(locale, "open_file"))
                  .shortcut(Shortcut::command('o'))
                  .clicked()
                {
                  open_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "open_new_tab"))
                  .shortcut(Shortcut::command('n'))
                  .clicked()
                {
                  open_new_tab_file_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "tool_templates"))
                  .shortcut(Shortcut::command('t'))
                  .clicked()
                {
                  open_templates = true;
                }
                ui.menu_separator();
                let pipeline_empty = self.wb.tabs[active_idx].flow.step_commands().is_empty();
                if ui
                  .menu_item(t(locale, "menu_save_pipeline"))
                  .shortcut(Shortcut::command('s'))
                  .disabled(pipeline_empty)
                  .clicked()
                {
                  save_workflow_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "menu_import_workflow"))
                  .shortcut(Shortcut::command('i'))
                  .clicked()
                {
                  import_workflow_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "menu_export_workflow"))
                  .shortcut(Shortcut::command('e'))
                  .disabled(pipeline_empty)
                  .clicked()
                {
                  export_workflow_clicked = true;
                }
              });
              if file_panel.is_none() && open_menu == Some(TitleMenu::File) {
                open_menu = None;
              }

              // Edit
              let edit_open = open_menu == Some(TitleMenu::Edit);
              let edit_btn = menu_trigger(
                ui,
                &theme,
                t(locale, "menu_edit"),
                true,
                true,
                edit_open,
              );
              if edit_btn.clicked() {
                open_menu = if edit_open {
                  None
                } else {
                  Some(TitleMenu::Edit)
                };
              }
              let edit_panel = ui.dropdown_menu(&edit_btn).children(|ui| {
                if ui
                  .menu_item(t(locale, "menu_undo"))
                  .shortcut(Shortcut::command('z'))
                  .disabled(!can_undo)
                  .clicked()
                {
                  undo_clicked = true;
                }
                if ui
                  .menu_item(t(locale, "menu_redo"))
                  .shortcut(Shortcut::command('y'))
                  .disabled(!can_redo)
                  .clicked()
                {
                  redo_clicked = true;
                }
              });
              if edit_panel.is_none() && open_menu == Some(TitleMenu::Edit) {
                open_menu = None;
              }

              // (View menu: React 0.8.10 has no 查看 menu — view panels live on the
              // right rail, dock/result toggles on the title-bar icons and Alt
              // shortcuts, and appearance/language in Settings → General.)

              // Tools
              let tools_open = open_menu == Some(TitleMenu::Tools);
              let tools_btn = menu_trigger(
                ui,
                &theme,
                t(locale, "menu_tools"),
                true,
                true,
                tools_open,
              );
              if tools_btn.clicked() {
                open_menu = if tools_open {
                  None
                } else {
                  Some(TitleMenu::Tools)
                };
              }
              let tools_panel = ui.dropdown_menu(&tools_btn).children(|ui| {
                for tool in [
                  SimpleTool::CsvDiff,
                  SimpleTool::Encoding,
                  SimpleTool::Separate,
                  SimpleTool::Clean,
                  SimpleTool::SplitLines,
                  SimpleTool::BatchSearch,
                  SimpleTool::GroupEnum,
                ] {
                  let mut label = t(locale, tool.title_key()).to_string();
                  if self.tools.simple.active == Some(tool) && self.tools.simple.running {
                    if let Some(started) = self.tools.simple.started_at {
                      label = format!("{label}  ● {:.1}s", started.elapsed().as_secs_f32());
                    }
                  }
                  if ui.menu_item(label).clicked() {
                    open_simple_tool = Some(tool);
                  }
                }
                ui.menu_separator();
                let mut cat_label = t(locale, "tool_cat_csv").to_string();
                if self.tools.simple.active == Some(SimpleTool::CatCsv)
                  && self.tools.simple.running
                {
                  if let Some(started) = self.tools.simple.started_at {
                    cat_label = format!("{cat_label}  ● {:.1}s", started.elapsed().as_secs_f32());
                  }
                }
                if ui.menu_item(cat_label).clicked() {
                  open_simple_tool = Some(SimpleTool::CatCsv);
                }
                let convert_label = if self.tools.convert.running {
                  format!(
                    "{}  ● {:.1}s",
                    t(locale, "tool_convert_format"),
                    self
                      .tools
                      .convert
                      .started_at
                      .map(|started| started.elapsed().as_secs_f32())
                      .unwrap_or(0.0)
                  )
                } else {
                  t(locale, "tool_convert_format").to_string()
                };
                if ui.menu_item(convert_label).clicked() {
                  open_convert_menu = true;
                }
                if ui.menu_item(t(locale, "tool_convert_excel")).clicked() {
                  open_convert_excel = true;
                }
                let mut merge_label = t(locale, "tool_merge_excel").to_string();
                if self.tools.simple.active == Some(SimpleTool::MergeExcel)
                  && self.tools.simple.running
                {
                  if let Some(started) = self.tools.simple.started_at {
                    merge_label =
                      format!("{merge_label}  ● {:.1}s", started.elapsed().as_secs_f32());
                  }
                }
                if ui.menu_item(merge_label).clicked() {
                  open_simple_tool = Some(SimpleTool::MergeExcel);
                }
              });
              if tools_panel.is_none() && open_menu == Some(TitleMenu::Tools) {
                open_menu = None;
              }

              // Help
              let help_open = open_menu == Some(TitleMenu::Help);
              let help_btn = menu_trigger(
                ui,
                &theme,
                t(locale, "menu_help"),
                true,
                true,
                help_open,
              );
              if help_btn.clicked() {
                open_menu = if help_open {
                  None
                } else {
                  Some(TitleMenu::Help)
                };
              }
              let help_panel = ui.dropdown_menu(&help_btn).children(|ui| {
                if ui.menu_item(t(locale, "menu_load_demo")).clicked() {
                  sample_clicked = true;
                }
                if ui.menu_item(t(locale, "menu_help_center")).clicked() {
                  help_center_clicked = true;
                }
                if ui.menu_item(t(locale, "menu_report_issue")).clicked() {
                  report_issue_clicked = true;
                }
                // Update check row: a custom row so the available update can
                // carry the green dot (React MainMenu's `hasUpdate` dot).
                let update_info = self.settings.update_result.clone();
                let checking = self.settings.checking_update;
                let update_text = if checking {
                  format!("{} …", t(locale, "menu_update_check"))
                } else {
                  t(locale, "menu_update_check").to_string()
                };
                let ((), update_resp) = ui
                  .container(
                    Style::row()
                      .w_fill()
                      .h(28.0)
                      .px(8.0)
                      .gap(6.0)
                      .items_center()
                      .rounded(5.0),
                  )
                  .hover(|s| s.bg(theme.muted))
                  .children_with_response(|ui| {
                    ui.text(update_text)
                      .text_size(12.5)
                      .text_color(if checking {
                        theme.foreground.alpha(0.40)
                      } else {
                        theme.foreground
                      });
                    ui.spacer();
                    if let Some(info) = update_info.as_ref().filter(|info| info.available) {
                      ui.container(
                        Style::row().w(6.0).h(6.0).rounded(3.0).bg(theme.success),
                      )
                      .children(|_| {});
                      ui.text(format!("v{}", info.version))
                        .mono()
                        .text_size(10.5)
                        .text_color(theme.muted_foreground);
                    } else {
                      ui.text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .mono()
                        .text_size(10.5)
                        .text_color(theme.muted_foreground);
                    }
                  });
                if !checking && update_resp.clicked() {
                  check_update_clicked = true;
                }
                if ui.menu_item(t(locale, "menu_about")).clicked() {
                  about_clicked = true;
                }
              });
              if help_panel.is_none() && open_menu == Some(TitleMenu::Help) {
                open_menu = None;
              }

              // Execute (React MainMenu): the button itself opens the per-tab
              // run panel (it no longer runs immediately); disabled when the
              // current pipeline has no steps; muted with a busy line while the
              // active tab runs; accent dot when another tab is active.
              let pipeline_steps = self.wb.tabs[active_idx].flow.step_commands().len();
              let run_enabled = pipeline_steps > 0;
              let has_other_active = self
                .wb
                .tabs
                .iter()
                .enumerate()
                .any(|(index, tab)| index != active_idx && tab.run.is_some());
              if active_running {
                if self.run_busy_since.is_none() {
                  self.run_busy_since = Some(std::time::Instant::now());
                }
              } else {
                self.run_busy_since = None;
              }
              let run_open = open_menu == Some(TitleMenu::Run);
              let run_resp = run_menu_trigger(
                ui,
                &theme,
                t(locale, "run"),
                run_enabled,
                run_open,
                active_running,
                self.run_busy_since,
                has_other_active,
              );
              if run_enabled && run_resp.clicked() {
                open_menu = if run_open { None } else { Some(TitleMenu::Run) };
                self.run_picker_tab = None;
              }
              let mut picker_open: Option<usize> = None;
              let mut picker_close = false;
              let mut picker_toggle: Option<usize> = None;
              let mut picker_all = false;
              let mut picker_run = false;
              let popover_open = if run_enabled {
                ui.popover(&run_resp)
                .w(320.0)
                .side(Side::Bottom)
                .align(Align::Start)
                .children(|ui| {
                  let picker = self
                    .run_picker_tab
                    .filter(|&idx| idx < self.wb.tabs.len());
                  if let Some(idx) = picker {
                    let (tab_name, names, selected_now) = {
                      let tab = &self.wb.tabs[idx];
                      (
                        tab.display_title(locale),
                        tab_branch_names(tab),
                        tab.selected_branches.clone(),
                      )
                    };
                    ui.container(Style::column().w_fill().gap(8.0)).children(|ui| {
                      ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                        if ui
                          .button(t(locale, "run_menu_back"))
                          .small()
                          .ghost()
                          .clicked()
                        {
                          picker_close = true;
                        }
                        ui.text(tab_name.clone())
                          .text_size(12.5)
                          .font_medium()
                          .text_color(theme.foreground)
                          .truncate();
                        ui.spacer();
                        if !selected_now.is_empty() {
                          if ui
                            .button(
                              t(locale, "branch_all")
                                .replace("{total}", &names.len().to_string()),
                            )
                            .small()
                            .ghost()
                            .clicked()
                          {
                            picker_all = true;
                          }
                        }
                      });
                      ui.scroll().w_fill().max_h(220.0).gap(2.0).children(|ui| {
                        for (plan_index, label) in &names {
                          let checked =
                            selected_now.is_empty() || selected_now.contains(plan_index);
                          let ((), resp) = ui
                            .container(
                              Style::row()
                                .w_fill()
                                .h(30.0)
                                .gap(8.0)
                                .px(8.0)
                                .items_center()
                                .rounded(6.0),
                            )
                            .hover(|s| s.bg(theme.foreground.alpha(0.06)))
                            .children_with_response(|ui| {
                              ui.text(if checked { "✓" } else { "　" })
                                .mono()
                                .text_size(11.0)
                                .text_color(if checked {
                                  theme.accent
                                } else {
                                  theme.muted_foreground
                                });
                              ui.text(format!("{:02}", plan_index + 1))
                                .mono()
                                .text_size(10.0)
                                .text_color(theme.muted_foreground);
                              ui.text(label.clone())
                                .text_size(11.5)
                                .text_color(theme.foreground)
                                .truncate();
                            });
                          if resp.clicked() {
                            picker_toggle = Some(*plan_index);
                          }
                        }
                      });
                      ui.row().w_fill().gap(8.0).justify_end().children(|ui| {
                        if ui
                          .button(t(locale, "run_menu_run"))
                          .small()
                          .primary()
                          .clicked()
                        {
                          picker_run = true;
                          ui.close_popover();
                        }
                      });
                    });
                  } else {
                    let mut running: Vec<usize> = Vec::new();
                    let mut queued: Vec<usize> = Vec::new();
                    let mut idle: Vec<usize> = Vec::new();
                    for (index, tab) in self.wb.tabs.iter().enumerate() {
                      match tab_run_state(tab) {
                        "running" => running.push(index),
                        "queued" => queued.push(index),
                        _ => idle.push(index),
                      }
                    }
                    for group in [&mut running, &mut queued, &mut idle] {
                      group.sort_by_key(|&index| index != active_idx);
                    }
                    ui.scroll().w_fill().max_h(320.0).gap(0.0).children(|ui| {
                      for (label, list) in [
                        (t(locale, "run_group_running"), &running),
                        (t(locale, "run_queued"), &queued),
                        (t(locale, "run_group_idle"), &idle),
                      ] {
                        if list.is_empty() {
                          continue;
                        }
                        ui.container(
                          Style::row()
                            .w_fill()
                            .gap(6.0)
                            .px(4.0)
                            .pt(6.0)
                            .pb(2.0)
                            .items_center(),
                        )
                        .children(|ui| {
                          ui.text(label.to_string())
                            .mono()
                            .text_size(10.0)
                            .text_color(theme.muted_foreground.alpha(0.70));
                          ui.text(list.len().to_string())
                            .text_size(10.0)
                            .text_color(theme.muted_foreground);
                        });
                        for &index in list {
                          let tab = &self.wb.tabs[index];
                          let state = tab_run_state(tab);
                          let branch_names = tab_branch_names(tab);
                          let branch_count = branch_names.len();
                          let multi_branch = branch_count > 1;
                          let readout = if state == "running" {
                            let (done, total) = tab.branch_progress();
                            let current = tab
                              .current_branch()
                              .map(|slot| tab.branches[slot].index + 1)
                              .unwrap_or((done + 1).min(total));
                            if total > 1 {
                              t(locale, "branch_progress")
                                .replace("{done}", &current.to_string())
                                .replace("{total}", &total.to_string())
                            } else {
                              String::new()
                            }
                          } else if state == "failed" {
                            t(locale, "run_state_failed").to_string()
                          } else if branch_count > 0 {
                            t(locale, "run_branch_count")
                              .replace("{count}", &branch_count.to_string())
                          } else {
                            String::new()
                          };
                          let has_file_here = tab.file.is_some();
                          ui.container(
                            Style::row()
                              .w_fill()
                              .h(32.0)
                              .gap(8.0)
                              .px(8.0)
                              .rounded(6.0)
                              .items_center(),
                          )
                          .hover(|s| s.bg(theme.foreground.alpha(0.08)))
                          .children(|ui| {
                            let ((), main_resp) = ui
                              .container(Style::row().w_fill().gap(8.0).items_center())
                              .children_with_response(|ui| {
                                let dot = match state {
                                  "running" => theme.accent,
                                  "queued" => theme.muted_foreground.alpha(0.60),
                                  "failed" => theme.danger,
                                  _ => theme.border,
                                };
                                ui.container(
                                  Style::row().w(10.0).items_center().justify_center(),
                                )
                                .children(|ui| {
                                  ui.container(
                                    Style::row().w(7.0).h(7.0).rounded(4.0).bg(dot),
                                  )
                                  .children(|_| {});
                                });
                                ui.container(
                                  Style::row().w_fill().items_center(),
                                )
                                .children(|ui| {
                                  ui.text(tab.display_title(locale))
                                    .text_size(12.5)
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .truncate();
                                });
                                if !readout.is_empty() {
                                  ui.text(readout.clone())
                                    .mono()
                                    .text_size(10.5)
                                    .text_color(theme.muted_foreground);
                                }
                              });
                            if main_resp.clicked() {
                              // Row click (React activate): in-flight tabs just
                              // switch; idle multi-branch opens the picker; idle
                              // single-branch runs at once.
                              if state == "running" || state == "queued" {
                                switch_tab = Some(index);
                                ui.close_popover();
                              } else if multi_branch && has_file_here {
                                picker_open = Some(index);
                                switch_tab = Some(index);
                              } else if has_file_here {
                                run_tab = Some(index);
                                ui.close_popover();
                              } else {
                                switch_tab = Some(index);
                                ui.close_popover();
                              }
                            }
                            if state == "running" || state == "queued" {
                              if run_action_button(
                                ui,
                                t(locale, "run_stop"),
                                RunActionTone::Danger,
                              ) {
                                cancel_tab = Some(index);
                                ui.close_popover();
                              }
                            } else if multi_branch && has_file_here {
                              if run_action_button(
                                ui,
                                &format!("{} ›", t(locale, "run_pick_branches")),
                                RunActionTone::Primary,
                              ) {
                                picker_open = Some(index);
                                switch_tab = Some(index);
                              }
                            } else if has_file_here {
                              if run_action_button(
                                ui,
                                t(locale, "execute"),
                                RunActionTone::Primary,
                              ) {
                                run_tab = Some(index);
                                ui.close_popover();
                              }
                            }
                          });
                        }
                      }
                    });
                    ui.container(
                      Style::row()
                        .w_fill()
                        .h(28.0)
                        .items_center(),
                    )
                    .children(|ui| {
                      if ui
                        .button(t(locale, "run_menu_export"))
                        .small()
                        .ghost()
                        .disabled(!has_file || active_running)
                        .clicked()
                      {
                        run_and_export_clicked = true;
                        ui.close_popover();
                      }
                    });
                    ui.container(
                      Style::row().w_fill().h(1.0).bg(theme.border.alpha(0.60)),
                    )
                    .children(|_| {});
                    ui.container(
                      Style::row()
                        .w_fill()
                        .h(30.0)
                        .gap(8.0)
                        .items_center(),
                    )
                    .children(|ui| {
                      ui.text(
                        t(locale, "run_limit_hint")
                          .replace("{count}", &self.wb.max_concurrent.to_string()),
                      )
                      .text_size(11.0)
                      .text_color(theme.muted_foreground);
                      ui.spacer();
                      kbd_chip(ui, &theme, "Ctrl R");
                    });
                  }
                })
              } else {
                if open_menu == Some(TitleMenu::Run) {
                  // The pipeline became empty while the run menu was open:
                  // drop CPUI's popup state so it cannot reappear later.
                  let _ = ui.popover(&run_resp).children(|ui| {
                    ui.close_popover();
                  });
                  open_menu = None;
                }
                None
              };
              if popover_open.is_none() {
                self.run_picker_tab = None;
                if open_menu == Some(TitleMenu::Run) {
                  open_menu = None;
                }
              }
              if let Some(idx) = picker_open {
                self.run_picker_tab = Some(idx);
              }
              if picker_close {
                self.run_picker_tab = None;
              }
              if picker_toggle.is_some() || picker_all {
                if let Some(idx) = self
                  .run_picker_tab
                  .filter(|&idx| idx < self.wb.tabs.len())
                {
                  let total = self.wb.tabs[idx].flow.branches().len();
                  let tab = &mut self.wb.tabs[idx];
                  if picker_all {
                    tab.selected_branches.clear();
                  } else if let Some(plan_index) = picker_toggle {
                    let mut next: Vec<usize> = if tab.selected_branches.is_empty() {
                      (0..total).collect()
                    } else {
                      tab.selected_branches.clone()
                    };
                    if next.contains(&plan_index) {
                      next.retain(|index| *index != plan_index);
                    } else {
                      next.push(plan_index);
                    }
                    next.sort_unstable();
                    next.dedup();
                    if next.is_empty() || next.len() == total {
                      tab.selected_branches.clear();
                    } else {
                      tab.selected_branches = next;
                    }
                  }
                }
              }
              if picker_run {
                if let Some(idx) = self
                  .run_picker_tab
                  .filter(|&idx| idx < self.wb.tabs.len())
                {
                  run_tab = Some(idx);
                }
                self.run_picker_tab = None;
              }
            });

          // Centre: the command field, horizontally centred in the title bar.
          if show_search {
            // CommandBar (design 073): width clamp(180px, 100vw - 760px, 420px),
            // 26px field, accent border + 2px soft ring while open.
            let search_w = (window_width - 760.0).clamp(180.0, 420.0);
            let border = if palette_open_now {
              theme.accent.alpha(0.40)
            } else {
              theme.foreground.alpha(0.12)
            };
            let mut bar_style = Style::row()
              .w(search_w)
              .h(26.0)
              .pl(10.0)
              .pr(6.0)
              .gap(8.0)
              .items_center()
              .rounded(7.0)
              .bg(theme.background)
              .border(1.0, border);
            if palette_open_now {
              bar_style = bar_style.ring(2.0, theme.accent.alpha(0.12));
            }
            let mut field_resp: Option<Response> = None;
            ui.container(bar_style)
            .children(|ui| {
              ui.text("›").mono().text_size(13.0).text_color(theme.accent);
              let resp = ui
                .text_input(&mut self.wb.tabs[active_idx].flow.palette_query)
                .placeholder(t(locale, "palette_placeholder"))
                .unframed()
                .mono()
                .w_fill()
                .response();
              ui.container(
                Style::row()
                  .h(16.0)
                  .px(4.0)
                  .items_center()
                  .justify_center()
                  .rounded(4.0)
                  .border(1.0, theme.border),
              )
              .children(|ui| {
                ui.text("Ctrl F")
                  .mono()
                  .text_size(9.5)
                  .text_color(theme.muted_foreground);
              });
              field_resp = Some(resp);
            });
            if let Some(resp) = field_resp {
              if palette_open_now {
                ui.focus(&resp);
              }
              if palette_enabled {
                let changed = resp.changed();
                if changed || resp.clicked() {
                  let flow = &mut self.wb.tabs[active_idx].flow;
                  if !flow.palette_open {
                    flow.palette_open = true;
                  }
                  if changed {
                    flow.palette_selected = 0;
                  }
                }
              }
            }
          }

          // Right icon group — accent icons, 28px; 2px gap like MainMenu.
          ui.container(Style::row().w_fill().items_center().justify_end().gap(2.0))
            .children(|ui| {
              let dock_shown = self.wb.dock_open;
              let view_shown = self.wb.view_panel.is_some();
              let settings_shown = ui.is_dialog_open(SETTINGS_DIALOG_KEY);
              if !show_search && palette_enabled {
                if title_icon_button(
                  ui,
                  &theme,
                  IconName::Search,
                  t(locale, "header_command_tooltip"),
                  false,
                  true,
                  false,
                ) {
                  add_step_palette = true;
                }
              }
              let has_log_error = self
                .wb
                .tabs
                .iter()
                .any(|tab| tab.logs.iter().any(|entry| entry.level == LogLevel::Error));
              if title_icon_button(
                ui,
                &theme,
                IconName::PanelBottom,
                t(locale, "header_bottom_dock"),
                dock_shown,
                true,
                has_log_error,
              ) {
                toggle_logs_clicked = true;
              }
              if title_icon_button(
                ui,
                &theme,
                IconName::PanelRight,
                t(locale, "header_panel"),
                view_shown,
                palette_enabled,
                false,
              ) {
                toggle_panel_clicked = true;
              }
              if title_icon_button(
                ui,
                &theme,
                IconName::Settings,
                t(locale, "menu_settings"),
                settings_shown,
                true,
                false,
              ) {
                open_settings = true;
              }

              ui.container(Style::row().w(1.0).h(18.0).bg(hairline))
                .children(|_| {});

              // Window controls (React title bar): 46px wide full-height hover
              // wash, close keeps CPUI's red hover button.
              let ((), min_resp) = ui
                .container(
                  Style::row()
                    .w(46.0)
                    .h(36.0)
                    .items_center()
                    .justify_center(),
                )
                .hover(|s| s.bg(theme.foreground.alpha(0.08)))
                .children_with_response(|ui| {
                  ui.icon(IconName::Minus)
                    .size(14.0)
                    .text_color(theme.foreground);
                });
              ui.tooltip(&min_resp, t(locale, "header_minimize"));
              if min_resp.clicked() {
                ui.minimize_window();
              }
              let max_label = if maximized {
                t(locale, "header_restore")
              } else {
                t(locale, "header_maximize")
              };
              let ((), max_resp) = ui
                .container(
                  Style::row()
                    .w(46.0)
                    .h(36.0)
                    .items_center()
                    .justify_center(),
                )
                .hover(|s| s.bg(theme.foreground.alpha(0.08)))
                .children_with_response(|ui| {
                  ui.icon(if maximized {
                    IconName::WindowRestore
                  } else {
                    IconName::WindowMaximize
                  })
                  .size(14.0)
                  .text_color(theme.foreground);
                });
              ui.tooltip(&max_resp, max_label);
              if max_resp.clicked() {
                ui.set_window_maximized(!maximized);
              }
              if ui
                .add(TitleCloseButton)
                .tooltip(t(locale, "header_close"))
                .clicked()
              {
                ui.request_close();
              }
            });
        });

        ui.container(Style::row().w_fill().h(1.0).bg(hairline))
          .children(|_| {});

        if let Some(panel) = view_toggle {
          if panel == ViewPanel::Ai {
            let opening = self.wb.view_panel != Some(ViewPanel::Ai);
            if opening {
              self.wb.ai.config_loaded = false;
              self.wb.ai.key_loaded = false;
              self.wb.ai.key_loading = false;
              self.wb.ai.focus_input = true;
            }
          }
          self.wb.toggle_view_panel(panel);
        }

        // ---- main workspace ----
        let view_open = has_file && !simple_mode && self.wb.view_panel.is_some();
        ui.row().w_fill().fill().gap(if view_open { 0.0 } else { 8.0 }).children(|ui| {
          let canvas_full_bleed = has_file;
          ui.column()
            .fill()
            .p(if canvas_full_bleed { 0.0 } else { 12.0 })
            .gap(if canvas_full_bleed { 0.0 } else { 8.0 })
            .children(|ui| {
            if let Some(error) = &active_error {
              ui.card().children(|ui| {
                ui.heading(format_args!("{}:", t(locale, "open_failed")));
                ui.text(error).muted();
              });
            } else if active_loading {
              ui.row().gap(8).items_center().children(|ui| {
                let _ = ui.spinner();
                ui.text(t(locale, "loading")).muted();
              });
            } else if has_file {
              if simple_mode {
                ui.stack().w_fill().fill().children(|ui| {
                  flow_changed = render_simple(
                    ui,
                    &mut self.wb,
                    active_idx,
                    locale,
                    active_running,
                    &mut simple_actions,
                  );
                  let strip = render_tab_strip(
                    ui,
                    &mut self.wb,
                    active_idx,
                    locale,
                    active_running,
                    &mut self.tab_rename,
                  );
                  if let Some(index) = strip.switch_tab {
                    switch_tab = Some(index);
                  }
                  if let Some(index) = strip.close_tab {
                    close_tab = Some(index);
                  }
                  if strip.cancel_clicked {
                    cancel_clicked = true;
                  }
                });
              } else {
                // Canvas workspace: no external toolbar. The whole column is a
                // stack — full-bleed canvas, floating tools rail at the left,
                // and the bottom dock pinned over the lower edge.
                let flow_info = {
                  let tab = &self.wb.tabs[active_idx];
                  tab.file.as_ref().map(|file| FlowFileInfo {
                    name: tab.title.clone(),
                    rows: file.data.rows.len(),
                    cols: file.data.columns,
                    delimiter: display_delimiter(&file.data.delimiter),
                    headers: file.data.headers.clone(),
                    preview_rows: file.data.rows.iter().take(5).cloned().collect(),
                  })
                };
                let window_h = ui.window_size().1;
                // The canvas starts right below the 36px title bar + 1px hairline;
                // a maximized dock fills the remaining window height (React
                // BottomDock: top 36, height calc(100vh - 36px)).
                let dock_max_h = (window_h - 37.0).max(160.0);
                let dock_inset = if self.wb.dock_open {
                  if self.wb.dock_maximized {
                    dock_max_h
                  } else {
                    self.wb.dock_height.clamp(160.0, dock_max_h)
                  }
                } else {
                  0.0
                };
                let mut dock_actions = crate::workbench::render::DockActions::default();
                ui.stack().w_fill().fill().children(|ui| {
                  // canvas: full-bleed warm desk (--canvas-bg), no rounded card border.
                  ui.stack().w_fill().fill().children(|ui| {
                    let canvas_locked = active_running || self.wb.tabs[active_idx].flow.canvas_locked;
                    let run_state = {
                      let tab = &self.wb.tabs[active_idx];
                      if active_running || tab.run.is_some() {
                        crate::flow::RunVisualState::Running
                      } else if tab.run_error.is_some()
                        || tab
                          .result
                          .as_ref()
                          .is_some_and(|result| !result.execution.success)
                      {
                        crate::flow::RunVisualState::Error
                      } else if tab.result.is_some() {
                        crate::flow::RunVisualState::Success
                      } else {
                        crate::flow::RunVisualState::Idle
                      }
                    };
                    self.wb.tabs[active_idx].flow.run_state = run_state;
                    flow_changed = self.wb.tabs[active_idx].flow.ui(
                      ui,
                      locale,
                      flow_info.as_ref(),
                      canvas_locked,
                      self.wb.view_text_focused,
                      dock_inset,
                    );
                    if let Some(col) = self.wb.tabs[active_idx].flow.copy_column_request.take() {
                      let values: Vec<String> = self.wb.tabs[active_idx]
                        .file
                        .as_ref()
                        .map(|file| {
                          file
                            .data
                            .rows
                            .iter()
                            .filter_map(|row| row.get(col).cloned())
                            .collect()
                        })
                        .unwrap_or_default();
                      ui.copy_text(values.join("\n"));
                    }
                    if let Some(command) = self.wb.tabs[active_idx].flow.help_request.take() {
                      self.command_help = Some(command);
                      self.help_open = true;
                      ui.open_dialog(HELP_DIALOG_KEY);
                    }
                    if self.wb.tabs[active_idx].flow.take_run_request() {
                      run_requested = true;
                    }
                  });

                  // floating tools rail (select / pan / canvas menu)
                  {
                    let rail_theme = ui.theme();
                    let flow = &mut self.wb.tabs[active_idx].flow;
                    render_canvas_rail(ui, flow, &rail_theme, locale);
                  }

                  // multi-select floating bar (React FlowPanel multi-selection):
                  // `N 项 │ Ctrl C 复制 · Del 删除` centred above the dock.
                  let selected_count = self.wb.tabs[active_idx].flow.selected_count();
                  if selected_count >= 2 {
                    let bar_theme = ui.theme();
                    ui.row()
                      .absolute()
                      .left(0.0)
                      .right(0.0)
                      .bottom(dock_inset + 14.0)
                      .justify_center()
                      .children(|ui| {
                        ui.row()
                          .h(30.0)
                          .px(12.0)
                          .gap(8.0)
                          .items_center()
                          .rounded(8.0)
                          .bg(bar_theme.surface)
                          .border(1.0, bar_theme.border)
                          .shadow(16.0, 4.0, bar_theme.foreground.alpha(0.12))
                          .children(|ui| {
                            ui.text(
                              t(locale, "multi_selected")
                                .replace("{count}", &selected_count.to_string()),
                            )
                            .font_medium()
                            .text_size(12.0)
                            .text_color(bar_theme.foreground);
                            ui.container(
                              Style::row().w(1.0).h(12.0).bg(bar_theme.border),
                            )
                            .children(|_| {});
                            ui.text(t(locale, "multi_actions"))
                              .mono()
                              .text_size(10.5)
                              .text_color(bar_theme.muted_foreground);
                          });
                      });
                  }

                  // first-step guide (React FirstStepGuide): shown on an empty
                  // pipeline canvas until a step is added or dismissed.
                  let has_steps = self.wb.tabs[active_idx]
                    .flow
                    .nodes
                    .iter()
                    .any(|node| node.is_step());
                  let guide_hidden = self.wb.tabs[active_idx].flow.hide_first_guide;
                  if !has_steps && !guide_hidden {
                    let guide_theme = ui.theme();
                    ui.row()
                      .absolute()
                      .left(0.0)
                      .right(0.0)
                      .top(0.0)
                      .bottom(dock_inset + 40.0)
                      .justify_center()
                      .items_center()
                      .children(|ui| {
                        ui.column()
                          .w(380.0)
                          .p(18.0)
                          .gap(10.0)
                          .rounded(12.0)
                          .bg(guide_theme.surface)
                          .border(1.0, guide_theme.border)
                          .shadow(24.0, 8.0, guide_theme.foreground.alpha(0.12))
                          .children(|ui| {
                            ui.text(t(locale, "first_step_title"))
                              .font_medium()
                              .text_size(15.0)
                              .text_color(guide_theme.foreground);
                            ui.text(t(locale, "first_step_desc"))
                              .text_size(12.5)
                              .line_height(19.0)
                              .text_color(guide_theme.muted_foreground);
                            ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                              if ui
                                .button(t(locale, "first_step_add"))
                                .small()
                                .primary()
                                .clicked()
                              {
                                add_step_palette = true;
                              }
                              if ui
                                .button(t(locale, "open_sample"))
                                .small()
                                .outline()
                                .clicked()
                              {
                                sample_clicked = true;
                              }
                              ui.spacer();
                              if ui
                                .button(t(locale, "first_step_dismiss"))
                                .small()
                                .ghost()
                                .clicked()
                              {
                                self.wb.tabs[active_idx].flow.hide_first_guide = true;
                              }
                            });
                          });
                      });
                  }

                  // Demo reveal pill (design 027 §11.2): the sample pipeline
                  // installs itself one click at a time, bottom centre.
                  let demo_pill = self
                    .demo_reveal
                    .clone()
                    .filter(|demo| demo.tab_id == self.wb.tabs[active_idx].id);
                  if let Some(demo) = demo_pill {
                    let pill_theme = ui.theme();
                    let (caption, progress, is_complete) =
                      if demo.stage == DemoRevealStage::Running {
                        (
                          t(locale, "onboarding_demo_reveal_running").to_string(),
                          None,
                          false,
                        )
                      } else {
                        let complete = demo.revealed >= 3;
                        let caption = if complete {
                          t(locale, "onboarding_demo_reveal_ready").to_string()
                        } else {
                          demo_reveal_caption(locale, demo.revealed).to_string()
                        };
                        (caption, Some((demo.revealed, 3usize)), complete)
                      };
                    ui.row()
                      .absolute()
                      .left(0.0)
                      .right(0.0)
                      .bottom(dock_inset + 14.0)
                      .justify_center()
                      .children(|ui| {
                        ui.row()
                          .h(30.0)
                          .pl(6.0)
                          .pr(4.0)
                          .gap(8.0)
                          .items_center()
                          .rounded(15.0)
                          .bg(pill_theme.surface)
                          .border(1.0, pill_theme.accent.alpha(0.3))
                          .shadow(16.0, 4.0, pill_theme.foreground.alpha(0.12))
                          .children(|ui| {
                            if let Some((installed, total)) = progress {
                              ui.container(
                                Style::row()
                                  .h(18.0)
                                  .px(8.0)
                                  .items_center()
                                  .justify_center()
                                  .rounded(9.0)
                                  .bg(pill_theme.accent),
                              )
                              .children(|ui| {
                                ui.text(format!("{installed}/{total}"))
                                  .mono()
                                  .tabular_nums(true)
                                  .font_semibold()
                                  .text_size(10.0)
                                  .text_color(pill_theme.accent_foreground);
                              });
                            }
                            ui.text(caption)
                              .font_medium()
                              .text_size(12.0)
                              .text_color(pill_theme.accent);
                            if demo.stage == DemoRevealStage::Steps {
                              let advance_label = if is_complete {
                                t(locale, "onboarding_demo_reveal_run")
                              } else {
                                t(locale, "onboarding_demo_reveal_next")
                              };
                              if ui
                                .button(advance_label)
                                .small()
                                .primary()
                                .clicked()
                              {
                                demo_advance_clicked = true;
                              }
                              if ui
                                .button(t(locale, "onboarding_demo_reveal_skip"))
                                .small()
                                .ghost()
                                .clicked()
                              {
                                demo_skip_clicked = true;
                              }
                            }
                          });
                      });
                  }

                  // bottom dock: logs / result / runs, overlaid at the bottom edge.
                  if self.wb.dock_open {
                    ui.container(
                      Style::column()
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .bottom(0.0),
                    )
                    .children(|ui| {
                      dock_actions = render_bottom_dock(
                        ui,
                        &mut self.wb,
                        active_idx,
                        locale,
                        active_running,
                        dock_max_h,
                      );
                    });
                  }

                  // Tab strip floats over the canvas top edge (React HomeView
                  // absolute left-2 right-2 top-9 h-9), not a separate row.
                  let strip = render_tab_strip(
                    ui,
                    &mut self.wb,
                    active_idx,
                    locale,
                    active_running,
                    &mut self.tab_rename,
                  );
                  if let Some(index) = strip.switch_tab {
                    switch_tab = Some(index);
                  }
                  if let Some(index) = strip.close_tab {
                    close_tab = Some(index);
                  }
                  if strip.cancel_clicked {
                    cancel_clicked = true;
                  }
                });
                if dock_actions.export_logs {
                  export_logs_text = Some(dock_actions.export_log_text.clone());
                }
                if dock_actions.open_logs_dir {
                  open_logs_dir_clicked = true;
                }
                if dock_actions.open_history {
                  self.history_dialog.open = true;
                  self.history_dialog.search.clear();
                  self.history_dialog.expanded = None;
                  self.history_dialog.dragging = None;
                  self.history_dialog.loading = true;
                  self.tasks.load_history();
                  ui.open_dialog(HISTORY_DIALOG_KEY);
                }
                if let Some(plan_index) = dock_actions.open_branch_result {
                  let tab = &mut self.wb.tabs[active_idx];
                  if let Some(position) = tab
                    .branches
                    .iter()
                    .position(|branch| branch.index == plan_index)
                  {
                    tab.select_branch(position);
                    tab.dock_tab = DockTab::Result;
                    tab.result_unread = false;
                  }
                }
                if let Some(plan_index) = dock_actions.rerun_branch {
                  let _ = self.wb.start_run_with_selection(
                    &mut self.tasks,
                    active_idx,
                    locale,
                    self.xan,
                    Some(vec![plan_index]),
                  );
                }
                if dock_actions.run_remaining {
                  let tab = &self.wb.tabs[active_idx];
                  let plan_total = tab.flow.branches().len();
                  let ran: Vec<usize> = tab.branches.iter().map(|branch| branch.index).collect();
                  let remaining: Vec<usize> = (0..plan_total)
                    .filter(|index| !ran.contains(index))
                    .collect();
                  if !remaining.is_empty() {
                    let _ = self.wb.start_run_with_selection(
                      &mut self.tasks,
                      active_idx,
                      locale,
                      self.xan,
                      Some(remaining),
                    );
                  }
                }
                if dock_actions.cancel_run {
                  self.wb.cancel_run(&mut self.tasks, active_idx, locale);
                }
              }
            } else {
              // Landing page (design 032 reworked by 097): lazy-load flow
              // templates so "Recent flows" mirrors the React templateStore.
              if !self.tools.templates.loaded && !self.tools.templates.loading {
                self.tools.templates.loading = true;
                self.tasks.load_templates();
              }
              let mut recent_flows: Vec<crate::tools::templates::TemplateEntry> =
                self.tools.templates.templates.clone();
              recent_flows.sort_by(|a, b| b.updated.cmp(&a.updated));
              recent_flows.truncate(5);
              render_empty_state(
                ui,
                locale,
                &theme,
                &self.recent_files,
                &recent_flows,
                &mut recent_open,
                &mut import_workflow_clicked,
                &mut replay_flow_open,
                &mut open_simple_tool,
                &mut open_convert_menu,
                &mut sample_clicked,
                &mut open_clicked,
              );
            }
          });
          if has_file && !simple_mode && self.wb.view_panel.is_some() {
            view_actions = render_view_dock(ui, &mut self.wb, active_idx, locale, active_running);
          } else {
            self.wb.view_text_focused = false;
          }
        });

              });

      // Command palette overlay (Ctrl+F / menu-bar field), anchored under the
      // title bar and centred like the React shell's CommandPalette.
      let palette_tabs: Vec<(String, String)> = self
        .wb
        .tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
          let detail = tab
            .file
            .as_ref()
            .map(|file| file.path.clone())
            .unwrap_or_else(|| {
              if index == active_idx {
                t(locale, "tab_current").to_string()
              } else {
                String::new()
              }
            });
          (tab.display_title(locale), detail)
        })
        .collect();
      let palette_result =
        if self.wb.tabs[active_idx].flow.palette_open && !ui.is_dialog_open(SETTINGS_DIALOG_KEY) {
          let theme = ui.theme();
          render_command_palette(
            ui,
            locale,
            &theme,
            &mut self.wb.tabs[active_idx].flow,
            &self.recent_files,
            &palette_tabs,
            self.wb.simple_mode || window_width < 960.0,
          )
        } else {
          PaletteResult::None
        };
      match palette_result {
        PaletteResult::PickCommand(id) => {
          self.wb.tabs[active_idx].flow.pick_palette_command(&id);
          self.wb.tabs[active_idx].flow.take_changed();
          self.wb.invalidate_result(active_idx);
          ui.request_repaint();
        }
        PaletteResult::ShowCommandHelp(id) => {
          self.wb.tabs[active_idx].flow.close_palette();
          self.command_help = Some(id);
          self.help_open = true;
          ui.open_dialog(HELP_DIALOG_KEY);
          ui.request_repaint();
        }
        PaletteResult::FocusNode(node_id) => {
          let flow = &mut self.wb.tabs[active_idx].flow;
          flow.close_palette();
          flow.focus_node(node_id);
          flow.take_changed();
          ui.request_repaint();
        }
        PaletteResult::OpenRecent(path) => {
          self.wb.tabs[active_idx].flow.close_palette();
          recent_open = Some(path);
          ui.request_repaint();
        }
        PaletteResult::SwitchTab(index) => {
          self.wb.tabs[active_idx].flow.close_palette();
          switch_tab = Some(index);
          ui.request_repaint();
        }
        PaletteResult::Close => {
          ui.request_repaint();
        }
        PaletteResult::None => {}
      }
    });

    let flow_expr_request = self
      .wb
      .tabs
      .get_mut(active_idx)
      .and_then(|tab| tab.flow.expression_edit_request.take());
    if let Some(node_id) = flow_expr_request.or(simple_actions.open_expression) {
      let tab = &self.wb.tabs[active_idx];
      let node = tab
        .flow
        .nodes
        .iter()
        .find(|node| node.id == node_id && node.kind == crate::flow::model::NodeKind::Filter);
      if let Some(node) = node {
        let columns = tab
          .file
          .as_ref()
          .map(|file| file.data.headers.clone())
          .unwrap_or_default();
        self.expression.open(
          ExpressionTarget {
            tab_id: tab.id.clone(),
            node_id,
          },
          node.expression.clone(),
          columns,
        );
        ui.open_dialog(EXPRESSION_DIALOG_KEY);
      }
    }

    let sql_request = self
      .wb
      .tabs
      .get_mut(active_idx)
      .and_then(|tab| tab.flow.duckdb_edit_request.take());
    if let Some((node_id, param_name)) = sql_request {
      let tab = &self.wb.tabs[active_idx];
      let value = tab
        .flow
        .nodes
        .iter()
        .find(|node| node.id == node_id && node.kind == crate::flow::model::NodeKind::Command)
        .and_then(|node| node.params.get(&param_name).cloned())
        .unwrap_or_default();
      let columns = tab
        .file
        .as_ref()
        .map(|file| file.data.headers.clone())
        .unwrap_or_default();
      self.duckdb_sql.open(
        DuckdbSqlTarget {
          tab_id: tab.id.clone(),
          node_id,
          param_name,
        },
        value,
        columns,
        None,
      );
      ui.open_dialog(DUCKDB_SQL_DIALOG_KEY);
    }

    if open_convert_excel {
      self.tools.convert.apply_last_if_needed();
      self.tools.convert.target = "xlsx".to_string();
      self.tools.convert.target_chosen = true;
      if let Some(path) = self
        .wb
        .tabs
        .get(self.wb.active)
        .and_then(|tab| tab.file.as_ref().map(|file| file.path.clone()))
      {
        self.tools.convert.add_roots([path]);
      }
      if let Some((roots, recursive)) = self.tools.convert.prepare_scan() {
        self.tasks.scan_convert_sources(roots, recursive);
      }
      ui.open_dialog(CONVERT_DIALOG_KEY);
    }
    if open_convert_menu {
      self.tools.convert.apply_last_if_needed();
      ui.open_dialog(CONVERT_DIALOG_KEY);
    }

    let convert_actions = render_convert_dialog(ui, &mut self.tools.convert, locale);
    if let Some((roots, recursive)) = convert_actions.scan {
      self.tasks.scan_convert_sources(roots, recursive);
    }
    if let Some((run_id, request)) = convert_actions.start {
      self.tasks.convert_files(run_id, request);
    }
    if let Some(run_id) = convert_actions.cancel {
      self.tasks.cancel_convert(&run_id);
    }
    if !convert_actions.reveal.is_empty() {
      self.tasks.reveal_paths(convert_actions.reveal);
    }
    if convert_actions.clear_last {
      self.tasks.clear_convert_last_record();
    }
    if let Some(tool) = open_simple_tool {
      self.tools.simple.open(tool);
      ui.open_dialog(tool.dialog_key());
    }
    if let Some((tool_id, job)) = render_simple_dialog(ui, &mut self.tools.simple, locale) {
      self.tasks.run_simple_tool(tool_id, locale, job);
    }
    if let Some(path) = self.tools.simple.take_open_request() {
      self.tasks.reveal_paths(vec![path]);
    }
    let export_dialog_result = self
      .simple_export
      .as_mut()
      .map(|state| render_simple_export_dialog(ui, state, locale));
    match export_dialog_result {
      Some(SimpleExportDialogResult::Cancel) => {
        self.simple_export = None;
      }
      Some(SimpleExportDialogResult::Submit {
        format,
        delimiter,
        path,
      }) => {
        if let Some(state) = self.simple_export.take() {
          if let Some(idx) = self.wb.tab_index(&state.tab_id) {
            let source_delimiter = self.wb.tabs[idx]
              .file
              .as_ref()
              .map(|file| file.data.delimiter.clone())
              .unwrap_or_else(|| ",".to_string());
            self.pending_simple_export = Some(PendingSimpleExport {
              tab_id: state.tab_id.clone(),
              format,
              delimiter,
              path,
              source_delimiter,
            });
            if !self.wb.start_run(&mut self.tasks, idx, locale, self.xan) {
              self.pending_simple_export = None;
            }
          }
        }
      }
      _ => {}
    }

    if open_templates {
      ui.open_dialog(TEMPLATES_DIALOG_KEY);
    }
    if open_settings {
      self.settings.open();
      ui.open_dialog(SETTINGS_DIALOG_KEY);
    }
    if std::mem::take(&mut self.open_settings_from_ai) {
      self.settings.open();
      self.settings.group = crate::settings::SettingsGroup::Ai;
      self.settings.search.clear();
      ui.open_dialog(SETTINGS_DIALOG_KEY);
    }
    let template_actions =
      render_templates_dialog(ui, &mut self.tools.templates, locale, active_running);
    for action in template_actions {
      match action {
        TemplateAction::Load => self.tasks.load_templates(),
        TemplateAction::SaveCurrent { name, description } => {
          if name.is_empty() {
            self.tools.templates.message = Some(t(locale, "templates_name_required").to_string());
          } else {
            let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
            let steps = self.wb.tabs[idx].flow.step_commands().len();
            if steps == 0 {
              self.tools.templates.message = Some(t(locale, "templates_no_steps").to_string());
            } else {
              let now = crate::workbench::now_local_string();
              let entry = TemplateEntry {
                id: format!(
                  "tpl-{}-{}",
                  now.replace([' ', ':'], "-"),
                  self.tools.templates.templates.len() + 1
                ),
                name,
                description,
                created: now.clone(),
                updated: now,
                graph: self.wb.tabs[idx].flow.graph_json(),
              };
              self.tools.templates.name.clear();
              self.tools.templates.description.clear();
              self.tools.templates.loading = true;
              self.tools.templates.message = None;
              self.tasks.save_template(entry.to_json().to_string());
            }
          }
        }
        TemplateAction::Delete(id) => {
          self.tools.templates.loading = true;
          self.tasks.delete_template(id);
        }
        TemplateAction::Apply(graph) => {
          let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
          if !active_running {
            match self.wb.tabs[idx].flow.load_graph_json(&graph) {
              Ok(()) => {
                self.wb.tabs[idx].clear_run_result();
                self.wb.invalidate_result(idx);
                self.tools.templates.message = Some(t(locale, "templates_applied").to_string());
              }
              Err(error) => {
                self.tools.templates.message = Some(format!(
                  "{}: {}",
                  t(locale, "templates_apply_failed"),
                  one_line(&error)
                ));
              }
            }
          }
        }
      }
    }
    self.open_menu = open_menu;
    let duckdb_actions = render_duckdb_dialog(ui, &mut self.tools.duckdb, locale);
    if let Some(path) = duckdb_actions.load_tables {
      self.tasks.list_duckdb_tables(path);
    }
    if let Some((path, table)) = duckdb_actions.load_preview {
      self.tasks.read_duckdb_preview(path, table);
    }
    let settings_actions = render_settings_dialog(ui, &mut self.settings, locale, false);
    for action in settings_actions {
      match action {
        SettingsAction::Load => self.tasks.load_settings(),
        SettingsAction::Save(config) => {
          self.apply_settings_runtime(&config);
          self.tasks.save_settings(config);
        }
        SettingsAction::CheckUpdate(source) => {
          self
            .tasks
            .check_update_now(source, env!("CARGO_PKG_VERSION").to_string());
        }
        SettingsAction::OpenUrl(url) => {
          if let Err(error) = easycsv_core::update::open_release_url(&url) {
            self.settings.error = Some(format!(
              "{}: {}",
              t(locale, "settings_open_failed"),
              one_line(&error)
            ));
          }
        }
        SettingsAction::ClearHistory => {
          self.tasks.clear_history();
          self.wb.history.clear();
          self.notice = Some(t(locale, "maintenance_history_cleared").to_string());
        }
        SettingsAction::OpenLogsDir => {
          let dir = easycsv_core::config::get_resources_dir()
            .join("data")
            .join("logs");
          let _ = std::fs::create_dir_all(&dir);
          #[cfg(target_os = "windows")]
          {
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
          }
          #[cfg(target_os = "macos")]
          {
            let _ = std::process::Command::new("open").arg(&dir).spawn();
          }
          #[cfg(all(unix, not(target_os = "macos")))]
          {
            let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
          }
        }
        SettingsAction::ClearRecentFiles => {
          self.recent_files.clear();
          crate::recent::save(&self.recent_files);
          self.notice = Some(t(locale, "maintenance_recent_cleared").to_string());
        }
        SettingsAction::LoadPluginCatalog(refresh) => {
          self.settings.plugin_loading = !refresh || self.settings.plugin_view.is_none();
          self.settings.plugin_refreshing = refresh;
          self.tasks.load_plugin_catalog(refresh);
        }
        SettingsAction::InstallPlugin(name) => {
          self.tasks.install_plugin(name);
        }
        SettingsAction::CancelPluginInstall(name) => {
          self.tasks.cancel_plugin_install(name);
        }
        SettingsAction::UninstallPlugin(name) => {
          self.tasks.uninstall_plugin(name);
        }
        SettingsAction::OpenPath(path) => {
          self.tasks.reveal_paths(vec![path]);
        }
        SettingsAction::LoadAiKey(provider) => {
          self.tasks.load_ai_key(provider);
        }
        SettingsAction::SaveAiKey(provider, api_key) => {
          self.wb.ai.config_loaded = false;
          self.wb.ai.key_loaded = false;
          self.tasks.save_ai_key(provider, api_key);
        }
        SettingsAction::ClearAiKey(provider) => {
          self.wb.ai.config_loaded = false;
          self.wb.ai.key_loaded = false;
          self.tasks.delete_ai_key(provider);
        }
        SettingsAction::AiConfigChanged => {
          self.wb.ai.config_loaded = false;
          self.wb.ai.key_loaded = false;
          self.wb.ai.key_loading = false;
          self.wb.ai.key_error = None;
          self.wb.ai.api_key.clear();
        }
      }
    }
    if self.history_dialog.open {
      match render_history_dialog(ui, &self.wb, &mut self.history_dialog, locale) {
        HistoryDialogAction::Refresh => {
          self.history_dialog.loading = true;
          self.tasks.load_history();
        }
        HistoryDialogAction::Close => {
          self.history_dialog.open = false;
          ui.close_dialog(HISTORY_DIALOG_KEY);
        }
        HistoryDialogAction::None => {}
      }
    }
    if let Some(action) = render_expression_dialog(ui, &mut self.expression, locale) {
      match action {
        ExpressionDialogAction::Apply { target, value } => {
          if let Some(idx) = self.wb.tabs.iter().position(|tab| tab.id == target.tab_id) {
            if self.wb.tabs[idx].run.is_none() {
              self.wb.tabs[idx]
                .flow
                .set_filter_expression(target.node_id, value);
              self.wb.invalidate_result(idx);
            }
          }
          self.expression.close();
          ui.close_dialog(EXPRESSION_DIALOG_KEY);
        }
        ExpressionDialogAction::Cancel => {
          self.expression.close();
          ui.close_dialog(EXPRESSION_DIALOG_KEY);
        }
      }
    }
    if let Some(action) = render_duckdb_sql_dialog(ui, &mut self.duckdb_sql, locale) {
      match action {
        DuckdbSqlAction::Apply { target, value } => {
          if let Some(idx) = self.wb.tabs.iter().position(|tab| tab.id == target.tab_id) {
            if self.wb.tabs[idx].run.is_none() {
              self.wb.tabs[idx]
                .flow
                .set_command_param(target.node_id, &target.param_name, value);
              self.wb.invalidate_result(idx);
            }
          }
          self.duckdb_sql.close();
          ui.close_dialog(DUCKDB_SQL_DIALOG_KEY);
        }
        DuckdbSqlAction::Cancel => {
          self.duckdb_sql.close();
          ui.close_dialog(DUCKDB_SQL_DIALOG_KEY);
        }
      }
    }
    if let Some(message) = self.notice.take() {
      ui.toast(message).duration(std::time::Duration::from_secs(4));
    }
    if self.about_open && ui.is_dialog_open(ABOUT_DIALOG_KEY) {
      let mut open_repo = false;
      let mut close_about = false;
      let dialog_theme = ui.theme();
      ui.dialog(ABOUT_DIALOG_KEY)
        .title(t(locale, "menu_about"))
        .children(|ui| {
          ui.column().w(360.0).gap(8).children(|ui| {
            ui.text("Easy Csv").text_size(18.0).font_medium().text_color(dialog_theme.foreground);
            ui.text(format!("v{}", env!("CARGO_PKG_VERSION")))
              .mono()
              .text_sm()
              .text_color(dialog_theme.muted_foreground);
            ui.text(t(locale, "about_desc"))
              .text_sm()
              .text_color(dialog_theme.muted_foreground)
              .line_height(20.0);
            ui.row().gap(8).items_center().children(|ui| {
              if ui.button(t(locale, "about_github")).small().outline().clicked() {
                open_repo = true;
              }
              ui.spacer();
              if ui.button(t(locale, "header_close")).small().primary().clicked() {
                close_about = true;
              }
            });
          });
        });
      if open_repo {
        let _ = easycsv_core::update::open_release_url("https://github.com/tansen87/easy-csv");
      }
      if close_about {
        ui.close_dialog(ABOUT_DIALOG_KEY);
        self.about_open = false;
      }
    }
    if self.help_open && ui.is_dialog_open(HELP_DIALOG_KEY) {
      let mut open_docs = false;
      let mut close_help = false;
      let dialog_theme = ui.theme();
      let command_help = self.command_help.clone();
      let zh = locale == Locale::Zh;
      ui.dialog(HELP_DIALOG_KEY)
        .title(if command_help.is_some() {
          t(locale, "command_help")
        } else {
          t(locale, "menu_help_center")
        })
        .children(|ui| {
          ui.column().w(440.0).gap(8).children(|ui| {
            if let Some(id) = command_help.as_deref() {
              if let Some(spec) = easycsv_core::commands::find_command(id) {
                ui.text(spec.name.clone())
                  .text_size(14.0)
                  .font_semibold()
                  .text_color(dialog_theme.foreground);
                ui.text(spec.description_for(zh).to_string())
                  .text_sm()
                  .text_color(dialog_theme.foreground);
                ui.text(format!("{} · {}", t(locale, "palette_commands"), spec.category))
                  .text_size(11.0)
                  .text_color(dialog_theme.muted_foreground);
                if !spec.parameters.is_empty() {
                  ui.container(
                    Style::row().w_fill().h(1.0).bg(dialog_theme.border.alpha(0.6)),
                  )
                  .children(|_| {});
                  ui.scroll().w_fill().max_h(260.0).gap(4.0).children(|ui| {
                    for param in &spec.parameters {
                      ui.row().w_fill().gap(8.0).items_start().children(|ui| {
                        ui.container(Style::row().w(110.0)).children(|ui| {
                          ui.text(param.name.clone())
                            .mono()
                            .text_size(11.5)
                            .text_color(dialog_theme.foreground);
                        });
                        let desc = if zh {
                          param
                            .description_cn
                            .as_deref()
                            .filter(|value| !value.is_empty())
                            .unwrap_or(&param.description)
                        } else {
                          &param.description
                        };
                        ui.container(Style::column().w_fill().gap(1.0)).children(|ui| {
                          ui.text(desc.to_string())
                            .text_size(11.5)
                            .text_color(dialog_theme.muted_foreground);
                          let mut meta = String::new();
                          if param.required {
                            meta.push_str(t(locale, "param_required"));
                          }
                          let default_value = param.default_value();
                          if !default_value.is_empty() {
                            if !meta.is_empty() {
                              meta.push_str(" · ");
                            }
                            meta.push_str(&format!("default {default_value}"));
                          }
                          if !meta.is_empty() {
                            ui.text(meta)
                              .mono()
                              .text_size(10.0)
                              .text_color(dialog_theme.muted_foreground.alpha(0.70));
                          }
                        });
                      });
                    }
                  });
                }
              } else {
                ui.text(t(locale, "palette_empty_title").replace("{query}", id))
                  .text_sm()
                  .text_color(dialog_theme.muted_foreground);
              }
            } else {
              ui.text(t(locale, "help_intro"))
                .text_sm()
                .text_color(dialog_theme.foreground);
              for line in [
                t(locale, "help_tip_open"),
                t(locale, "help_tip_run"),
                t(locale, "help_tip_palette"),
                t(locale, "help_tip_pipeline"),
              ] {
                ui.text(format!("• {line}"))
                  .text_sm()
                  .text_color(dialog_theme.muted_foreground);
              }
            }
            ui.row().gap(8).items_center().children(|ui| {
              if command_help.is_none()
                && ui.button(t(locale, "help_open_docs")).small().outline().clicked()
              {
                open_docs = true;
              }
              ui.spacer();
              if ui.button(t(locale, "header_close")).small().primary().clicked() {
                close_help = true;
              }
            });
          });
        });
      if open_docs {
        let _ = easycsv_core::update::open_release_url("https://github.com/tansen87/easy-csv#readme");
      }
      if close_help {
        ui.close_dialog(HELP_DIALOG_KEY);
        self.help_open = false;
        self.command_help = None;
      }
    }
    if let Some((title, description, persistent)) = self.pending_update_toast.take() {
      let toast = ui.toast(title).description(description).primary();
      if persistent {
        toast.persistent();
      } else {
        toast.duration(std::time::Duration::from_secs(6));
      }
    }
    // ViewModeSwitch announces the workspace it just switched to (design 089).
    if let Some(simple) = mode_switched_to {
      let message = if simple {
        t(locale, "mode_simple")
      } else {
        t(locale, "mode_advanced")
      };
      ui.toast(message).duration(std::time::Duration::from_secs(2));
    }

    // ---- post-frame actions ----
    if let Some(idx) = switch_tab {
      if idx < self.wb.tabs.len() {
        self.wb.active = idx;
        if self.wb.dock_open && self.wb.tabs[idx].dock_tab == DockTab::Result {
          self.wb.tabs[idx].result_unread = false;
        }
      }
    }
    if undo_clicked {
      let flow = &mut self.wb.tabs[active_idx].flow;
      flow.undo();
      self.wb.invalidate_result(active_idx);
    }
    if redo_clicked {
      let flow = &mut self.wb.tabs[active_idx].flow;
      flow.redo();
      self.wb.invalidate_result(active_idx);
    }
    if toggle_logs_clicked {
      if self.wb.dock_open && self.wb.tabs[active_idx].dock_tab == DockTab::Logs {
        self.wb.dock_open = false;
      } else {
        self.wb.tabs[active_idx].dock_tab = DockTab::Logs;
        self.wb.dock_open = true;
      }
    }
    if toggle_panel_clicked {
      // The sidebar icon opens the version-history panel directly (design 076),
      // matching the React shell's MainMenu handler.
      match self.wb.view_panel {
        Some(ViewPanel::Versions) => self.wb.view_panel = None,
        _ => self.wb.toggle_view_panel(ViewPanel::Versions),
      }
    }
    if check_update_clicked {
      self
        .tasks
        .check_update_now("github".to_string(), env!("CARGO_PKG_VERSION").to_string());
    }
    if save_workflow_clicked {
      let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
      let name = self.wb.tabs[idx].title.clone();
      let windows = cfg!(windows);
      let mut dialog = FileDialog::save_file()
        .title(t(locale, "menu_save_pipeline"))
        .file_name(crate::workflow::script_file_name(&name, windows));
      if windows {
        dialog = dialog
          .filter("PowerShell", &["ps1"])
          .filter("Shell Script", &["sh"]);
      } else {
        dialog = dialog
          .filter("Shell Script", &["sh"])
          .filter("PowerShell", &["ps1"]);
      }
      ui.show_file_dialog("workflow-save", dialog);
    }
    if import_workflow_clicked {
      let dialog = FileDialog::open_file()
        .title(t(locale, "menu_import_workflow"))
        .filter("EasyCsv Workflow", &["json"]);
      ui.show_file_dialog("workflow-import", dialog);
    }
    if let Some(template_id) = replay_flow_open {
      let entry = self
        .tools
        .templates
        .templates
        .iter()
        .find(|tpl| tpl.id == template_id)
        .map(|tpl| (tpl.name.clone(), tpl.graph.clone()));
      if let Some((name, graph)) = entry {
        self.pending_replay_flow = Some(PendingReplayFlow {
          tab_id: String::new(),
          name,
          graph,
        });
        ui.show_file_dialog(
          "replay-flow-csv",
          FileDialog::open_file()
            .filter("CSV", &["csv", "tsv", "txt"])
            .title(t(locale, "open_file")),
        );
      }
    }
    if export_workflow_clicked {
      let idx = self.wb.active.min(self.wb.tabs.len().saturating_sub(1));
      let name = self.wb.tabs[idx].title.clone();
      let dialog = FileDialog::save_file()
        .title(t(locale, "menu_export_workflow"))
        .file_name(crate::workflow::workflow_file_name(&name))
        .filter("EasyCsv Workflow", &["json"]);
      ui.show_file_dialog("workflow-export", dialog);
    }
    if help_center_clicked {
      self.command_help = None;
      self.help_open = true;
      ui.open_dialog(HELP_DIALOG_KEY);
    }
    if report_issue_clicked {
      if let Err(error) =
        easycsv_core::update::open_release_url("https://github.com/tansen87/easy-csv/issues/new")
      {
        self.notice = Some(error);
      }
    }
    if about_clicked {
      self.about_open = true;
      ui.open_dialog(ABOUT_DIALOG_KEY);
    }
    if open_new_tab_file_clicked {
      let dialog = FileDialog::open_file()
        .title(t(locale, "open_new_tab"))
        .filter("CSV / TSV / JSON", &["csv", "tsv", "json", "ndjson"]);
      ui.show_file_dialog("open-csv-new-tab", dialog);
    }
    if let Some(idx) = close_tab {
      self.wb.close_tab(&mut self.tasks, idx);
      self.wb.pump_queue(&mut self.tasks, locale);
    }
    if let Some(simple) = toggle_simple_to {
      self.wb.simple_mode = simple;
      if simple {
        let idx = self.wb.active;
        self.wb.tabs[idx].flow.ensure_simple_chain();
      }
    }
    if sample_clicked {
      self.tasks.ensure_sample_data();
    }
    // Demo reveal: drop the pill once the automatic run has finished (or if
    // the demo tab was closed before the run started).
    let demo_finished = self.demo_reveal.as_ref().is_some_and(|demo| {
      if demo.run_started {
        return match self.wb.tab_index(&demo.tab_id) {
          Some(idx) => self.wb.tabs[idx].run.is_none(),
          None => true,
        };
      }
      demo.stage != DemoRevealStage::Steps
        || self.wb.tab_index(&demo.tab_id).is_none()
    });
    if demo_finished {
      self.demo_reveal = None;
    }
    if demo_advance_clicked {
      if let Some(demo) = self.demo_reveal.clone() {
        if demo.stage == DemoRevealStage::Steps {
          if demo.revealed < 3 {
            let revealed = demo.revealed + 1;
            if let Some(idx) = self.wb.tab_index(&demo.tab_id) {
              self.install_demo_step(idx, revealed, locale);
              self.wb.invalidate_result(idx);
              if let Some(state) = self.demo_reveal.as_mut() {
                state.revealed = revealed;
              }
            }
          } else {
            self.demo_start_run(locale, active_running);
          }
        }
      }
    }
    if demo_skip_clicked {
      if let Some(demo) = self.demo_reveal.clone() {
        if demo.stage == DemoRevealStage::Steps {
          if let Some(idx) = self.wb.tab_index(&demo.tab_id) {
            // `demo` is a frozen clone: loop on a local counter, never on
            // `demo.revealed` (that condition never advances - the skip
            // click would install step 1 forever and hang the frame).
            let mut revealed = demo.revealed;
            while revealed < 3 {
              revealed += 1;
              self.install_demo_step(idx, revealed, locale);
            }
            if let Some(state) = self.demo_reveal.as_mut() {
              state.revealed = revealed;
            }
            self.wb.invalidate_result(idx);
            self.demo_start_run(locale, active_running);
          }
        }
      }
    }
    if add_step_palette {
      self.wb.tabs[self.wb.active].flow.open_palette();
      ui.request_repaint();
    }
    if flow_changed {
      self.wb.invalidate_result(active_idx);
    }
    if simple_actions.open_file {
      open_clicked = true;
    }
    if simple_actions.open_export && !active_running {
      let offer = {
        let tab = &self.wb.tabs[self.wb.active];
        tab.file.as_ref().map(|file| {
          let file_name = std::path::Path::new(&file.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| tab.title.clone());
          let stamp: String = crate::workbench::now_local_string()
            .chars()
            .filter(|ch| ch.is_ascii_digit())
            .collect();
          let path = build_simple_export_path(&file.path, &file_name, "csv", &stamp);
          (tab.id.clone(), path)
        })
      };
      if let Some((tab_id, path)) = offer {
        self.simple_export = Some(SimpleExportDialogState {
          tab_id,
          format: "csv".to_string(),
          delimiter: self.fallback_delimiter.clone(),
          path,
        });
      }
    }
    if cancel_clicked {
      let idx = self.wb.active;
      self.wb.cancel_run(&mut self.tasks, idx, locale);
    }
    if let Some(idx) = run_tab {
      if idx < self.wb.tabs.len() {
        self.wb.start_run(&mut self.tasks, idx, locale, self.xan);
      }
    }
    if let Some(idx) = cancel_tab {
      if idx < self.wb.tabs.len() {
        self.wb.cancel_run(&mut self.tasks, idx, locale);
      }
    }
    if run_and_export_clicked && !active_running {
      let idx = self.wb.active;
      let tab_id = self.wb.tabs[idx].id.clone();
      if self.wb.start_run(&mut self.tasks, idx, locale, self.xan) {
        self.auto_export_tab = Some(tab_id);
      }
    }
    if run_requested && !active_running {
      let idx = self.wb.active;
      self.wb.start_run(&mut self.tasks, idx, locale, self.xan);
    }
    if let Some(path) = recent_open {
      if std::path::Path::new(&path).exists() {
        let _ = crate::recent::remember(&mut self.recent_files, &path);
        let idx = self.wb.ensure_open_target();
        self.wb.begin_open(
          &mut self.tasks,
          idx,
          path,
          self.fallback_delimiter.clone(),
          self.force_delimiter,
          locale,
        );
      } else {
        crate::recent::remove(&mut self.recent_files, &path);
        self.notice = Some(t(locale, "recent_missing").to_string());
      }
    }
    if open_clicked {
      ui.show_file_dialog(
        "open-csv",
        FileDialog::open_file()
          .filter("CSV", &["csv", "tsv", "txt"])
          .title(t(locale, "open_file")),
      );
    }
    if let Some(text) = export_logs_text {
      let dir = easycsv_core::config::get_resources_dir()
        .join("data")
        .join("logs");
      let stamp = crate::workbench::now_local_string()
        .replace([':', ' '], "-");
      let path = dir.join(format!("export-{stamp}.log"));
      let saved = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&path, text))
        .is_ok();
      let message = if saved {
        format!("{}: {}", t(locale, "log_exported"), path.display())
      } else {
        t(locale, "log_export_failed").to_string()
      };
      self.notice = Some(message);
    }
    if open_logs_dir_clicked {
      let dir = easycsv_core::config::get_resources_dir()
        .join("data")
        .join("logs");
      let _ = std::fs::create_dir_all(&dir);
      #[cfg(target_os = "windows")]
      {
        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
      }
      #[cfg(target_os = "macos")]
      {
        let _ = std::process::Command::new("open").arg(&dir).spawn();
      }
      #[cfg(all(unix, not(target_os = "macos")))]
      {
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
      }
    }
    if let Some((tab_id, path, delimiter)) = view_actions.load_profile {
      self.tasks.load_profile(tab_id, path, delimiter);
    }
    if let Some((tab_id, pipeline_id)) = view_actions.load_versions {
      self.tasks.load_versions(tab_id, pipeline_id);
    }
    if let Some((tab_id, pipeline_id, versions)) = view_actions.save_versions {
      self.tasks.save_versions(tab_id, pipeline_id, versions);
    }
    if view_actions.graph_changed {
      self.wb.invalidate_result(active_idx);
    }
    if self.wb.view_panel.is_some() {
      self.wb.view_text_focused = view_actions.text_focused;
    }
    if let Some(provider) = view_actions.ai_load_key {
      self.tasks.load_ai_key(provider);
    }
    if view_actions.ai_load_sessions {
      self.tasks.list_ai_sessions();
    }
    if let Some(session_id) = view_actions.ai_load_session {
      self.tasks.load_ai_session(session_id);
    }
    if let Some((request_id, request)) = view_actions.ai_send {
      self.tasks.ai_chat(request_id, request);
    }
    if let Some((session_id, title, messages)) = view_actions.ai_save {
      self.tasks.save_ai_session(session_id, title, messages);
    }
    if let Some((session_id, title)) = view_actions.ai_rename {
      self.tasks.rename_ai_session(session_id, title);
    }
    if let Some(session_id) = view_actions.ai_delete {
      self.tasks.delete_ai_session(session_id);
    }
    if let Some(feedback) = view_actions.ai_feedback {
      self.tasks.save_ai_feedback(feedback);
    }
    if let Some(correction) = view_actions.ai_correction {
      self.tasks.save_ai_correction(correction);
    }
    if view_actions.open_settings {
      self.open_settings_from_ai = true;
    }

    // Simple-mode "Run & export": once the run succeeds, write the result to the
    // path confirmed in SimpleExportDialog (CSV re-delimited / XLSX via core).
    let mut simple_export_ready: Option<PendingSimpleExport> = None;
    if let Some(pending) = self.pending_simple_export.clone() {
      if let Some(idx) = self.wb.tab_index(&pending.tab_id) {
        let tab = &self.wb.tabs[idx];
        if tab.run.is_none() {
          let success = tab.result.as_ref().is_some_and(|result| {
            result.execution.success && !result.execution.output.is_empty()
          });
          if success {
            if !tab.exporting {
              simple_export_ready = Some(pending);
            }
          } else {
            self.pending_simple_export = None;
          }
        }
      } else {
        self.pending_simple_export = None;
      }
    }
    if let Some(pending) = simple_export_ready {
      self.pending_simple_export = None;
      if let Some(idx) = self.wb.tab_index(&pending.tab_id) {
        if let Some(output) = self.wb.tabs[idx]
          .result
          .as_ref()
          .map(|result| result.execution.output.clone())
        {
          self.wb.tabs[idx].exporting = true;
          self.wb.tabs[idx].status =
            tr(locale, "正在导出…", "Exporting…").to_string();
          self.tasks.export_simple_result(
            pending.tab_id.clone(),
            output,
            pending.source_delimiter.clone(),
            pending.format.clone(),
            pending.delimiter.clone(),
            pending.path.clone(),
          );
        }
      }
    }

    // Advanced-mode "Run & export": once the run succeeds, open the save dialog.
    let mut auto_export_ready: Option<String> = None;
    if let Some(tab_id) = self.auto_export_tab.clone() {
      if let Some(idx) = self.wb.tab_index(&tab_id) {
        let tab = &self.wb.tabs[idx];
        if tab.run.is_none() {
          if tab
            .result
            .as_ref()
            .is_some_and(|result| result.execution.success && !result.execution.output.is_empty())
            && !tab.exporting
          {
            auto_export_ready = Some(tab_id);
          } else {
            self.auto_export_tab = None;
          }
        }
      } else {
        self.auto_export_tab = None;
      }
    }
    if let Some(tab_id) = auto_export_ready {
      self.auto_export_tab = None;
      self.show_export_dialog(ui, &tab_id, locale);
    }

    let current_panel = crate::panel_state::PanelState {
      dock_open: self.wb.dock_open,
      dock_height: self.wb.dock_height,
      dock_maximized: self.wb.dock_maximized,
      view_panel: self.wb.view_panel,
      view_width: self.wb.view_width,
    };
    if current_panel != self.panel_state
      && self.wb.dock_drag_start.is_none()
      && self.wb.view_drag_start.is_none()
    {
      self.panel_state = current_panel.clone();
      crate::panel_state::save(&current_panel);
    }

    // Keep polling while background tasks or any tab run is active.
    let any_busy = self.wb.tabs.iter().any(|tab| tab.run.is_some());
    if self.tasks.pending() > 0 || any_busy {
      ui.request_repaint();
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn status_snippet_stays_on_one_line() {
    let multiline = "xan filter: could not parse expression\n |\n1 | amount > 100\n | ^---";
    assert_eq!(
      one_line(multiline),
      "xan filter: could not parse expression"
    );
    assert_eq!(one_line("   \n  "), "");
  }
}

#[cfg(test)]
mod demo_harness_tests {
  use super::*;
  use cpui_test::{Harness, Setup};

  /// Reproduction for the demo-run freeze: drive the real app through the
  /// sample flow (open → install steps → run) and render frames headlessly.
  /// An in-frame infinite loop hangs the process; a watchdog thread turns
  /// that into exit code 101 instead of a silently stuck test.
  #[test]
  fn demo_run_frames_render_without_hanging() {
    std::thread::spawn(|| {
      std::thread::sleep(std::time::Duration::from_secs(60));
      eprintln!("WATCHDOG: demo frame hung, exiting");
      std::process::exit(101);
    });

    let mut app = NativeApp::new();
    let path = easycsv_core::samples::ensure_sample_data_in(&easycsv_core::config::get_resources_dir())
      .expect("sample data")
      .display()
      .to_string();
    // Same sequence as the SampleReady arm.
    let idx = app.wb.push_empty_tab();
    app.wb.active = idx;
    app.wb.begin_open(
      &mut app.tasks,
      idx,
      path,
      ",".to_string(),
      true,
      Locale::Zh,
    );
    // The CSV read is async: pump until it lands (poll, no event blocking).
    let mut loaded = false;
    for _ in 0..200 {
      app.drain_events();
      if app.wb.tabs[idx].file.is_some() {
        loaded = true;
        break;
      }
      std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(loaded, "sample csv should be loaded");

    // Start from the real reveal state: empty canvas, pill visible.
    app.demo_reveal = Some(DemoReveal {
      tab_id: app.wb.tabs[idx].id.clone(),
      revealed: 0,
      stage: DemoRevealStage::Steps,
      run_started: false,
    });
    // The freeze was seen with the bottom dock open on the Logs tab.
    app.wb.dock_open = true;
    app.wb.tabs[idx].dock_tab = crate::workbench::DockTab::Logs;
    app.wb.log_scope_all = true;
    eprintln!("dock_open={} dock_height={}", app.wb.dock_open, app.wb.dock_height);

    // 1.5x scale + motion to match a real Windows desktop session.
    let mut harness = Harness::with(
      Setup::new().size(1100.0, 720.0).scale(1.5).motion(true),
      app,
    );
    // Drive the REAL interaction path: 下一步 ×2, then 跳过 (which installs
    // the remaining step and runs). Regression: the skip handler once looped
    // on a frozen clone's `revealed` and hung the frame forever.
    harness.frame();
    assert!(
      harness
        .find(cpui::accesskit::Role::Button, "下一步")
        .is_some(),
      "pill advance button should be visible"
    );
    for _ in 0..2 {
      harness.click(cpui::accesskit::Role::Button, "下一步");
      harness.frame();
    }
    assert_eq!(
      harness
        .app
        .wb
        .tabs[idx]
        .flow
        .nodes
        .iter()
        .filter(|node| node.is_step())
        .count(),
      2,
      "two demo steps installed via pill clicks"
    );
    assert!(
      harness
        .find(cpui::accesskit::Role::Button, "跳过")
        .is_some(),
      "skip button should be visible"
    );
    harness.click(cpui::accesskit::Role::Button, "跳过");
    assert_eq!(
      harness
        .app
        .wb
        .tabs[idx]
        .flow
        .nodes
        .iter()
        .filter(|node| node.is_step())
        .count(),
      3,
      "skip installed the remaining step"
    );
    assert!(
      harness.app.wb.tabs[idx].run.is_some(),
      "demo run should have started from the skip click"
    );
    // Let the run finish and the grouped log panel render through it,
    // then run the demo a second time to accumulate log groups.
    let mut slowest = std::time::Duration::ZERO;
    for round in 0..2 {
      if round == 1 {
        harness.app.demo_reveal = Some(DemoReveal {
          tab_id: harness.app.wb.tabs[idx].id.clone(),
          revealed: 3,
          stage: DemoRevealStage::Steps,
          run_started: false,
        });
        harness.app.demo_start_run(Locale::Zh, false);
      }
      for frame_index in 0..240 {
        let started = std::time::Instant::now();
        harness.frame();
        let took = started.elapsed();
        if took > slowest {
          slowest = took;
        }
        if took > std::time::Duration::from_millis(500) {
          eprintln!("SLOW frame round={round} index={frame_index}: {took:?}");
        }
      }
    }
    eprintln!("slowest frame: {slowest:?}");
    eprintln!(
      "logs={} groups_done=1 dock_open={}",
      harness.app.wb.tabs[idx].logs.len(),
      harness.app.wb.dock_open
    );
  }
}
