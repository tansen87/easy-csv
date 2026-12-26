/**
 * Persistence for the "Batch Search" tool dialog: the last successful run
 * plus the file/options that produced it. Stored in localStorage so the dialog
 * can still show the outcome after it is closed.
 */

export const BATCH_SEARCH_HISTORY_KEY = "easy-csv-batch-search-last";

/** Skip persistence when the payload is unexpectedly large (very long values). */
const MAX_BYTES = 4096;

export interface StoredBatchSearchResult {
  inputFile: string;
  outDirInput: string;
  outputDir: string;
  baseName: string;
  samplePaths: string[];
  fileCount: number;
  valueCount: number;
  failed: number;
  elapsedMs?: number;
  finishedAt: string;
  column: string;
  filterType: "text" | "number";
  textOperator: string;
  numberOperator: string;
  valueMode: "manual" | "column";
  manualValues: string;
  extractColumn: string;
  caseInsensitive: boolean;
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((v) => typeof v === "string");
}

function isStoredBatchSearchResult(
  value: unknown,
): value is StoredBatchSearchResult {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.inputFile === "string" &&
    typeof v.outDirInput === "string" &&
    typeof v.outputDir === "string" &&
    typeof v.baseName === "string" &&
    isStringArray(v.samplePaths) &&
    typeof v.fileCount === "number" &&
    typeof v.valueCount === "number" &&
    typeof v.failed === "number" &&
    typeof v.finishedAt === "string" &&
    typeof v.column === "string" &&
    (v.filterType === "text" || v.filterType === "number") &&
    typeof v.textOperator === "string" &&
    typeof v.numberOperator === "string" &&
    (v.valueMode === "manual" || v.valueMode === "column") &&
    typeof v.manualValues === "string" &&
    typeof v.extractColumn === "string" &&
    typeof v.caseInsensitive === "boolean"
  );
}

export function loadLastBatchSearchResult(): StoredBatchSearchResult | null {
  try {
    const raw = localStorage.getItem(BATCH_SEARCH_HISTORY_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    return isStoredBatchSearchResult(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export function saveLastBatchSearchResult(
  result: StoredBatchSearchResult,
): void {
  try {
    const serialized = JSON.stringify(result);
    if (serialized.length > MAX_BYTES) return;
    localStorage.setItem(BATCH_SEARCH_HISTORY_KEY, serialized);
  } catch {
    // Private mode / quota errors degrade to session-only display.
  }
}

export function clearLastBatchSearchResult(): void {
  try {
    localStorage.removeItem(BATCH_SEARCH_HISTORY_KEY);
  } catch {
    // ignore
  }
}