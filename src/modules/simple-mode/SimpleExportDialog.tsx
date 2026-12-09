import { useEffect, useState } from "react";
import { createPortal } from "react-dom";

import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { useLanguage } from "@/i18n";
import type {
  SimpleExportFormat,
  SimpleExportRequest,
} from "@/modules/simple-mode/lib/simpleExport";

interface SimpleExportDialogProps {
  defaultDelimiter: string;
  defaultPath: string;
  onClose: () => void;
  onSubmit: (
    options: Pick<SimpleExportRequest, "format" | "delimiter" | "path">,
  ) => void;
}

export function SimpleExportDialog({
  defaultDelimiter,
  defaultPath,
  onClose,
  onSubmit,
}: SimpleExportDialogProps) {
  const { t } = useLanguage();
  const [format, setFormat] = useState<SimpleExportFormat>("csv");
  const [delimiter, setDelimiter] = useState(defaultDelimiter || ",");
  const [savePath, setSavePath] = useState(defaultPath);

  const changeFormat = (next: SimpleExportFormat) => {
    setFormat(next);
    const extension = next === "csv" ? "csv" : "xlsx";
    setSavePath((previous) =>
      /\.(csv|xlsx)$/i.test(previous.trim())
        ? previous.replace(/\.(csv|xlsx)$/i, `.${extension}`)
        : previous,
    );
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const delimiters = [
    { label: t.splitComma, value: "," },
    { label: t.splitSemicolon, value: ";" },
    { label: t.splitTab, value: "\t" },
    { label: t.splitPipe, value: "|" },
    { label: "^", value: "^" },
  ];

  const titleId = "simple-export-title";
  const canSubmit = savePath.trim().length > 0;

  return createPortal(
    <div
      className="fixed inset-0 z-50 flex items-center justify-center px-4"
    >
      <div
        className="absolute inset-0 bg-black/20"
        aria-hidden="true"
        onClick={onClose}
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className="animate-dialog-enter relative w-full max-w-[380px] overflow-hidden rounded-xl border border-border bg-card shadow-xl"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="px-5 pb-4 pt-[18px]">
          <h3
            id={titleId}
            className="text-[13px] leading-5 font-medium text-foreground"
          >
            {t.simpleRunAndExport}
          </h3>
          <p className="mt-1 text-[11px] leading-4 text-muted-foreground">
            {t.simpleExportHint}
          </p>

          <div className="mt-4 flex flex-col gap-1.5">
            <span className="text-[10.5px] font-medium text-muted-foreground">
              {t.simpleExportFormat}
            </span>
            <div className="grid grid-cols-2 gap-1 rounded-lg bg-foreground/[0.04] p-1">
              {(["csv", "xlsx"] as const).map((value) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={format === value}
                  onClick={() => changeFormat(value)}
                  className={
                    format === value
                      ? "h-8 rounded-md bg-card text-[11.5px] font-medium text-foreground shadow-sm"
                      : "h-8 rounded-md text-[11.5px] font-medium text-muted-foreground transition-colors hover:text-foreground"
                  }
                >
                  {value === "csv" ? "CSV" : "Excel (.xlsx)"}
                </button>
              ))}
            </div>
          </div>

          {format === "csv" && (
            <div className="mt-3 flex flex-col gap-1.5">
              <span className="text-[10.5px] font-medium text-muted-foreground">
                {t.simpleExportDelimiter}
              </span>
              <Select
                value={delimiter}
                onChange={setDelimiter}
                options={delimiters}
                ariaLabel={t.simpleExportDelimiter}
                size="sm"
                height="h-8"
                portal
              />
            </div>
          )}

          <div className="mt-3 flex flex-col gap-1.5">
            <span className="text-[10.5px] font-medium text-muted-foreground">
              {t.simpleExportPath}
            </span>
            <Input
              value={savePath}
              onChange={(event) => setSavePath(event.target.value)}
              aria-label={t.simpleExportPath}
              placeholder={t.simpleExportPathPlaceholder}
              spellCheck={false}
              autoComplete="off"
              className="h-8 px-2.5 font-mono text-[11px]"
            />
            <span className="text-[10px] leading-3.5 text-muted-foreground">
              {t.simpleExportPathHint}
            </span>
          </div>
        </div>

        <div className="flex h-12 items-center justify-end gap-2 border-t border-border px-5">
          <button
            type="button"
            onClick={onClose}
            className="h-7 rounded-md px-2.5 text-[11.5px] font-medium text-muted-foreground transition-colors hover:bg-foreground/5 hover:text-foreground"
          >
            {t.cancel}
          </button>
          <button
            type="button"
            disabled={!canSubmit}
            onClick={() =>
              canSubmit &&
              onSubmit({ format, delimiter, path: savePath.trim() })
            }
            className="h-7 rounded-md bg-primary px-3 text-[11.5px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-40"
          >
            {t.simpleRunAndExport}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}