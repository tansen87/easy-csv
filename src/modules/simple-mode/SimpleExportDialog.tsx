import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

import { Select } from "@/components/ui/Select";
import { useLanguage } from "@/i18n";
import type { SimpleExportRequest } from "@/modules/simple-mode/lib/simpleExport";
import type { SimpleExportFormat } from "@/types/xan";

interface SimpleExportDialogProps {
  defaultFormat?: SimpleExportFormat;
  defaultDelimiter: string;
  defaultPath: string;
  onClose: () => void;
  onSubmit: (
    options: Pick<SimpleExportRequest, "format" | "delimiter" | "path">,
  ) => void;
}

export function SimpleExportDialog({
  defaultFormat = "csv",
  defaultDelimiter,
  defaultPath,
  onClose,
  onSubmit,
}: SimpleExportDialogProps) {
  const { t } = useLanguage();
  const [format, setFormat] = useState<SimpleExportFormat>(defaultFormat);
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
  // Only the file name is shown; the folder is always the source file's.
  const exportFileName = savePath.split(/[/\\]/).pop() || savePath;

  return createPortal(
    <div
      className="fixed inset-0 z-50 flex items-center justify-center px-4"
      onContextMenu={(event) => event.preventDefault()}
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
        <div className="flex h-11 items-center justify-between pl-5 pr-2.5">
          <h3
            id={titleId}
            className="text-[13px] leading-5 font-medium text-foreground"
          >
            {t.simpleRunAndExport}
          </h3>
          <button
            type="button"
            aria-label={t.close}
            onClick={onClose}
            className="flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-foreground/5 hover:text-foreground"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="px-5 pb-4 pt-1">
          <div className="mt-2 flex flex-col gap-1.5">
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
                  {value === "csv" ? "CSV" : "Excel"}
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
            <div className="flex items-baseline justify-between gap-3">
              <span className="shrink-0 text-[10.5px] font-medium text-muted-foreground">
                {t.simpleExportPath}
              </span>
              <span className="min-w-0 text-right text-[10px] leading-3.5 text-muted-foreground">
                {t.simpleExportPathHint}
              </span>
            </div>
            <div
              className="flex h-8 items-center rounded-md border border-border bg-foreground/[0.03] px-2.5"
              aria-label={t.simpleExportPath}
            >
              <span className="truncate font-mono text-[11px] text-foreground/80">
                {exportFileName}
              </span>
            </div>
          </div>
        </div>

        <div className="flex h-12 items-center justify-end gap-2 px-5">
          <button
            type="button"
            onClick={() => onSubmit({ format, delimiter, path: savePath })}
            className="h-7 rounded-md bg-primary px-3 text-[11.5px] font-medium text-primary-foreground transition-colors hover:bg-primary/90"
          >
            {t.simpleRunAndExport}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}