import { useState } from "react";

import { useLanguage } from "@/i18n";
import { QuickActionShell } from "@/modules/dialogs/quick/QuickActionShell";
import { buildQuickCommand } from "@/modules/dialogs/quick/lib/buildQuickCommand";
import { initialDraftFor } from "@/modules/dialogs/quick/lib/initialDraft";
import { useQuickAliasLabels } from "@/modules/dialogs/quick/lib/labels";
import type {
  QuickFormProps,
  SelectColumnsDraft,
} from "@/modules/dialogs/quick/types";
import { ColumnPicker } from "./_shared";

/**
 * Guided `xan select` (design 089): pick the columns to keep. Ranges,
 * exclusions and expressions stay behind "Advanced".
 */
export function SelectColumnsQuickForm({
  request,
  onApply,
  onAdvanced,
  onClose,
}: QuickFormProps) {
  const { t } = useLanguage();
  const labels = useQuickAliasLabels();
  const initial = initialDraftFor(request, "select-columns");
  const [columns, setColumns] = useState<string[]>(initial?.columns ?? []);

  const toggleColumn = (column: string) => {
    setColumns((prev) =>
      prev.includes(column)
        ? prev.filter((c) => c !== column)
        : [...prev, column],
    );
  };

  const draft: SelectColumnsDraft = { kind: "select-columns", columns };
  const result = buildQuickCommand(draft, labels);

  return (
    <QuickActionShell
      title={t.simpleOpSelect}
      anchor={request}
      width={300}
      summary={
        result ? { command: result.type, detail: columns.join(", ") } : undefined
      }
      blocked={!result ? t.selectColumnsMissing : undefined}
      canApply={!!result}
      editing={!!request.stepId}
      onApply={() => result && onApply(result, draft)}
      onAdvanced={() => result && onAdvanced(result)}
      onClose={onClose}
    >
      <ColumnPicker
        label={t.selectColumnsLabel}
        meta={t.quickCountColumns.replace("{count}", String(columns.length))}
        columns={request.headers}
        selected={columns}
        onToggle={toggleColumn}
        searchPlaceholder={t.sortSearchColumns}
        noMatches={t.sortNoMatches}
        height={176}
      />
    </QuickActionShell>
  );
}