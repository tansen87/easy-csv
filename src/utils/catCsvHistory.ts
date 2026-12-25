/**
 * Persistence for the "Concatenate CSV" dialog: the last successful run plus
 * the sources/options that produced it. Stored in localStorage so the dialog
 * can still show the outcome after it is closed — or after the app restarts.
 */

export const CAT_CSV_HISTORY_KEY = "easy-csv-cat-csv-last";

/** Skip persistence when the payload is unexpectedly large (very long paths). */
const MAX_BYTES = 2048;

export interface StoredCatCsvResult {
  outputPath: string;
  fileCount: number;
  elapsedMs?: number;
  /** ISO 8601 timestamp of when the run finished. */
  finishedAt: string;
  /** Options that produced this result (used to pre-fill the dialog). */
  sources: string[];
  excluded: string[];
  recursive: boolean;
  union: boolean;
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((v) => typeof v === "string");
}

function isStoredCatCsvResult(value: unknown): value is StoredCatCsvResult {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.outputPath === "string" &&
    typeof v.fileCount === "number" &&
    typeof v.finishedAt === "string" &&
    isStringArray(v.sources) &&
    isStringArray(v.excluded) &&
    typeof v.recursive === "boolean" &&
    typeof v.union === "boolean"
  );
}

export function loadLastCatCsvResult(): StoredCatCsvResult | null {
  try {
    const raw = localStorage.getItem(CAT_CSV_HISTORY_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    return isStoredCatCsvResult(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export function saveLastCatCsvResult(result: StoredCatCsvResult): void {
  try {
    const serialized = JSON.stringify(result);
    if (serialized.length > MAX_BYTES) return;
    localStorage.setItem(CAT_CSV_HISTORY_KEY, serialized);
  } catch {
    // Private mode / quota errors degrade to session-only display.
  }
}

export function clearLastCatCsvResult(): void {
  try {
    localStorage.removeItem(CAT_CSV_HISTORY_KEY);
  } catch {
    // ignore
  }
}