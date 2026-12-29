import { useEffect, useId, useRef, useCallback } from "react";
import { Button } from "@/components/ui/Button";
import { useLanguage } from "@/i18n";
import type { WorkflowFileEntry } from "@/utils/workflowFile";

interface WorkflowImportDialogProps {
  isOpen: boolean;
  /** File name shown under the question, so the source stays visible. */
  fileName: string;
  entries: WorkflowFileEntry[];
  onAddToLibrary: () => void;
  onOpenInCurrentTab: () => void;
  onCancel: () => void;
}

/**
 * "Where should this workflow go?" (design 2026-11-28).
 *
 * Importing used to mean different things depending on which menu row you
 * picked: 模板 > 导入 went to the library, 文件 > 导入工作流 replaced the
 * current tab. One file picker now asks the question explicitly, with the
 * non-destructive choice as the default button.
 */
export function WorkflowImportDialog({
  isOpen,
  fileName,
  entries,
  onAddToLibrary,
  onOpenInCurrentTab,
  onCancel,
}: WorkflowImportDialogProps) {
  const { t } = useLanguage();
  const dialogRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const messageId = useId();
  const single = entries.length === 1;

  const handleKeyDown = useCallback(
    (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onCancel();
        return;
      }
      if (e.key === "Enter") {
        if (document.activeElement instanceof HTMLButtonElement) return;
        onAddToLibrary();
        return;
      }
      if (e.key === "Tab" && dialogRef.current) {
        const focusable = dialogRef.current.querySelectorAll<HTMLElement>(
          'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
        );
        if (focusable.length === 0) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    },
    [onCancel, onAddToLibrary],
  );

  useEffect(() => {
    if (isOpen) {
      dialogRef.current?.focus();
      window.addEventListener("keydown", handleKeyDown);
    }
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, handleKeyDown]);

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center px-4">
      <div
        className="absolute inset-0 bg-black/20"
        onClick={onCancel}
        onContextMenu={(e) => e.preventDefault()}
      />
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={messageId}
        tabIndex={-1}
        className="animate-dialog-enter relative w-full max-w-[420px] overflow-hidden rounded-lg border border-border bg-card shadow-xl outline-none"
        onClick={(e) => e.stopPropagation()}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="px-5 pt-[18px] pb-4">
          <h3
            id={titleId}
            className="text-sm leading-5 font-medium text-foreground"
          >
            {t.workflowImportTitle}
          </h3>
          <p
            id={messageId}
            className="mt-2 text-[13px] leading-[1.62] text-muted-foreground [overflow-wrap:anywhere]"
          >
            {single
              ? t.workflowImportQuestion.replace(
                  "{name}",
                  entries[0]?.name ?? "",
                )
              : t.workflowImportMulti.replace(
                  "{count}",
                  String(entries.length),
                )}
          </p>
          <div className="mt-3.5 border-t border-border-soft pt-2.5 font-mono text-[11.5px] leading-snug text-foreground [overflow-wrap:anywhere]">
            {fileName}
          </div>
        </div>
        <div className="flex h-14 items-center justify-end gap-2 border-t border-border px-5">
          <Button variant="ghost" size="sm" onClick={onCancel}>
            {t.cancel}
          </Button>
          {single && (
            <Button variant="outline" size="sm" onClick={onOpenInCurrentTab}>
              {t.workflowImportOpenTab}
            </Button>
          )}
          <Button variant="default" size="sm" onClick={onAddToLibrary}>
            {t.workflowImportToLibrary}
          </Button>
        </div>
      </div>
    </div>
  );
}
