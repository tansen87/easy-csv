/**
 * "Last conversion" record for the unified format conversion tool (design 093),
 * following the `easy-csv-*-last` pattern of the other one-shot file tools.
 */
export const CONVERT_HISTORY_KEY = "easy-csv-convert-last";

/** Cap stored output paths so a huge batch cannot fill localStorage. */
export const MAX_STORED_OUTPUT_PATHS = 100;

export interface StoredConvertResult {
  targetFormat: string;
  /** Empty string = outputs were written next to their source files. */
  outDirInput: string;
  success: number;
  failed: number;
  skipped: number;
  cancelled: boolean;
  total: number;
  elapsedMs?: number;
  finishedAt: string;
  outputPaths: string[];
}

export function loadLastConvertResult(): StoredConvertResult | null {
  try {
    const raw = window.localStorage.getItem(CONVERT_HISTORY_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") return null;
    const record = parsed as Record<string, unknown>;
    if (
      typeof record.targetFormat !== "string" ||
      typeof record.finishedAt !== "string"
    ) {
      return null;
    }
    const number = (value: unknown) =>
      typeof value === "number" && Number.isFinite(value) ? value : 0;
    return {
      targetFormat: record.targetFormat,
      outDirInput:
        typeof record.outDirInput === "string" ? record.outDirInput : "",
      success: number(record.success),
      failed: number(record.failed),
      skipped: number(record.skipped),
      cancelled: record.cancelled === true,
      total: number(record.total),
      elapsedMs:
        typeof record.elapsedMs === "number" && Number.isFinite(record.elapsedMs)
          ? record.elapsedMs
          : undefined,
      finishedAt: record.finishedAt,
      outputPaths: Array.isArray(record.outputPaths)
        ? record.outputPaths.filter(
            (path): path is string => typeof path === "string",
          )
        : [],
    };
  } catch {
    return null;
  }
}

export function saveLastConvertResult(result: StoredConvertResult): void {
  try {
    const capped: StoredConvertResult = {
      ...result,
      outputPaths: result.outputPaths.slice(0, MAX_STORED_OUTPUT_PATHS),
    };
    window.localStorage.setItem(CONVERT_HISTORY_KEY, JSON.stringify(capped));
  } catch {
    // Quota or blocked storage: the result is still shown in the dialog.
  }
}

export function clearLastConvertResult(): void {
  try {
    window.localStorage.removeItem(CONVERT_HISTORY_KEY);
  } catch {
    // Storage unavailable or throws — nothing to clear.
  }
}