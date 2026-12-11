import { useState } from "react";
import { Select } from "@/components/ui/Select";
import { useLanguage } from "@/i18n";
import { QuickActionShell } from "@/modules/dialogs/quick/QuickActionShell";
import { buildQuickCommand } from "@/modules/dialogs/quick/lib/buildQuickCommand";
import { initialDraftFor } from "@/modules/dialogs/quick/lib/initialDraft";
import { useQuickAliasLabels } from "@/modules/dialogs/quick/lib/labels";
import {
  DATE_FORMATS,
  DATE_INPUT_DEFAULT,
  DATE_OUTPUT_DEFAULT,
  dateFormatLabel,
} from "@/utils/dateFormats";
import { quickScope } from "@/modules/dialogs/quick/lib/scope";
import type {
  DateColumnDraft,
  DateDraft,
  QuickFormProps,
} from "@/modules/dialogs/quick/types";
import { ColumnPicker } from "./_shared";

/** Accepts the current draft, the previous shared-format draft and the legacy
 * single-column draft. Older steps must reopen with usable rows. */
function migrateColumns(
  initial:
    | {
        columns?: unknown;
        column?: string;
        inputFormat?: string;
        outputFormat?: string;
      }
    | undefined,
  fallbackColumn: string | undefined,
): DateColumnDraft[] {
  const sharedInput = initial?.inputFormat ?? DATE_INPUT_DEFAULT;
  const sharedOutput = initial?.outputFormat ?? DATE_OUTPUT_DEFAULT;
  const shared = (column: string): DateColumnDraft => ({
    column,
    inputFormat: sharedInput,
    outputFormat: sharedOutput,
  });

  if (Array.isArray(initial?.columns)) {
    return initial.columns
      .map((item) => {
        if (typeof item === "string") return shared(item);
        const row = item as Partial<DateColumnDraft>;
        return {
          column: row.column ?? "",
          inputFormat: row.inputFormat ?? sharedInput,
          outputFormat: row.outputFormat ?? sharedOutput,
        };
      })
      .filter((row) => row.column);
  }
  if (initial?.column) return [shared(initial.column)];
  return fallbackColumn ? [shared(fallbackColumn)] : [];
}

export function DateQuickForm({
  request,
  onApply,
  onAdvanced,
  onClose,
}: QuickFormProps) {
  const { t } = useLanguage();
  const labels = useQuickAliasLabels();
  const initial = initialDraftFor(request, "date") as
    | {
        columns?: unknown;
        column?: string;
        inputFormat?: string;
        outputFormat?: string;
      }
    | undefined;
  const clicked =
    request.col !== undefined ? request.headers[request.col] : undefined;
  const [rows, setRows] = useState<DateColumnDraft[]>(() =>
    migrateColumns(initial, clicked ?? request.headers[0]),
  );

  const toggleColumn = (column: string) => {
    setRows((prev) => {
      if (prev.some((row) => row.column === column)) {
        return prev.filter((row) => row.column !== column);
      }
      const last = prev[prev.length - 1];
      return [
        ...prev,
        {
          column,
          inputFormat: last?.inputFormat ?? DATE_INPUT_DEFAULT,
          outputFormat: last?.outputFormat ?? DATE_OUTPUT_DEFAULT,
        },
      ];
    });
  };

  const updateRow = (column: string, patch: Partial<DateColumnDraft>) => {
    setRows((prev) =>
      prev.map((row) => (row.column === column ? { ...row, ...patch } : row)),
    );
  };

  const draft: DateDraft = { kind: "date", columns: rows };
  const result = buildQuickCommand(draft, labels);
  const detail = rows
    .map(
      (row) =>
        `${row.column} · ${dateFormatLabel(
          row.inputFormat,
        )} → ${dateFormatLabel(row.outputFormat)}`,
    )
    .join("; ");

  return (
    <QuickActionShell
      title={t.dateAction}
      scope={quickScope(request, rows[0]?.column)}
      anchor={request}
      width={420}
      summary={result ? { command: result.type, detail } : undefined}
      blocked={!result ? t.filterColumn : undefined}
      canApply={!!result}
      editing={!!request.stepId}
      onApply={() => result && onApply(result, draft)}
      onAdvanced={() => result && onAdvanced(result)}
      onClose={onClose}
    >
      <ColumnPicker
        label={t.filterColumn}
        meta={`${t.quickSelected} ${rows.length}`}
        columns={request.headers}
        selected={rows.map((row) => row.column)}
        onToggle={toggleColumn}
        searchPlaceholder={t.dateTransformSearchColumn}
        noMatches={t.sortNoMatches}
      />

      {rows.length > 0 && (
        <div className="space-y-2">
          <div className="grid grid-cols-[72px_minmax(0,1fr)_12px_minmax(0,1fr)] items-center gap-2">
            <span />
            <span className="text-[10.5px] text-muted-foreground">
              {t.inputFormat}
            </span>
            <span />
            <span className="text-[10.5px] text-muted-foreground">
              {t.outputFormat}
            </span>
          </div>
          {rows.map((row) => (
            <div
              key={row.column}
              className="grid grid-cols-[72px_minmax(0,1fr)_12px_minmax(0,1fr)] items-center gap-2"
            >
              <span
                className="truncate text-[11.5px] text-foreground"
                title={row.column}
              >
                {row.column}
              </span>
              <Select
                value={row.inputFormat}
                onChange={(value) =>
                  updateRow(row.column, { inputFormat: value })
                }
                options={DATE_FORMATS}
                placeholder={t.dateTransformSearchInputFormat}
                ariaLabel={`${t.inputFormat} · ${row.column}`}
                portal
                height="h-7"
              />
              <span
                className="text-center text-[11px] text-muted-foreground"
                aria-hidden="true"
              >
                →
              </span>
              <Select
                value={row.outputFormat}
                onChange={(value) =>
                  updateRow(row.column, { outputFormat: value })
                }
                options={DATE_FORMATS}
                placeholder={t.dateTransformSearchOutputFormat}
                ariaLabel={`${t.outputFormat} · ${row.column}`}
                portal
                height="h-7"
              />
            </div>
          ))}
        </div>
      )}
    </QuickActionShell>
  );
}