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
    (Locale::Zh, "native_preview") => "原生壳 M0",
    (Locale::En, "native_preview") => "Native M0",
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
    (Locale::Zh, "empty_body") => "M0 垂直切片：文件对话框 → 直接调用 easycsv-core 读取前 50 行 → 预览表格。",
    (Locale::En, "empty_body") => {
      "M0 vertical slice: file dialog → easycsv-core reads the first 50 rows → preview table."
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
    ];
    for key in keys {
      for locale in [Locale::Zh, Locale::En] {
        assert_ne!(t(locale, key), "?", "missing {key} for {locale:?}");
      }
    }
  }
}
