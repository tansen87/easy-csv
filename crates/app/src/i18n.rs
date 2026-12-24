//! Minimal M0 i18n table. The full zh/en dictionary is exported from the legacy
//! React translations during a later milestone; shell strings use the same keys here.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
  System,
  Zh,
  En,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locale {
  Zh,
  En,
}

impl Language {
  pub const OPTIONS: [(Language, &'static str); 3] = [
    (Language::System, "跟随系统 / System"),
    (Language::Zh, "中文"),
    (Language::En, "English"),
  ];

  /// M0 resolve: follow the OS locale when discoverable, otherwise Chinese.
  pub fn resolve(self) -> Locale {
    match self {
      Language::Zh => Locale::Zh,
      Language::En => Locale::En,
      Language::System => {
        let locale = std::env::var("LC_ALL")
          .or_else(|_| std::env::var("LC_MESSAGES"))
          .or_else(|_| std::env::var("LANG"))
          .unwrap_or_default()
          .to_ascii_lowercase();
        if locale.starts_with("en") {
          Locale::En
        } else {
          Locale::Zh
        }
      }
    }
  }
}

pub fn t(locale: Locale, key: &str) -> &'static str {
  match (locale, key) {
    (Locale::Zh, "native_preview") => "原生壳 M1",
    (Locale::En, "native_preview") => "Native M1",
    (Locale::Zh, "open_file") => "打开 CSV",
    (Locale::En, "open_file") => "Open CSV",
    (Locale::Zh, "language") => "语言",
    (Locale::En, "language") => "Language",
    (Locale::Zh, "appearance") => "外观",
    (Locale::En, "appearance") => "Appearance",
    (Locale::Zh, "appearance_system") => "跟随系统",
    (Locale::En, "appearance_system") => "System",
    (Locale::Zh, "appearance_light") => "浅色",
    (Locale::En, "appearance_light") => "Light",
    (Locale::Zh, "appearance_dark") => "深色",
    (Locale::En, "appearance_dark") => "Dark",
    (Locale::Zh, "xan_checking") => "正在检查 xan…",
    (Locale::En, "xan_checking") => "Checking xan…",
    (Locale::Zh, "xan_ready") => "xan 可用",
    (Locale::En, "xan_ready") => "xan ready",
    (Locale::Zh, "xan_missing") => "未找到 xan（请放入插件目录或 PATH）",
    (Locale::En, "xan_missing") => "xan not found (add it to plugins dir or PATH)",
    (Locale::Zh, "empty_title") => "打开一个 CSV 文件开始",
    (Locale::En, "empty_title") => "Open a CSV file to start",
    (Locale::Zh, "empty_body") => {
      "M1 垂直切片：打开 CSV → 添加 filter 步骤 → 执行 xan → 结果表 → 导出 CSV。"
    }
    (Locale::En, "empty_body") => {
      "M1 vertical slice: open CSV → add a filter step → run xan → result table → export CSV."
    }
    (Locale::Zh, "loading") => "正在读取文件…",
    (Locale::En, "loading") => "Reading file…",
    (Locale::Zh, "dialog_unavailable") => "系统文件对话框不可用",
    (Locale::En, "dialog_unavailable") => "System file dialog is unavailable",
    (Locale::Zh, "cancelled") => "已取消选择",
    (Locale::En, "cancelled") => "Selection cancelled",
    (Locale::Zh, "open_failed") => "打开失败",
    (Locale::En, "open_failed") => "Open failed",
    (Locale::Zh, "no_headers") => "（无表头）",
    (Locale::En, "no_headers") => "(no headers)",
    (Locale::Zh, "ready") => "就绪",
    (Locale::En, "ready") => "Ready",
    (Locale::Zh, "rows_cols") => "行",
    (Locale::En, "rows_cols") => "rows",
    (Locale::Zh, "columns") => "列",
    (Locale::En, "columns") => "columns",
    (Locale::Zh, "delimiter") => "分隔符",
    (Locale::En, "delimiter") => "delimiter",
    (Locale::Zh, "source_detected") => "自动检测",
    (Locale::En, "source_detected") => "detected",
    (Locale::Zh, "source_forced") => "已指定",
    (Locale::En, "source_forced") => "forced",
    (Locale::Zh, "source_fallback") => "回退",
    (Locale::En, "source_fallback") => "fallback",
    (Locale::Zh, "settings_loaded") => "已从 config.db 读取配置：默认分隔符",
    (Locale::En, "settings_loaded") => "Loaded config.db; default delimiter",
    (Locale::Zh, "shell_footer") => "原生壳 · 复用 easycsv-core · CPUI 0.4.3",
    (Locale::En, "shell_footer") => "Native shell · easycsv-core · CPUI 0.4.3",
    (Locale::Zh, "steps_title") => "管道步骤",
    (Locale::En, "steps_title") => "Pipeline steps",
    (Locale::Zh, "add_filter") => "添加 Filter 步骤",
    (Locale::En, "add_filter") => "Add filter step",
    (Locale::Zh, "filter_placeholder") => "筛选表达式，例如：amount > 100",
    (Locale::En, "filter_placeholder") => "Filter expression, e.g. amount > 100",
    (Locale::Zh, "remove") => "移除",
    (Locale::En, "remove") => "Remove",
    (Locale::Zh, "steps_empty_hint") => {
      "还没有步骤：点「添加 Filter 步骤」创建一个 xan filter 步骤。"
    }
    (Locale::En, "steps_empty_hint") => {
      "No steps yet: click Add filter step to create an xan filter step."
    }
    (Locale::Zh, "run") => "运行",
    (Locale::En, "run") => "Run",
    (Locale::Zh, "running") => "运行中",
    (Locale::En, "running") => "Running",
    (Locale::Zh, "cancel") => "取消",
    (Locale::En, "cancel") => "Cancel",
    (Locale::Zh, "export_csv") => "导出 CSV",
    (Locale::En, "export_csv") => "Export CSV",
    (Locale::Zh, "view_source") => "源文件预览",
    (Locale::En, "view_source") => "Source preview",
    (Locale::Zh, "view_result") => "运行结果",
    (Locale::En, "view_result") => "Result",
    (Locale::Zh, "filter_expr_required") => "请填写筛选表达式（不能为空或只有空白）",
    (Locale::En, "filter_expr_required") => "Enter a filter expression (not empty or whitespace)",
    (Locale::Zh, "no_file") => "请先打开 CSV 文件",
    (Locale::En, "no_file") => "Open a CSV file first",
    (Locale::Zh, "no_steps") => "请先添加至少一个 Filter 步骤",
    (Locale::En, "no_steps") => "Add at least one filter step first",
    (Locale::Zh, "xan_needed") => "未找到 xan，无法运行筛选",
    (Locale::En, "xan_needed") => "xan not found; cannot run the filter",
    (Locale::Zh, "run_failed") => "运行失败",
    (Locale::En, "run_failed") => "Run failed",
    (Locale::Zh, "run_cancelled") => "已取消运行",
    (Locale::En, "run_cancelled") => "Run cancelled",
    (Locale::Zh, "run_ok") => "运行完成",
    (Locale::En, "run_ok") => "Run finished",
    (Locale::Zh, "result_rows") => "结果行数",
    (Locale::En, "result_rows") => "result rows",
    (Locale::Zh, "result_truncated") => {
      "结果超过 50,000 行，仅显示前 50,000 行（导出仍为完整结果）"
    }
    (Locale::En, "result_truncated") => {
      "Result exceeds 50,000 rows; showing the first 50,000 (export still has all rows)"
    }
    (Locale::Zh, "exporting") => "正在导出…",
    (Locale::En, "exporting") => "Exporting…",
    (Locale::Zh, "export_done") => "已导出 CSV 到",
    (Locale::En, "export_done") => "Exported CSV to",
    (Locale::Zh, "export_failed") => "导出失败",
    (Locale::En, "export_failed") => "Export failed",
    (Locale::Zh, "elapsed") => "耗时",
    (Locale::En, "elapsed") => "elapsed",
    (Locale::Zh, "parse_failed") => "结果解析失败",
    (Locale::En, "parse_failed") => "Could not parse result",
    (Locale::Zh, "flow_input_badge") => "输入",
    (Locale::En, "flow_input_badge") => "IN",
    (Locale::Zh, "flow_hint") => {
      "左键拖节点/平移 · 滚轮缩放 · 右键连线/切割 · 双击适应 · Del / Ctrl+C V Z Y"
    }
    (Locale::En, "flow_hint") => {
      "Drag node/pan · wheel zoom · right-drag connect/cut · dbl-click fit · Del / Ctrl+C V Z Y"
    }
    (Locale::Zh, "flow_notice_cycle") => "会形成循环，无法连接",
    (Locale::En, "flow_notice_cycle") => "That connection would create a cycle",
    (Locale::Zh, "flow_notice_duplicate") => "这两个节点已经连接",
    (Locale::En, "flow_notice_duplicate") => "These nodes are already connected",
    (Locale::Zh, "add_step") => "添加步骤",
    (Locale::En, "add_step") => "Add step",
    (Locale::Zh, "tool_pan") => "平移",
    (Locale::En, "tool_pan") => "Pan",
    (Locale::Zh, "tool_marquee") => "框选",
    (Locale::En, "tool_marquee") => "Marquee",
    (Locale::Zh, "palette_title") => "添加步骤",
    (Locale::En, "palette_title") => "Add step",
    (Locale::Zh, "palette_placeholder") => "搜索命令（目前可用：filter）",
    (Locale::En, "palette_placeholder") => "Search commands (available: filter)",
    (Locale::Zh, "palette_filter_desc") => "筛选 CSV 行（xan filter）",
    (Locale::En, "palette_filter_desc") => "Filter CSV rows (xan filter)",
    (Locale::Zh, "palette_no_match") => "没有匹配的命令",
    (Locale::En, "palette_no_match") => "No matching commands",
    (Locale::Zh, "palette_footnote") => "先接入 filter，其余命令随后迁移",
    (Locale::En, "palette_footnote") => "filter first; more commands next",
    _ => "?",
  }
}
#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_shell_key_exists_in_both_locales() {
    let keys = [
      "native_preview",
      "open_file",
      "language",
      "appearance",
      "xan_checking",
      "xan_ready",
      "xan_missing",
      "empty_title",
      "empty_body",
      "loading",
      "dialog_unavailable",
      "cancelled",
      "open_failed",
      "no_headers",
      "ready",
      "rows_cols",
      "columns",
      "delimiter",
      "source_detected",
      "source_forced",
      "source_fallback",
      "settings_loaded",
      "shell_footer",
      "steps_title",
      "add_filter",
      "filter_placeholder",
      "remove",
      "steps_empty_hint",
      "run",
      "running",
      "cancel",
      "export_csv",
      "view_source",
      "view_result",
      "filter_expr_required",
      "no_file",
      "no_steps",
      "xan_needed",
      "run_failed",
      "run_cancelled",
      "run_ok",
      "result_rows",
      "result_truncated",
      "exporting",
      "export_done",
      "export_failed",
      "elapsed",
      "parse_failed",
      "flow_input_badge",
      "flow_hint",
      "flow_notice_cycle",
      "flow_notice_duplicate",
      "add_step",
      "tool_pan",
      "tool_marquee",
      "palette_title",
      "palette_placeholder",
      "palette_filter_desc",
      "palette_no_match",
      "palette_footnote",
    ];
    for key in keys {
      for locale in [Locale::Zh, Locale::En] {
        assert_ne!(t(locale, key), "?", "missing {key} for {locale:?}");
      }
    }
  }
}
