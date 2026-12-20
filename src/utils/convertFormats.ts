import type { Translations } from "@/i18n/translations/types";

/**
 * Format catalogue for the unified conversion tool (design 093).
 * Mirrors the `TARGET_FORMATS` / `infer_format` maps in `src-tauri/src/convert.rs`.
 */
export type TargetFormat =
  | "xlsx"
  | "csv"
  | "json"
  | "jsonl"
  | "md"
  | "html"
  | "txt"
  | "latex"
  | "npy";

export interface TargetFormatOption {
  id: TargetFormat;
  /** i18n key of the display name. */
  labelKey: keyof Translations;
  /** Extension shown under the name (with the leading dot). */
  ext: string;
}

/** Main list, in display order — latex / npy / txt are first-class per design 093. */
export const TARGET_FORMATS: TargetFormatOption[] = [
  { id: "xlsx", labelKey: "convertFmtXlsx", ext: ".xlsx" },
  { id: "csv", labelKey: "convertFmtCsv", ext: ".csv" },
  { id: "json", labelKey: "convertFmtJson", ext: ".json" },
  { id: "jsonl", labelKey: "convertFmtJsonl", ext: ".jsonl" },
  { id: "md", labelKey: "convertFmtMd", ext: ".md" },
  { id: "html", labelKey: "convertFmtHtml", ext: ".html" },
  { id: "txt", labelKey: "convertFmtTxt", ext: ".txt" },
  { id: "latex", labelKey: "convertFmtLatex", ext: ".tex" },
  { id: "npy", labelKey: "convertFmtNpy", ext: ".npy" },
];

const FORMAT_LABEL_KEYS: Record<string, keyof Translations> = {
  xlsx: "convertFmtXlsx",
  xls: "convertFmtXls",
  xlsb: "convertFmtXlsb",
  ods: "convertFmtOds",
  csv: "convertFmtCsv",
  json: "convertFmtJson",
  jsonl: "convertFmtJsonl",
  ndjson: "convertFmtNdjson",
  md: "convertFmtMd",
  html: "convertFmtHtml",
  txt: "convertFmtTxt",
  latex: "convertFmtLatex",
  npy: "convertFmtNpy",
  toml: "convertFmtToml",
  tar: "convertFmtTar",
  raw: "convertFmtRaw",
};

/** Localized display name of a xan format id; unknown ids fall back to uppercase. */
export function formatLabel(format: string, t: Translations): string {
  const key = FORMAT_LABEL_KEYS[format];
  return key ? t[key] : format.toUpperCase();
}

/** File extension written for a target format (matches the backend). */
export function targetExtension(format: string): string {
  switch (format) {
    case "latex":
      return "tex";
    case "md":
      return "md";
    default:
      return format;
  }
}

export function isTargetFormat(value: string): value is TargetFormat {
  return TARGET_FORMATS.some((format) => format.id === value);
}