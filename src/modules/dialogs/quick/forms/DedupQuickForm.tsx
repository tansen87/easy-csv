import { useState } from "react";

import { Select } from "@/components/ui/Select";
import { useLanguage } from "@/i18n";
import { QuickActionShell } from "@/modules/dialogs/quick/QuickActionShell";
import { buildQuickCommand } from "@/modules/dialogs/quick/lib/buildQuickCommand";
import { initialDraftFor } from "@/modules/dialogs/quick/lib/initialDraft";
import { useQuickAliasLabels } from "@/modules/dialogs/quick/lib/labels";
import type {
  DedupDraft,
  DedupKeep,
  QuickFormProps,
} from "@/modules/dialogs/quick/types";
import { CheckRow, ColumnPicker, Field } from "./_shared";

/**
 * Guided `xan dedup` (design 089): the identity columns, which row of each
 * identity survives, and the on-disk index. Everything else the command can do
 * (sorted input, expressions, flag column) stays behind "Advanced".
 */
export function DedupQuickForm({
  request,
  onApply,
  onAdvanced,
  onClose,
}: QuickFormProps) {
  const { t } = useLanguage();
  const labels = useQuickAliasLabels();
  const initial = initialDraftFor(request, "dedup");
  // The column header menu ("按此列去重") preselects the clicked column; the
  // add-step menu opens the same form over every column.
  const clicked =
    request.kind === "dedup-column" && request.col !== undefined
      ? request.headers[request.col]
      : undefined;
  const [columns, setColumns] = useState<string[]>(
    initial?.columns ?? (clicked ? [clicked] : []),
  );
  const [keep, setKeep] = useState<DedupKeep>(initial?.keep ?? "first");
  const [external, setExternal] = useState(initial?.external ?? false);

  const toggleColumn = (column: string) => {
    setColumns((prev) =>
      prev.includes(column)
        ? prev.filter((c) => c !== column)
        : [...prev, column],
    );
  };

  const draft: DedupDraft = {
    kind: "dedup",
    columns,
    keep,
    // `--external` cannot be combined with keep-last / keep-duplicates.
    external: keep === "first" && external,
  };
  const result = buildQuickCommand(draft, labels);

  const keepOptions: { label: string; value: DedupKeep }[] = [
    { label: t.dedupKeepFirst, value: "first" },
    { label: t.dedupKeepLast, value: "last" },
    { label: t.dedupKeepDuplicates, value: "duplicates" },
  ];
  const keepLabel = keepOptions.find((o) => o.value === keep)?.label ?? "";
  const detail = [
    columns.length ? columns.join(", ") : t.dedupAllColumns,
    keepLabel,
    draft.external ? t.dedupExternal : "",
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <QuickActionShell
      title={t.dedupAction}
      anchor={request}
      width={300}
      summary={result ? { command: result.type, detail } : undefined}
      canApply={!!result}
      editing={!!request.stepId}
      onApply={() => result && onApply(result, draft)}
      onAdvanced={() => result && onAdvanced(result)}
      onClose={onClose}
    >
      <ColumnPicker
        label={t.dedupColumns}
        meta={
          columns.length
            ? t.quickCountColumns.replace("{count}", String(columns.length))
            : t.dedupAllColumns
        }
        columns={request.headers}
        selected={columns}
        onToggle={toggleColumn}
        searchPlaceholder={t.sortSearchColumns}
        noMatches={t.sortNoMatches}
        height={128}
      />

      <Field label={t.dedupKeep}>
        <Select
          value={keep}
          onChange={(value) => setKeep(value as DedupKeep)}
          options={keepOptions}
          ariaLabel={t.dedupKeep}
          portal
          height="h-7"
        />
      </Field>

      {keep === "first" && (
        <div className="flex flex-col gap-1">
          <CheckRow
            checked={external}
            onChange={setExternal}
            label={t.dedupExternal}
          />
          <p className="pl-5 text-[10px] leading-3.5 text-muted-foreground/70">
            {t.dedupExternalHint}
          </p>
        </div>
      )}
    </QuickActionShell>
  );
}