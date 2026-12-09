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
  DATE_OUTPUT_COLUMN_DEFAULT,
  DATE_OUTPUT_DEFAULT,
} from "@/modules/dialogs/quick/lib/dateFormats";
import { quickScope } from "@/modules/dialogs/quick/lib/scope";
import type { DateDraft, QuickFormProps } from "@/modules/dialogs/quick/types";
import { Field, QuickInput } from "./_shared";

export function DateQuickForm({
  request,
  onApply,
  onAdvanced,
  onClose,
}: QuickFormProps) {
  const { t } = useLanguage();
  const labels = useQuickAliasLabels();
  const initial = initialDraftFor(request, "date");
  const [column, setColumn] = useState(
    initial?.column ??
      (request.col !== undefined
        ? request.headers[request.col] || ""
        : request.headers[0] || ""),
  );
  const [inputFormat, setInputFormat] = useState(
    initial?.inputFormat ?? DATE_INPUT_DEFAULT,
  );
  const [outputFormat, setOutputFormat] = useState(
    initial?.outputFormat ?? DATE_OUTPUT_DEFAULT,
  );
  const [outputColumn, setOutputColumn] = useState(
    initial?.outputColumn ?? DATE_OUTPUT_COLUMN_DEFAULT,
  );

  const draft: DateDraft = {
    kind: "date",
    column,
    inputFormat,
    outputFormat,
    outputColumn,
  };
  const result = buildQuickCommand(draft, labels);

  return (
    <QuickActionShell
      title={t.dateAction}
      scope={quickScope(request, column)}
      anchor={request}
      width={288}
      summary={
        result
          ? { command: result.type, detail: `${column} → ${outputFormat}` }
          : undefined
      }
      blocked={!result ? t.filterColumn : undefined}
      canApply={!!result}
      editing={!!request.stepId}
      onApply={() => result && onApply(result, draft)}
      onAdvanced={() => result && onAdvanced(result)}
      onClose={onClose}
    >
      <Field label={t.filterColumn}>
        <Select
          value={column}
          onChange={setColumn}
          options={request.headers.map((h) => ({ label: h, value: h }))}
          placeholder={t.dateTransformSearchColumn}
          ariaLabel={t.filterColumn}
          portal
          height="h-7"
        />
      </Field>

      <Field label={t.inputFormat}>
        <Select
          value={inputFormat}
          onChange={setInputFormat}
          options={DATE_FORMATS}
          placeholder={t.dateTransformSearchInputFormat}
          ariaLabel={t.inputFormat}
          portal
          height="h-7"
        />
      </Field>

      <Field label={t.outputFormat}>
        <Select
          value={outputFormat}
          onChange={setOutputFormat}
          options={DATE_FORMATS}
          placeholder={t.dateTransformSearchOutputFormat}
          ariaLabel={t.outputFormat}
          portal
          height="h-7"
        />
      </Field>

      <Field label={t.dateTransformAlias}>
        <QuickInput
          value={outputColumn}
          onChange={(e) => setOutputColumn(e.target.value)}
          placeholder={t.dateTransformAliasPlaceholder}
        />
      </Field>
    </QuickActionShell>
  );
}
