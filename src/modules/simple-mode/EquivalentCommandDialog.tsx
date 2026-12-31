import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { Check, Copy, X } from "lucide-react";

import { useLanguage } from "@/i18n";

export interface EquivalentCommandDialogProps {
  open: boolean;
  /** Fixed-position anchor of the trigger button. */
  anchor: {
    left: number;
    top: number;
    bottom: number;
    right: number;
  } | null;
  command: string;
  copied: boolean;
  onCopy: () => void;
  onClose: () => void;
}

/**
 * Floating dialog modeled on SimpleAddStepMenu (design 089): opens above the
 * bottom-right trigger and shows the equivalent xan command with a copy button.
 */
export function EquivalentCommandDialog({
  open,
  anchor,
  command,
  copied,
  onCopy,
  onClose,
}: EquivalentCommandDialogProps) {
  const { t } = useLanguage();
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      if (panelRef.current?.contains(target)) return;
      if (target.closest("[data-equivalent-command-trigger]")) return;
      onClose();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, onClose]);

  if (!open || !anchor) return null;

  const width = Math.min(460, window.innerWidth - 24);
  const left = Math.max(
    12,
    Math.min(anchor.right - width, window.innerWidth - width - 12),
  );
  const gap = 8;

  return createPortal(
    <div
      ref={panelRef}
      role="dialog"
      aria-label={t.tableXanEquivalent}
      className="fixed z-50 flex max-h-[60vh] flex-col overflow-hidden rounded-xl border border-border bg-card shadow-[0_22px_50px_-24px_rgba(0,0,0,0.38),0_2px_6px_rgba(0,0,0,0.06)]"
      style={{
        left,
        bottom: Math.max(12, window.innerHeight - anchor.top + gap),
        width,
      }}
    >
      <div className="flex h-11 flex-none items-center justify-between gap-2 px-3.5">
        <span className="text-[12.5px] font-medium text-foreground">
          {t.tableXanEquivalent}
        </span>
        <button
          type="button"
          onClick={onClose}
          aria-label={t.close}
          className="grid h-6 w-6 flex-none place-items-center rounded text-muted-foreground transition-colors hover:bg-foreground/8 hover:text-foreground"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-auto px-3.5 pb-3">
        <pre className="m-0 whitespace-pre-wrap break-all rounded-lg bg-muted p-3 font-mono text-[11px] leading-5 text-foreground/85">
          {command}
        </pre>
      </div>
      <div className="flex h-11 flex-none items-center justify-end px-3.5">
        <button
          type="button"
          onClick={onCopy}
          className="flex h-7 items-center gap-1.5 rounded-md bg-secondary px-2.5 text-[11px] text-secondary-foreground transition-colors hover:bg-secondary/80"
        >
          {copied ? (
            <Check className="h-3.5 w-3.5" />
          ) : (
            <Copy className="h-3.5 w-3.5" />
          )}
          {copied ? t.tableCopied : t.tableCopyCommand}
        </button>
      </div>
    </div>,
    document.body,
  );
}
