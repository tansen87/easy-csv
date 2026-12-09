export type SimpleExportFormat = "csv" | "xlsx";

export interface SimpleExportRequest {
  /** Last executable step whose prefix is run and written. */
  stepId: string;
  format: SimpleExportFormat;
  /** Delimiter used for CSV output and for the temporary CSV behind xlsx. */
  delimiter: string;
  /** Target file path typed by the user; no system save dialog is opened. */
  path: string;
}