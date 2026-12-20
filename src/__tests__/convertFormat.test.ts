import { describe, it, expect, beforeEach } from "vitest";
import { enDialog } from "@/i18n/translations/en/dialog";
import type { Translations } from "@/i18n/translations/types";
import {
  TARGET_FORMATS,
  formatLabel,
  isTargetFormat,
  targetExtension,
} from "@/utils/convertFormats";
import {
  CONVERT_HISTORY_KEY,
  MAX_STORED_OUTPUT_PATHS,
  clearLastConvertResult,
  loadLastConvertResult,
  saveLastConvertResult,
  type StoredConvertResult,
} from "@/utils/convertHistory";

const t = enDialog as unknown as Translations;

beforeEach(() => {
  window.localStorage.clear();
});

describe("convert formats catalogue (design 093)", () => {
  it("offers every target format in the main list, including latex / npy / txt", () => {
    expect(TARGET_FORMATS.map((format) => format.id)).toEqual([
      "xlsx",
      "csv",
      "json",
      "jsonl",
      "md",
      "html",
      "txt",
      "latex",
      "npy",
    ]);
    expect(TARGET_FORMATS.map((format) => format.ext)).toEqual([
      ".xlsx",
      ".csv",
      ".json",
      ".jsonl",
      ".md",
      ".html",
      ".txt",
      ".tex",
      ".npy",
    ]);
  });

  it("maps formats to their output extension", () => {
    expect(targetExtension("latex")).toBe("tex");
    expect(targetExtension("xlsx")).toBe("xlsx");
  });

  it("validates and labels formats", () => {
    expect(isTargetFormat("csv")).toBe(true);
    expect(isTargetFormat("pdf")).toBe(false);
    expect(formatLabel("xlsx", t)).toBe("Excel");
    expect(formatLabel("latex", t)).toBe("LaTeX");
    expect(formatLabel("ndjson", t)).toBe("NDJSON");
    expect(formatLabel("custom", t)).toBe("CUSTOM");
  });
});

describe("convert history (easy-csv-convert-last)", () => {
  const record: StoredConvertResult = {
    targetFormat: "csv",
    outDirInput: "",
    success: 2,
    failed: 1,
    skipped: 0,
    cancelled: false,
    total: 3,
    elapsedMs: 120,
    finishedAt: "2026-12-20T08:00:00.000Z",
    outputPaths: ["/data/a.csv", "/data/b.csv"],
  };

  it("round-trips a saved record", () => {
    saveLastConvertResult(record);
    expect(loadLastConvertResult()).toEqual(record);
  });

  it("returns null for missing or malformed records", () => {
    expect(loadLastConvertResult()).toBeNull();
    window.localStorage.setItem(CONVERT_HISTORY_KEY, "{broken");
    expect(loadLastConvertResult()).toBeNull();
    window.localStorage.setItem(
      CONVERT_HISTORY_KEY,
      JSON.stringify({ targetFormat: 1 }),
    );
    expect(loadLastConvertResult()).toBeNull();
  });

  it("drops bad fields and caps stored output paths", () => {
    const many = Array.from(
      { length: MAX_STORED_OUTPUT_PATHS + 20 },
      (_, index) => `/data/out-${index}.csv`,
    );
    saveLastConvertResult({ ...record, outputPaths: many });
    expect(loadLastConvertResult()?.outputPaths).toHaveLength(
      MAX_STORED_OUTPUT_PATHS,
    );

    window.localStorage.setItem(
      CONVERT_HISTORY_KEY,
      JSON.stringify({
        targetFormat: "json",
        finishedAt: "2026-12-20T08:00:00.000Z",
        success: "oops",
        outputPaths: ["/ok.json", 42],
      }),
    );
    const loaded = loadLastConvertResult()!;
    expect(loaded.success).toBe(0);
    expect(loaded.failed).toBe(0);
    expect(loaded.cancelled).toBe(false);
    expect(loaded.outputPaths).toEqual(["/ok.json"]);
  });

  it("clears the stored record", () => {
    saveLastConvertResult(record);
    clearLastConvertResult();
    expect(window.localStorage.getItem(CONVERT_HISTORY_KEY)).toBeNull();
  });
});