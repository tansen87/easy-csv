import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  AlignLeft,
  ArrowDownUp,
  Calendar,
  Grid2x2Check,
  Trash,
  Database,
  Filter,
  Grid2x2X,
  Hash,
  Layers,
  PaintBucket,
  Pencil,
  Replace,
  Group,
  Search,
  Table2,
  Type,
  X,
} from "lucide-react";

import { useLanguage } from "@/i18n";
import { ScrollArea } from "@/components/ui/ScrollArea";
import type { CommandDialogType, QuickActionKind } from "@/types/dialog";
import {
  SIMPLE_OPERATIONS,
  SIMPLE_OPERATION_GROUP_ORDER,
  type SimpleOperationGroup,
} from "@/modules/simple-mode/lib/simpleOperations";

const ICONS: Record<string, React.ComponentType<{ className?: string }>> = {
  filter: Filter,
  dedup: Trash,
  sort: ArrowDownUp,
  group: Group,
  pivot: Table2,
  window: Layers,
  select: Grid2x2Check,
  drop: Grid2x2X,
  rename: Pencil,
  replace: Replace,
  text: Type,
  date: Calendar,
  number: Hash,
  pad: AlignLeft,
  fill: PaintBucket,
  duckdb: Database,
};

const GROUP_LABEL: Record<
  SimpleOperationGroup,
  | "simpleGroupRows"
  | "simpleGroupArrange"
  | "simpleGroupColumns"
  | "simpleGroupContent"
  | "simpleGroupQuery"
> = {
  rows: "simpleGroupRows",
  arrange: "simpleGroupArrange",
  columns: "simpleGroupColumns",
  content: "simpleGroupContent",
  query: "simpleGroupQuery",
};

export interface SimpleAddStepMenuProps {
  open: boolean;
  /** Fixed-position anchor: `top`/`bottom` are the trigger's rect edges. */
  anchor: { left: number; top: number; bottom: number } | null;
  onClose: () => void;
  onQuick: (kind: QuickActionKind, x: number, y: number) => void;
  onCommand: (command: CommandDialogType, params: Record<string, unknown>) => void;
}

/**
 * Scrollable operation menu (design 089): 16 operations in five groups, one
 * 364px viewport. It opens below the add-step trigger, or above it when the
 * trigger sits near the bottom edge (the footer button), and is rendered in a
 * portal so the sheet's own overflow never clips it. DuckDB is the one entry
 * that opens the full parameter form instead of a guided quick action.
 */
export function SimpleAddStepMenu({
  open,
  anchor,
  onClose,
  onQuick,
  onCommand,
}: SimpleAddStepMenuProps) {
  const { t } = useLanguage();
  const panelRef = useRef<HTMLDivElement>(null);
  const [search, setSearch] = useState("");

  // Every opening starts from the full list.
  useEffect(() => {
    if (open) setSearch("");
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      if (panelRef.current?.contains(target)) return;
      if (target.closest("[data-simple-add-step]")) return;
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

  const width = Math.min(420, window.innerWidth - 24);
  const left = Math.min(
    Math.max(12, anchor.left),
    Math.max(12, window.innerWidth - width - 12),
  );
  const margin = 12;
  const gap = 8;
  const minHeight = 180;
  const maxHeight = Math.min(364, window.innerHeight - margin * 2);
  const below = window.innerHeight - margin - (anchor.bottom + gap);
  const above = anchor.top - gap - margin;
  // A footer trigger leaves no room below, so the menu flips above it. Keep
  // the old below placement for triggers inside the worksheet.
  const openAbove = below < minHeight && above > below;
  const height = Math.max(
    minHeight,
    Math.min(maxHeight, openAbove ? above : below),
  );
  const top = openAbove
    ? Math.max(margin, anchor.top - gap - height)
    : anchor.bottom + gap;

  const query = search.trim().toLowerCase();
  const matchingOps = SIMPLE_OPERATIONS.filter(
    (op) =>
      !query ||
      t[op.labelKey].toLowerCase().includes(query) ||
      t[op.descKey].toLowerCase().includes(query),
  );
  const groups = SIMPLE_OPERATION_GROUP_ORDER.map((group) => ({
    group,
    ops: matchingOps.filter((op) => op.group === group),
  })).filter(({ ops }) => ops.length > 0);

  return createPortal(
    <div
      ref={panelRef}
      role="dialog"
      aria-label={t.simpleAddStep}
      className="fixed z-50 flex flex-col overflow-hidden rounded-xl border border-border bg-card shadow-[0_22px_50px_-24px_rgba(0,0,0,0.38),0_2px_6px_rgba(0,0,0,0.06)]"
      style={{ left, top, width, height }}
    >
      <div className="relative flex h-11 flex-none items-center gap-2 px-3.5">
        <span className="shrink-0 text-[12.5px] font-medium text-foreground">
          {t.simpleAddStep}
        </span>
        <div className="absolute left-1/2 top-1/2 flex h-7 w-[200px] max-w-[46%] min-w-0 -translate-x-1/2 -translate-y-1/2 items-center gap-1.5 rounded-md border border-border-soft bg-background px-2 transition-[box-shadow] focus-within:ring-2 focus-within:ring-ring/40">
          <Search className="h-3 w-3 shrink-0 text-muted-foreground/60" />
          <input
            type="text"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t.simpleOpsSearch}
            aria-label={t.simpleOpsSearch}
            spellCheck={false}
            autoFocus
            className="h-full w-full min-w-0 bg-transparent text-[11.5px] outline-none placeholder:text-muted-foreground/60"
          />
        </div>
        <button
          type="button"
          onClick={onClose}
          aria-label={t.close}
          className="ml-auto grid h-6 w-6 flex-none place-items-center rounded text-muted-foreground transition-colors hover:bg-foreground/8 hover:text-foreground"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
      <ScrollArea
        type="always"
        className="min-h-0 flex-1"
        hideHorizontalScrollbar
        blockContent
        viewportClassName="pl-2 pr-3 pb-1"
      >
        {groups.length === 0 ? (
          <div className="flex min-h-[120px] flex-col items-center justify-center gap-1 px-4 py-8 text-center">
            <span className="text-[11.5px] text-muted-foreground">
              {t.simpleOpsNoMatch}
            </span>
          </div>
        ) : (
          groups.map(({ group, ops }) => (
            <div key={group}>
              <div className="sticky top-0 z-[1] flex h-6 items-center gap-2 bg-card px-1.5 text-[10px] text-muted-foreground">
                {t[GROUP_LABEL[group]]}
                <span
                  className="h-px flex-1 bg-border-soft"
                  aria-hidden="true"
                />
              </div>
              {ops.map((op) => {
                const Icon = ICONS[op.id] ?? Filter;
                return (
                  <button
                    key={op.id}
                    type="button"
                    data-simple-op={op.id}
                    onClick={(event) => {
                      const { clientX, clientY } = event;
                      onClose();
                      if (op.action.kind === "quick") {
                        onQuick(op.action.quick, clientX, clientY);
                      } else {
                        onCommand(op.action.command, op.action.params);
                      }
                    }}
                    className="grid h-10 w-full grid-cols-[24px_minmax(0,1fr)] items-center gap-3 rounded-md px-2 text-left transition-colors hover:bg-foreground/[0.04]"
                  >
                    <span className="grid place-items-center text-muted-foreground">
                      <Icon className="h-4 w-4" />
                    </span>
                    <span className="flex min-w-0 flex-col gap-px">
                      <span className="text-[12px] font-medium leading-4 text-foreground">
                        {t[op.labelKey]}
                      </span>
                      <span className="truncate text-[10px] leading-[13px] text-muted-foreground">
                        {t[op.descKey]}
                      </span>
                    </span>
                  </button>
                );
              })}
            </div>
          ))
        )}
      </ScrollArea>
      <div className="flex h-[34px] flex-none items-center gap-2 border-t border-border-soft px-3 text-[10px] text-muted-foreground">
        <span>
          {query
            ? t.simpleOpsMatches.replace("{count}", String(matchingOps.length))
            : t.simpleAllOps.replace(
                "{count}",
                String(SIMPLE_OPERATIONS.length),
              )}
        </span>
        <span className="ml-auto truncate">{t.simpleMoreOps}</span>
      </div>
    </div>,
    document.body,
  );
}