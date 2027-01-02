import type { SimpleExportFormat } from "@/types/xan";

export type { SimpleExportFormat };

export interface SimpleExportRequest {
  /** Last executable step whose prefix is run and written. */
  stepId: string;
  format: SimpleExportFormat;
  /** Delimiter used for CSV output and for the temporary CSV behind xlsx. */
  delimiter: string;
  /** Auto-generated target path beside the source file; no system save dialog. */
  path: string;
}

/** Local time stamp as `20261209093123`. */
export function exportStamp(now: Date = new Date()): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return [
    now.getFullYear(),
    pad(now.getMonth() + 1),
    pad(now.getDate()),
    pad(now.getHours()),
    pad(now.getMinutes()),
    pad(now.getSeconds()),
  ].join("");
}

/**
 * `<source dir><source name>_easycsv_<stamp>.<ext>` — the export never leaves
 * the source file's folder, so the result sits next to its input.
 */
export function buildExportPath(
  inputFile: string | undefined,
  fileName: string,
  format: SimpleExportFormat,
  now: Date = new Date(),
): string {
  const source = inputFile || "";
  const separator = Math.max(
    source.lastIndexOf("/"),
    source.lastIndexOf("\\"),
  );
  const directory = separator >= 0 ? source.slice(0, separator + 1) : "";
  const base = (fileName || "result").replace(/\.[^./\\]+$/, "") || "result";
  const extension = format === "xlsx" ? "xlsx" : "csv";
  return `${directory}${base}_easycsv_${exportStamp(now)}.${extension}`;
}
