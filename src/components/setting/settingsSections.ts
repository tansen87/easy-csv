import type { Translations } from "@/i18n/translations/types";

/**
 * The settings directory: groups and rows defined **once**, then rendered by
 * both the sidebar (`SettingsNav`) and the content pane (`SettingsTabContent`).
 * Two contracts hang off this file:
 *
 * 1. every row id appears exactly once here and is used verbatim as the row's
 *    `data-settings-row` / anchor id - no second list to drift;
 * 2. the group list is the single source for both the nav entries and the
 *    content pages. Both are asserted in `SettingsDialog.test.tsx`.
 *
 * Order: General, Data, Runs & logs, Shortcuts, Plugins, AI, About. About
 * merges Updates and Maintenance; destructive actions live in its Maintenance
 * subsection at the bottom. Plugins precede AI because xan must be installed
 * before anything runs while AI is optional.
 */

export type SettingsTextKey = keyof Translations;

/** What the row's third column holds. Also picks the whole-row click action. */
export type SettingsControl =
  | "delimiter"
  | "checkbox"
  | "number"
  | "language"
  | "theme"
  | "canvasTone"
  | "accent"
  | "hue"
  | "action"
  | "disclosure"
  | "provider"
  | "model"
  | "apiKey"
  | "updateSource"
  | "exportFormat"
  | "exportDelimiter"
  | "historyLimit"
  | "danger";

export interface SettingsRowDef {
  id: string;
  titleKey: SettingsTextKey;
  descKey?: SettingsTextKey;
  /**
   * Extra search aliases. Deliberately **data, not i18n**: a Chinese user
   * looking for the tray should be able to type `tray`, and an English user
   * should be able to type `托盘`.
   */
  keywords?: string[];
  control: SettingsControl;
  /**
   * Destructive rows never delegate a whole-row click (design 030 §4.2) -
   * clicking a description must not delete data.
   */
  dangerous?: true;
}

export interface SettingsSubgroupDef {
  id: string;
  nameKey: SettingsTextKey;
  /** Aliases for the subgroup name (cross-language search, synonyms). */
  keywords?: string[];
  rows: SettingsRowDef[];
}

export interface SettingsGroupDef {
  id: string;
  nameKey: SettingsTextKey;
  /** Aliases for the group name itself (lets a category name be searched). */
  groupKeywords?: string[];
  rows: SettingsRowDef[];
  /**
   * Optional sub-sections rendered as their own heading + card. `rows` stays
   * the flat list of every row in the group, in render order.
   */
  subgroups?: SettingsSubgroupDef[];
  /** The group's content is an embedded panel instead of rows. */
  summary?: "plugins" | "shortcuts";
}

const UPDATE_ROWS: SettingsRowDef[] = [
  {
    id: "update-source",
    titleKey: "settingsUpdateSource",
    descKey: "settingsUpdateSourceDesc",
    control: "updateSource",
    keywords: [
      "update",
      "source",
      "channel",
      "mirror",
      "github",
      "gitee",
      "plugin",
      "plugins",
      "更新源",
      "更新渠道",
      "镜像",
      "下载源",
      "插件",
      "插件源",
    ],
  },
  {
    id: "auto-check-update",
    // Names what happens on its own, not the menu command.
    titleKey: "settingsAutoCheckUpdate",
    descKey: "settingsAutoCheckUpdateDesc",
    control: "checkbox",
    keywords: ["update", "upgrade", "version", "release", "更新", "升级", "版本"],
  },
];

const MAINTENANCE_ROWS: SettingsRowDef[] = [
  {
    id: "onboarding-reset",
    titleKey: "onboardingReset",
    descKey: "onboardingResetDesc",
    control: "action",
    keywords: [
      "onboarding",
      "guide",
      "tour",
      "welcome",
      "引导",
      "新手",
      "教程",
    ],
  },
  {
    id: "clear-execution-history",
    titleKey: "clearExecutionHistory",
    descKey: "clearExecutionHistoryDesc",
    control: "danger",
    dangerous: true,
    keywords: ["history", "clear", "delete", "历史", "清除", "删除", "记录"],
  },
  // One row per AI data action, so each is searchable (design 030 §0.5).
  {
    id: "ai-clear-conversations",
    titleKey: "aiClearConversations",
    descKey: "aiClearConversationsDesc",
    control: "danger",
    dangerous: true,
    keywords: ["conversation", "chat", "history", "对话", "聊天", "清除", "删除"],
  },
  {
    id: "ai-clear-feedback",
    titleKey: "aiClearFeedback",
    descKey: "aiClearFeedbackDesc",
    control: "danger",
    dangerous: true,
    keywords: ["feedback", "rating", "反馈", "评价", "清除", "删除"],
  },
  {
    id: "ai-clear-corrections",
    titleKey: "aiClearCorrections",
    descKey: "aiClearCorrectionsDesc",
    control: "danger",
    dangerous: true,
    keywords: ["correction", "rule", "纠正", "规则", "清除", "删除"],
  },
];

export const SETTINGS_GROUPS: SettingsGroupDef[] = [
  {
    id: "general",
    nameKey: "general",
    rows: [
      {
        id: "language",
        titleKey: "language",
        descKey: "settingsLanguageDesc",
        control: "language",
        keywords: [
          "language",
          "locale",
          "chinese",
          "english",
          "语言",
          "中文",
          "英文",
        ],
      },
      {
        id: "theme",
        titleKey: "theme",
        descKey: "settingsThemeDesc",
        control: "theme",
        keywords: [
          "theme",
          "dark",
          "light",
          "appearance",
          "color",
          "colour",
          "主题",
          "暗色",
          "深色",
          "浅色",
          "配色",
        ],
      },
      {
        id: "canvas-tone",
        titleKey: "settingsCanvasTone",
        descKey: "settingsCanvasToneDesc",
        control: "canvasTone",
        keywords: [
          "canvas",
          "desk",
          "background",
          "canvas colour",
          "canvas color",
          "画布",
          "背景",
          "底色",
          "暖纸",
          "中性",
          "冷灰",
          "纯白",
        ],
      },
      {
        id: "accent",
        titleKey: "settingsAccent",
        descKey: "settingsAccentDesc",
        control: "accent",
        keywords: [
          "accent",
          "brand",
          "ink",
          "teal",
          "clay",
          "graphite",
          "rose",
          "violet",
          "pink",
          "purple",
          "olive",
          "indigo",
          "主题色",
          "强调色",
          "品牌色",
          "墨蓝",
          "青碧",
          "赭石",
          "石墨",
          "胭脂",
          "青莲",
          "橄榄",
          "靛青",
          "粉色",
          "紫色",
        ],
      },
      {
        id: "hue",
        titleKey: "settingsHue",
        descKey: "settingsHueDesc",
        control: "hue",
        keywords: ["hue", "色相", "色温", "hue slider", "调色"],
      },
      {
        id: "surface-tint",
        titleKey: "settingsSurfaceTint",
        descKey: "settingsSurfaceTintDesc",
        control: "checkbox",
        keywords: [
          "tint",
          "surface",
          "tinted",
          "微染色",
          "表面",
          "染色",
          "画布",
          "卡片",
        ],
      },
      {
        id: "fit-view",
        titleKey: "doubleClickFitView",
        descKey: "doubleClickFitViewDesc",
        control: "checkbox",
        keywords: [
          "fit",
          "zoom",
          "canvas",
          "double click",
          "视图",
          "缩放",
          "双击",
          "画布",
        ],
      },
      {
        id: "notification",
        titleKey: "systemNotification",
        descKey: "systemNotificationDesc",
        control: "checkbox",
        keywords: ["notification", "notify", "alert", "通知", "提醒"],
      },
      {
        id: "tray",
        titleKey: "minimizeToTray",
        descKey: "minimizeToTrayDesc",
        control: "checkbox",
        keywords: [
          "tray",
          "minimize",
          "background",
          "close",
          "托盘",
          "最小化",
          "后台",
        ],
      },
      {
        id: "restore-session",
        titleKey: "settingsRestoreSession",
        descKey: "settingsRestoreSessionDesc",
        control: "checkbox",
        keywords: [
          "restore",
          "session",
          "startup",
          "tabs",
          "recover",
          "恢复",
          "会话",
          "启动",
          "标签页",
        ],
      },
    ],
  },
  {
    id: "data",
    nameKey: "settingsGroupData",
    rows: [
      {
        id: "delimiter",
        titleKey: "csvDelimiter",
        descKey: "delimiterDesc",
        control: "delimiter",
        keywords: [
          "delimiter",
          "separator",
          "tab",
          "分隔符",
          "逗号",
          "分号",
          "制表符",
        ],
      },
      {
        id: "no-headers",
        titleKey: "noHeaders",
        descKey: "noHeadersDesc",
        control: "checkbox",
        keywords: ["header", "headers", "column names", "表头", "首行", "列名"],
      },
      {
        id: "export-format",
        titleKey: "settingsExportFormat",
        descKey: "settingsExportFormatDesc",
        control: "exportFormat",
        keywords: [
          "export",
          "format",
          "csv",
          "excel",
          "xlsx",
          "导出",
          "格式",
          "文件类型",
        ],
      },
      {
        id: "export-delimiter",
        titleKey: "settingsExportDelimiter",
        descKey: "settingsExportDelimiterDesc",
        control: "exportDelimiter",
        keywords: [
          "export",
          "delimiter",
          "separator",
          "csv",
          "导出",
          "分隔符",
          "逗号",
          "分号",
          "制表符",
        ],
      },
    ],
  },
  {
    id: "run-logs",
    nameKey: "settingsGroupRunLogs",
    rows: [
      {
        id: "max-concurrent",
        titleKey: "maxConcurrentRuns",
        descKey: "maxConcurrentRunsDesc",
        control: "number",
        keywords: [
          "concurrency",
          "parallel",
          "tabs",
          "queue",
          "并行",
          "标签页",
          "排队",
        ],
      },
      {
        id: "execution-history-limit",
        titleKey: "settingsExecutionHistoryLimit",
        descKey: "settingsExecutionHistoryLimitDesc",
        control: "historyLimit",
        keywords: [
          "history",
          "execution",
          "limit",
          "retention",
          "keep",
          "执行历史",
          "历史",
          "保留",
          "条数",
          "记录",
        ],
      },
      {
        id: "auto-open-logs",
        titleKey: "autoShowLogPanel",
        descKey: "autoShowLogPanelDesc",
        control: "checkbox",
        keywords: ["drawer", "panel", "抽屉"],
      },
      {
        id: "log-retention",
        titleKey: "logRetentionDays",
        descKey: "logRetentionDaysDesc",
        control: "number",
        keywords: ["logs", "prune", "jsonl", "清理"],
      },
      {
        id: "open-logs-dir",
        titleKey: "logOpenDirAction",
        descKey: "logOpenDirDesc",
        control: "action",
        keywords: [
          "log",
          "folder",
          "directory",
          "open",
          "reveal",
          "日志",
          "目录",
          "文件夹",
        ],
      },
    ],
  },
  {
    // Design 083: bindings are edited as keycaps, so the group renders its own
    // panel; the keyword list keeps it findable from the search field.
    id: "shortcuts",
    nameKey: "settingsGroupShortcuts",
    groupKeywords: [
      "shortcut",
      "shortcuts",
      "keybinding",
      "hotkey",
      "keys",
      "keyboard",
      "快捷键",
      "键位",
      "按键",
      "热键",
      "绑定",
    ],
    rows: [],
    summary: "shortcuts",
  },
  {
    id: "plugins",
    nameKey: "plugins",
    groupKeywords: ["plugin", "plugins", "xan", "extension", "插件", "扩展"],
    // No rows: the heading itself is the plugin line.
    rows: [],
    summary: "plugins",
  },
  {
    id: "ai",
    nameKey: "ai",
    rows: [
      {
        id: "ai-provider",
        titleKey: "aiProvider",
        descKey: "aiProviderDesc",
        control: "provider",
        keywords: [
          "provider",
          "api",
          "deepseek",
          "qwen",
          "glm",
          "服务商",
          "提供商",
        ],
      },
      {
        id: "ai-model",
        titleKey: "aiModel",
        descKey: "aiModelDesc",
        control: "model",
        keywords: ["model", "llm", "模型"],
      },
      {
        id: "ai-custom-provider",
        titleKey: "aiCustomProviderSettings",
        descKey: "aiCustomProviderSettingsDesc",
        control: "disclosure",
        keywords: ["custom", "base url", "endpoint", "自定义", "接口", "地址"],
      },
      {
        id: "ai-api-key",
        titleKey: "aiApiKey",
        descKey: "aiApiKeyDesc",
        control: "apiKey",
        keywords: [
          "api key",
          "token",
          "sk",
          "secret",
          "credential",
          "密钥",
          "凭据",
          "令牌",
        ],
      },
    ],
  },
  {
    // Updates and maintenance are the two halves of "About": the page opens
    // with the app's identity, then what can update it, then what it can wipe.
    id: "about",
    nameKey: "settingsGroupAbout",
    groupKeywords: [
      "about",
      "app",
      "application",
      "version",
      "info",
      "关于",
      "软件",
      "应用",
      "版本",
      "版本信息",
    ],
    rows: [...UPDATE_ROWS, ...MAINTENANCE_ROWS],
    subgroups: [
      {
        id: "update",
        nameKey: "settingsGroupUpdate",
        keywords: ["update", "updates", "upgrade", "更新", "升级"],
        rows: UPDATE_ROWS,
      },
      {
        id: "maintenance",
        nameKey: "settingsGroupMaintenance",
        keywords: ["maintenance", "维护"],
        rows: MAINTENANCE_ROWS,
      },
    ],
  },
];

/** Anchor id of a group's heading, in both the nav and the content list. */
export const SECTION_ID_PREFIX = "settings-section-";

export const sectionElementId = (groupId: string) =>
  `${SECTION_ID_PREFIX}${groupId}`;

export const rowElementId = (rowId: string) => `settings-row-${rowId}`;

/** Group ids in render order. */
export const SETTINGS_GROUP_IDS = SETTINGS_GROUPS.map((group) => group.id);

export interface SettingsRowModel extends SettingsRowDef {
  title: string;
  description?: string;
}

export interface SettingsSubgroupModel {
  id: string;
  name: string;
  keywords?: string[];
  rows: SettingsRowModel[];
}

export interface SettingsGroupModel {
  id: string;
  name: string;
  groupKeywords?: string[];
  rows: SettingsRowModel[];
  subgroups?: SettingsSubgroupModel[];
  summary?: "plugins" | "shortcuts";
}

/** Resolve i18n keys once, so search / render work on plain strings. */
export function buildSettingsModel(t: Translations): SettingsGroupModel[] {
  const resolveRow = (row: SettingsRowDef): SettingsRowModel => ({
    ...row,
    title: t[row.titleKey],
    description: row.descKey ? t[row.descKey] : undefined,
  });
  return SETTINGS_GROUPS.map((group) => ({
    id: group.id,
    name: t[group.nameKey],
    groupKeywords: group.groupKeywords,
    summary: group.summary,
    rows: group.rows.map(resolveRow),
    subgroups: group.subgroups?.map((subgroup) => ({
      id: subgroup.id,
      name: t[subgroup.nameKey],
      keywords: subgroup.keywords,
      rows: subgroup.rows.map(resolveRow),
    })),
  }));
}