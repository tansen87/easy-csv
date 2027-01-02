import React, {
  useCallback,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  ArrowDownUp,
  ArrowRight,
  Copy,
  Filter,
  GripVertical,
  Pencil,
  Plus,
  Table2,
  Trash2,
} from "lucide-react";

import { useLanguage } from "@/i18n";
import { Button } from "@/components/ui/Button";
import { RunTimer } from "@/components/ui/RunTimer";
import { ScrollArea } from "@/components/ui/ScrollArea";
import { Tooltip } from "@/components/ui/Tooltip";
import { cn } from "@/lib/utils";
import type { PipelineStep, PipelineTab } from "@/types/xan";
import type { QuickActionRequest } from "@/modules/dialogs/quick/types";
import type { QuickActionKind } from "@/types/dialog";
import type { CommandDialogState } from "@/modules/dialogs/command/CommandDialog";
import type { CommandDialogType } from "@/types/dialog";
import { SimpleAddStepMenu } from "@/modules/simple-mode/SimpleAddStepMenu";
import { EquivalentCommandDialog } from "@/modules/simple-mode/EquivalentCommandDialog";
import { SimpleExportDialog } from "@/modules/simple-mode/SimpleExportDialog";
import type { SimpleExportRequest } from "@/modules/simple-mode/lib/simpleExport";
import type { SimpleExportFormat } from "@/types/xan";
import { buildExportPath } from "@/modules/simple-mode/lib/simpleExport";
import { isLinearChain } from "@/modules/simple-mode/lib/simpleEdges";
import { SimpleTable } from "@/modules/simple-mode/SimpleTable";
import { buildEquivalentXanCommand } from "@/modules/table-workspace/lib/equivalentCommand";
import {
  describeSimpleStep,
  type SimpleVerb,
} from "@/modules/simple-mode/lib/describeStep";

interface SimpleWorkspaceProps {
  tab?: PipelineTab;
  steps: PipelineStep[];
  headers: string[];
  rows: string[][];
  inputFileName?: string;
  isExecuting: boolean;
  onRunAndExport?: (
    request: SimpleExportRequest,
  ) => Promise<string | null> | void;
  onOpenExportFolder?: (path: string) => void;
  onCancel?: () => void;
  exportDelimiter?: string;
  exportFormat?: SimpleExportFormat;
  exportDelimiterPreference?: string;
  onAddQuick: (request: QuickActionRequest) => void;
  onOpenCommand: (state: CommandDialogState) => void;
  onEditStep: (step: PipelineStep, anchor?: { x: number; y: number }) => void;
  onDeleteStep: (stepId: string) => void;
  onReorderStep?: (fromIndex: number, toIndex: number) => void;
  onDuplicateStep?: (step: PipelineStep) => void;
}

/** Step rows are a fixed single-line height; used for the live reorder gap. */
const STEP_ROW_HEIGHT = 52;

const VERB_LABEL: Record<SimpleVerb, string | null> = {
  search: "simpleVerbSearch",
  dedup: "simpleVerbDedup",
  sort: "simpleVerbSort",
  group: "simpleVerbGroup",
  pivot: "simpleVerbPivot",
  window: "simpleVerbWindow",
  select: "simpleVerbSelect",
  drop: "simpleVerbDrop",
  rename: "simpleVerbRename",
  replace: "simpleVerbReplace",
  text: "simpleVerbText",
  date: "simpleVerbDate",
  number: "simpleVerbNumber",
  pad: "simpleVerbPad",
  fill: "simpleVerbFill",
  output: "simpleVerbOutput",
  other: null,
};

function SuggestRow({
  icon: Icon,
  label,
  example,
  onClick,
}: {
  icon: React.ComponentType<{ className?: string }>;
  label: string;
  example: string;
  onClick: (event: React.MouseEvent<HTMLButtonElement>) => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="grid h-[52px] w-full grid-cols-[24px_minmax(0,1fr)_auto_16px] items-center gap-3 border-b border-border-soft px-1 text-left transition-colors hover:bg-foreground/[0.03]"
    >
      <span className="grid place-items-center text-muted-foreground">
        <Icon className="h-4 w-4" />
      </span>
      <span className="truncate text-[12px] font-medium text-foreground">
        {label}
      </span>
      <span className="truncate text-[10.5px] text-muted-foreground">
        {example}
      </span>
      <ArrowRight className="h-3.5 w-3.5 text-muted-foreground/60" />
    </button>
  );
}

/**
 * The simple-mode workspace (design 089).
 *
 * Top: one file bar spanning both panes - name and change file.
 * Left: the opened file's input preview, with its meta line in the footer.
 * Right: one worksheet - plain-language steps and the add-step row.
 * Bottom: status, run & export. Both panes render the same
 * `PipelineTab.pipeline`; nothing here owns pipeline state.
 */
export function SimpleWorkspace({
  tab,
  steps,
  headers,
  rows,
  inputFileName,
  isExecuting,
  onRunAndExport,
  onOpenExportFolder,
  onCancel,
  exportDelimiter = ",",
  exportFormat = "csv",
  exportDelimiterPreference = "auto",
  onAddQuick,
  onOpenCommand,
  onEditStep,
  onDeleteStep,
  onReorderStep,
  onDuplicateStep,
}: SimpleWorkspaceProps) {
  const { t } = useLanguage();
  const [menu, setMenu] = useState<{
    open: boolean;
    anchor: { left: number; top: number; bottom: number } | null;
    insertAfterStepId?: string;
  }>({ open: false, anchor: null });
  /** Index of the row being dragged, and the insertion point under the pointer. */
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const [dropTarget, setDropTarget] = useState<{
    index: number;
    before: boolean;
  } | null>(null);
  const stepsListRef = useRef<HTMLDivElement>(null);
  /** Pointer down on a row, waiting to pass the drag threshold. */
  const dragPendingRef = useRef<{
    index: number;
    pointerId: number;
    startX: number;
    startY: number;
  } | null>(null);
  /** Mirrors `dragIndex` for synchronous pointerup reads. */
  const dragIndexRef = useRef<number | null>(null);
  /** Suppresses the click that follows a drag so it does not open the editor. */
  const justDraggedRef = useRef(false);
  /** A click on the grip itself should not open the editor either. */
  const pointerDownOnGripRef = useRef(false);
  /** Floating copy that follows the pointer while a row is being dragged. */
  const [dragGhost, setDragGhost] = useState<{
    index: number;
    left: number;
    top: number;
    width: number;
    height: number;
  } | null>(null);
  const ghostRef = useRef<HTMLDivElement>(null);
  const ghostStartYRef = useRef(0);
  const ghostTopRef = useRef(0);
  const ghostDeltaRef = useRef(0);
  /** Row tops before the drag, so the drop can animate via FLIP. */
  const flipTopsRef = useRef<Map<string, number> | null>(null);
  /** Untransformed row rects captured when the drag starts. */
  const dragRectsRef = useRef<Array<{ top: number; bottom: number }>>([]);
  const [exportOpen, setExportOpen] = useState(false);
  const [commandCopied, setCommandCopied] = useState(false);
  const [equivalentAnchor, setEquivalentAnchor] = useState<{
    left: number;
    top: number;
    bottom: number;
    right: number;
  } | null>(null);
  const [exportPath, setExportPath] = useState("");
  /** Where the last successful run-and-export wrote its file. */
  const [exportedPath, setExportedPath] = useState<string | null>(null);
  /** The user asked to stop the last run; cleared when a new one starts. */
  const [cancelRequested, setCancelRequested] = useState(false);

  const fileName = inputFileName || tab?.name || "";

  const openExport = useCallback(() => {
    // The target name is fixed when the dialog opens: source folder, source
    // name, `_easycsv_` and the export time.
    setExportPath(buildExportPath(tab?.inputFile, fileName, exportFormat));
    setExportOpen(true);
  }, [tab?.inputFile, fileName, exportFormat]);

  const openMenuAt = useCallback(
    (element: HTMLElement, insertAfterStepId?: string) => {
      const rect = element.getBoundingClientRect();
      setMenu({
        open: true,
        anchor: { left: rect.left, top: rect.top, bottom: rect.bottom },
        insertAfterStepId,
      });
    },
    [],
  );

  const quickAt = useCallback(
    (
      kind: QuickActionKind,
      x: number,
      y: number,
      insertAfterStepId?: string,
    ) => {
      onAddQuick({ kind, x, y, col: 0, headers, insertAfterStepId });
    },
    [headers, onAddQuick],
  );

  const quickFromEvent = useCallback(
    (kind: QuickActionKind, event: React.MouseEvent<HTMLElement>) => {
      const rect = event.currentTarget.getBoundingClientRect();
      quickAt(kind, rect.left, rect.bottom + 4);
    },
    [quickAt],
  );

  const lastExecutable = useMemo(
    () =>
      [...steps].reverse().find((step) => step.command.id !== "output") ?? null,
    [steps],
  );

  // Reordering is only safe on a straight chain; a deliberately branched
  // advanced graph keeps its order and is edited on the canvas instead.
  const canReorder = useMemo(
    () => isLinearChain(steps, tab?.edges ?? []),
    [steps, tab?.edges],
  );

  const equivalentCommand = useMemo(
    () => buildEquivalentXanCommand(steps),
    [steps],
  );

  const prefersReducedMotion = useCallback(() => {
    return (
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }, []);

  /** Clear the drag bookkeeping but keep the ghost for its landing animation. */
  const clearDragState = useCallback(() => {
    dragPendingRef.current = null;
    dragIndexRef.current = null;
    pointerDownOnGripRef.current = false;
    dragRectsRef.current = [];
    setDragIndex(null);
    setDropTarget(null);
  }, []);

  const endDrag = useCallback(() => {
    clearDragState();
    setDragGhost(null);
  }, [clearDragState]);

  // The outer ghost only translates; pointermove updates it directly so it
  // tracks the cursor without re-rendering the list on every move.
  useLayoutEffect(() => {
    if (dragGhost && ghostRef.current) {
      ghostRef.current.style.transform = "translate3d(0, 0px, 0)";
      ghostRef.current.style.opacity = "1";
    }
  }, [dragGhost]);

  // After a reorder commits, slide every row from its pre-drag position to its
  // new one instead of snapping (FLIP).
  useLayoutEffect(() => {
    const previous = flipTopsRef.current;
    if (!previous) return;
    flipTopsRef.current = null;
    if (prefersReducedMotion()) return;
    const container = stepsListRef.current;
    if (!container) return;
    container
      .querySelectorAll<HTMLElement>("[data-simple-step]")
      .forEach((row) => {
        const id = row.dataset.simpleStep;
        const before = id ? previous.get(id) : undefined;
        if (before == null) return;
        const after = row.getBoundingClientRect().top;
        const delta = before - after;
        if (Math.abs(delta) > 0.5 && typeof row.animate === "function") {
          row.animate(
            [
              { transform: `translateY(${delta}px)` },
              { transform: "translateY(0)" },
            ],
            {
              duration: 220,
              easing: "cubic-bezier(0.2, 0.7, 0.3, 1)",
            },
          );
        }
      });
  }, [steps, prefersReducedMotion]);

  const findDropTarget = useCallback((clientY: number) => {
    const container = stepsListRef.current;
    if (!container) return null;
    const rows = Array.from(
      container.querySelectorAll<HTMLElement>("[data-simple-step]"),
    );
    if (rows.length === 0) return null;
    for (let index = 0; index < rows.length; index++) {
      // Use the rects captured before rows started shifting; live rects include
      // the slide transform and would make the target flicker.
      const rect =
        dragRectsRef.current[index] ?? rows[index].getBoundingClientRect();
      if (clientY < rect.bottom) {
        return {
          index,
          before: clientY < rect.top + (rect.bottom - rect.top) / 2,
        };
      }
    }
    return { index: rows.length - 1, before: false };
  }, []);

  const failedIndex = steps.findIndex((step) => step.error);
  const status =
    failedIndex >= 0
      ? {
          tone: "error" as const,
          text: `${String(failedIndex + 1).padStart(2, "0")} · ${(
            steps[failedIndex].error ?? ""
          )
            .replace(/\s+/g, " ")
            .trim()}`,
        }
      : exportedPath
        ? {
            tone: "success" as const,
            text: t.simpleExportedTo.replace("{path}", exportedPath),
          }
        : null;

  const describeRow = useCallback(
    (step: PipelineStep) => {
      const desc = describeSimpleStep(step);
      const verbKey = VERB_LABEL[desc.verb];
      const verb = verbKey
        ? (t[verbKey as keyof typeof t] as string)
        : step.alias || step.command.name;
      const keepLabel =
        desc.keep === "last"
          ? t.dedupKeepLast
          : desc.keep === "duplicates"
            ? t.dedupKeepDuplicates
            : "";
      const orderLabel =
        desc.order === "desc"
          ? t.simpleSortDesc
          : desc.order === "asc"
            ? t.simpleSortAsc
            : "";
      const detail = [
        desc.detail || (desc.all ? t.simpleAllColumns : ""),
        orderLabel,
        desc.numeric ? t.sortNumeric : "",
        keepLabel,
      ]
        .filter(Boolean)
        .join(" · ");
      return { verb, detail };
    },
    [t],
  );

  // While dragging, rows between the source and the insertion point slide over
  // to open the gap the row will land in.
  const rawInsert =
    dragIndex !== null && dropTarget
      ? dropTarget.before
        ? dropTarget.index
        : dropTarget.index + 1
      : null;

  return (
    <div
      className="absolute inset-0 flex flex-col bg-canvas-bg"
      onContextMenu={(event) => event.preventDefault()}
    >
      <div className="flex min-h-0 flex-1 flex-col px-3 pb-3 pt-[78px]">
        {/* File bar: one strip across both columns. It is the sheet's header;
            the two panels under it keep their own gutter, so the split stays
            visible while the top edge reads as one piece. */}
        <header className="flex h-[44px] flex-none items-center gap-3 rounded-t-xl border border-b-0 border-border bg-card px-4 shadow-[0_12px_30px_-22px_rgba(0,0,0,0.25)]">
          <div className="min-w-0 max-w-[220px] shrink-0 truncate text-[13px] font-medium leading-5 text-foreground">
            {fileName}
          </div>
          <div className="min-w-0 flex-1" />
          <button
            type="button"
            data-simple-add-step
            onClick={(event) => openMenuAt(event.currentTarget)}
            className="flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2.5 text-[11px] font-medium text-foreground/70 transition-colors hover:bg-foreground/5 hover:text-foreground"
          >
            <Plus className="h-3.5 w-3.5" />
            {t.simpleAddStep}
          </button>
          <button
            type="button"
            disabled={isExecuting || !lastExecutable || !onRunAndExport}
            onClick={() => {
              if (lastExecutable && onRunAndExport) openExport();
            }}
            className="h-8 shrink-0 rounded-lg border border-transparent bg-primary px-3.5 text-[12px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:border-border disabled:bg-transparent disabled:text-muted-foreground"
          >
            {t.tableSaveAs}
          </button>
        </header>

        {/* One sheet: preview | worksheet, then the action bar as its last row.
            A single hairline separates the bar from the panes above it. */}
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-b-xl border border-t-0 border-border bg-card shadow-[0_12px_30px_-22px_rgba(0,0,0,0.25)]">
          <div className="flex min-h-0 flex-1">
            {/* Input table / editor */}
            <aside className="flex min-w-0 flex-1 flex-col overflow-hidden">
              {!canReorder && steps.length > 1 && (
                <div className="flex-none border-b border-border-soft px-4 py-1.5 text-[10.5px] leading-4 text-muted-foreground">
                  {t.tableBranchReadOnly}
                </div>
              )}
              <ScrollArea
                type="auto"
                className="min-h-0 flex-1"
                blockContent
                viewportClassName="[&>div]:h-full"
              >
                <SimpleTable
                  headers={headers}
                  rows={rows.slice(0, 16)}
                  emptyLabel={t.simpleNoData}
                />
              </ScrollArea>
            </aside>

            {/* Worksheet */}
            <section className="flex min-w-[420px] max-w-[600px] flex-none basis-[46%] flex-col overflow-hidden">
              {steps.length === 0 ? (
                <ScrollArea
                  type="auto"
                  className="min-h-0 flex-1"
                  hideHorizontalScrollbar
                  blockContent
                  viewportClassName="[&>div]:min-h-full"
                >
                  <div className="flex min-h-full flex-col justify-center px-6 pb-8 pt-5">
                    <h2 className="text-[15px] font-medium leading-[22px] text-foreground mt-1">
                      {t.simpleEmptyTitle}
                    </h2>
                    <div className="border-t border-border-soft">
                      <SuggestRow
                        icon={Filter}
                        label={t.simpleSuggestSearch}
                        example={t.simpleSuggestSearchEg}
                        onClick={(event) => quickFromEvent("filter", event)}
                      />
                      <SuggestRow
                        icon={ArrowDownUp}
                        label={t.simpleSuggestSort}
                        example={t.simpleSuggestSortEg}
                        onClick={(event) => quickFromEvent("sort", event)}
                      />
                      <SuggestRow
                        icon={Table2}
                        label={t.simpleSuggestPivot}
                        example={t.simpleSuggestPivotEg}
                        onClick={(event) => quickFromEvent("pivot", event)}
                      />
                    </div>
                  </div>
                </ScrollArea>
              ) : (
                <ScrollArea
                  type="auto"
                  className="min-h-0 flex-1"
                  hideHorizontalScrollbar
                  blockContent
                >
                  {!canReorder && steps.length > 1 && (
                    <div className="border-b border-border-soft px-4 py-2 text-[10.5px] leading-4 text-muted-foreground">
                      {t.simpleReorderLockedHint}
                    </div>
                  )}
                  <div className="relative" ref={stepsListRef}>
                    <span
                      className="pointer-events-none absolute bottom-0 left-[28px] top-0 w-px bg-border"
                      aria-hidden="true"
                    />
                    {steps.map((step, index) => {
                      const { verb, detail } = describeRow(step);
                      const isOutput = step.command.id === "output";
                      const canDrag =
                        canReorder &&
                        !isOutput &&
                        steps.length > 1 &&
                        !!onReorderStep;
                      const canInsert = canReorder && !isOutput;
                      // Rows between the dragged row and the insertion point slide
                      // aside so the drop gap opens smoothly.
                      let shiftY = 0;
                      if (
                        dragIndex !== null &&
                        rawInsert !== null &&
                        index !== dragIndex
                      ) {
                        if (
                          dragIndex < rawInsert &&
                          index > dragIndex &&
                          index < rawInsert
                        ) {
                          shiftY = -STEP_ROW_HEIGHT;
                        } else if (
                          dragIndex > rawInsert &&
                          index >= rawInsert &&
                          index < dragIndex
                        ) {
                          shiftY = STEP_ROW_HEIGHT;
                        }
                      }
                      return (
                        <div
                          key={step.id}
                          role="button"
                          tabIndex={0}
                          data-simple-step={step.id}
                          aria-label={t.simpleEditStep}
                          style={
                            shiftY !== 0
                              ? { transform: `translateY(${shiftY}px)` }
                              : undefined
                          }
                          onClick={(event) => {
                            if (justDraggedRef.current) return;
                            onEditStep(step, {
                              x: event.clientX,
                              y: event.clientY,
                            });
                          }}
                          onDoubleClick={(event) => {
                            if (justDraggedRef.current) return;
                            onEditStep(step, {
                              x: event.clientX,
                              y: event.clientY,
                            });
                          }}
                          onPointerDown={(event) => {
                            if (
                              event.button !== 0 ||
                              !canReorder ||
                              !onReorderStep ||
                              isOutput ||
                              steps.length < 2
                            ) {
                              return;
                            }
                            const target = event.target as HTMLElement | null;
                            const interactive = target?.closest(
                              "button, input, textarea, select, a",
                            );
                            if (
                              interactive &&
                              !interactive.hasAttribute("data-drag-handle")
                            ) {
                              return;
                            }
                            pointerDownOnGripRef.current =
                              !!interactive?.hasAttribute("data-drag-handle");
                            dragPendingRef.current = {
                              index,
                              pointerId: event.pointerId,
                              startX: event.clientX,
                              startY: event.clientY,
                            };
                            event.currentTarget.setPointerCapture?.(
                              event.pointerId,
                            );
                          }}
                          onPointerMove={(event) => {
                            const pending = dragPendingRef.current;
                            if (
                              !pending ||
                              pending.pointerId !== event.pointerId
                            ) {
                              return;
                            }
                            if (dragIndexRef.current === null) {
                              const distance = Math.hypot(
                                event.clientX - pending.startX,
                                event.clientY - pending.startY,
                              );
                              if (distance < 4) return;
                              dragIndexRef.current = pending.index;
                              justDraggedRef.current = true;
                              ghostStartYRef.current = event.clientY;
                              ghostDeltaRef.current = 0;
                              const rect =
                                event.currentTarget.getBoundingClientRect();
                              ghostTopRef.current = rect.top;
                              setDragGhost({
                                index: pending.index,
                                left: rect.left,
                                top: rect.top,
                                width: rect.width,
                                height: rect.height,
                              });
                              const container = stepsListRef.current;
                              if (container) {
                                const tops = new Map<string, number>();
                                const rects: Array<{
                                  top: number;
                                  bottom: number;
                                }> = [];
                                container
                                  .querySelectorAll<HTMLElement>(
                                    "[data-simple-step]",
                                  )
                                  .forEach((row) => {
                                    const id = row.dataset.simpleStep;
                                    const rect = row.getBoundingClientRect();
                                    if (id) tops.set(id, rect.top);
                                    rects.push({
                                      top: rect.top,
                                      bottom: rect.bottom,
                                    });
                                  });
                                flipTopsRef.current = tops;
                                dragRectsRef.current = rects;
                              }
                              setDragIndex(pending.index);
                            }
                            const dy = event.clientY - ghostStartYRef.current;
                            ghostDeltaRef.current = dy;
                            if (ghostRef.current) {
                              ghostRef.current.style.transform = `translate3d(0, ${dy}px, 0)`;
                            }
                            const target = findDropTarget(event.clientY);
                            if (target) {
                              setDropTarget((previous) =>
                                previous &&
                                previous.index === target.index &&
                                previous.before === target.before
                                  ? previous
                                  : target,
                              );
                            }
                          }}
                          onPointerUp={(event) => {
                            const pending = dragPendingRef.current;
                            if (
                              !pending ||
                              pending.pointerId !== event.pointerId
                            ) {
                              return;
                            }
                            const activeIndex = dragIndexRef.current;
                            dragPendingRef.current = null;
                            const wasGripClick = pointerDownOnGripRef.current;
                            pointerDownOnGripRef.current = false;
                            event.currentTarget.releasePointerCapture?.(
                              event.pointerId,
                            );
                            if (activeIndex === null) {
                              if (wasGripClick) {
                                justDraggedRef.current = true;
                                window.setTimeout(() => {
                                  justDraggedRef.current = false;
                                }, 0);
                              }
                              return;
                            }
                            const target =
                              findDropTarget(event.clientY) ?? dropTarget;
                            let moved = false;
                            let to = activeIndex;
                            if (target) {
                              to = target.before
                                ? target.index
                                : target.index + 1;
                              if (activeIndex < to) to -= 1;
                              moved = to !== activeIndex;
                            }
                            const finalTop =
                              moved && dragRectsRef.current[to]
                                ? dragRectsRef.current[to].top
                                : null;
                            clearDragState();
                            if (!moved) {
                              flipTopsRef.current = null;
                              setDragGhost(null);
                            } else {
                              onReorderStep?.(activeIndex, to);
                              // Let the lifted copy glide into the slot and fade
                              // while the list rows settle underneath it.
                              const ghost = ghostRef.current;
                              if (
                                ghost &&
                                finalTop != null &&
                                !prefersReducedMotion() &&
                                typeof ghost.animate === "function"
                              ) {
                                const finalDelta =
                                  finalTop - ghostTopRef.current;
                                const animation = ghost.animate(
                                  [
                                    {
                                      transform: `translate3d(0, ${ghostDeltaRef.current}px, 0)`,
                                      opacity: 1,
                                    },
                                    {
                                      transform: `translate3d(0, ${finalDelta}px, 0)`,
                                      opacity: 0,
                                    },
                                  ],
                                  {
                                    duration: 200,
                                    easing: "cubic-bezier(0.2, 0.7, 0.3, 1)",
                                    fill: "forwards",
                                  },
                                );
                                animation.finished.then(
                                  () => setDragGhost(null),
                                  () => setDragGhost(null),
                                );
                              } else {
                                setDragGhost(null);
                              }
                            }
                            window.setTimeout(() => {
                              justDraggedRef.current = false;
                            }, 0);
                          }}
                          onPointerCancel={(event) => {
                            pointerDownOnGripRef.current = false;
                            flipTopsRef.current = null;
                            event.currentTarget.releasePointerCapture?.(
                              event.pointerId,
                            );
                            endDrag();
                            window.setTimeout(() => {
                              justDraggedRef.current = false;
                            }, 0);
                          }}
                          onKeyDown={(event) => {
                            if (
                              event.altKey &&
                              (event.key === "ArrowUp" ||
                                event.key === "ArrowDown") &&
                              canReorder &&
                              !isOutput &&
                              onReorderStep
                            ) {
                              event.preventDefault();
                              const target =
                                index + (event.key === "ArrowUp" ? -1 : 1);
                              if (target >= 0 && target < steps.length) {
                                onReorderStep(index, target);
                              }
                              return;
                            }
                            if (event.key === "Enter" || event.key === " ") {
                              event.preventDefault();
                              const rect =
                                event.currentTarget.getBoundingClientRect();
                              onEditStep(step, {
                                x: rect.left + 24,
                                y: rect.top + rect.height / 2,
                              });
                            }
                          }}
                          className={cn(
                            "simple-step-row group relative grid min-h-[52px] cursor-pointer select-none grid-cols-[56px_minmax(0,1fr)_108px] items-center pr-4",
                            "border-t border-border-soft first:border-t-0",
                            "hover:bg-foreground/[0.025]",
                            step.error && "bg-destructive/[0.04]",
                            dragIndex === index &&
                              "z-20 cursor-grabbing opacity-30",
                          )}
                        >
                          <div className="relative z-[1] flex items-center justify-center self-stretch">
                            {canDrag && (
                              <span className="absolute left-1 top-0 flex h-full w-4">
                                <Tooltip
                                  content={t.simpleDragStep}
                                  side="right"
                                >
                                  <button
                                    type="button"
                                    tabIndex={-1}
                                    data-drag-handle
                                    aria-label={t.simpleDragStep}
                                    onClick={(event) => event.stopPropagation()}
                                    className="grid h-full w-full cursor-grab place-items-center rounded text-muted-foreground opacity-0 transition-opacity hover:bg-foreground/5 hover:text-foreground focus-visible:opacity-100 active:cursor-grabbing group-hover:opacity-100 group-focus-within:opacity-100"
                                  >
                                    <GripVertical className="h-3.5 w-3.5" />
                                  </button>
                                </Tooltip>
                              </span>
                            )}
                            <span className="bg-card px-1.5 py-1 font-mono text-[10.5px] leading-3.5 tabular-nums text-muted-foreground">
                              {String(index + 1).padStart(2, "0")}
                            </span>
                          </div>
                          <div className="grid min-w-0 grid-cols-[56px_minmax(0,1fr)] items-baseline gap-2 py-1">
                            <span className="truncate text-[10.5px] font-medium leading-[22px] text-muted-foreground">
                              {verb}
                            </span>
                            <span
                              className="truncate text-[13px] leading-[22px] text-foreground"
                              title={detail}
                            >
                              {detail || "\u00a0"}
                            </span>
                          </div>
                          <div className="flex items-center justify-end gap-1">
                            {!isOutput && (
                              <Tooltip content={t.simpleEditStep} side="left">
                                <button
                                  type="button"
                                  aria-label={`${t.simpleEditStep} ${index + 1}`}
                                  onClick={(event) => {
                                    event.stopPropagation();
                                    onEditStep(step, {
                                      x: event.clientX,
                                      y: event.clientY,
                                    });
                                  }}
                                  className="grid h-6 w-6 place-items-center rounded text-muted-foreground opacity-0 transition-[opacity,color,background-color] hover:bg-foreground/5 hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100"
                                >
                                  <Pencil className="h-3.5 w-3.5" />
                                </button>
                              </Tooltip>
                            )}
                            {!isOutput && onDuplicateStep && (
                              <Tooltip
                                content={t.tableDuplicateStep}
                                side="left"
                              >
                                <button
                                  type="button"
                                  aria-label={`${t.tableDuplicateStep} ${index + 1}`}
                                  onClick={(event) => {
                                    event.stopPropagation();
                                    onDuplicateStep(step);
                                  }}
                                  className="grid h-6 w-6 place-items-center rounded text-muted-foreground opacity-0 transition-[opacity,color,background-color] hover:bg-foreground/5 hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100"
                                >
                                  <Copy className="h-3.5 w-3.5" />
                                </button>
                              </Tooltip>
                            )}
                            <Tooltip content={t.simpleDeleteStep} side="left">
                              <button
                                type="button"
                                aria-label={t.simpleDeleteStep}
                                onClick={(event) => {
                                  event.stopPropagation();
                                  onDeleteStep(step.id);
                                }}
                                className="grid h-6 w-6 place-items-center rounded text-muted-foreground opacity-0 transition-[opacity,color,background-color] hover:bg-foreground/5 hover:text-danger focus-visible:opacity-100 group-hover:opacity-100"
                              >
                                <Trash2 className="h-3.5 w-3.5" />
                              </button>
                            </Tooltip>
                          </div>
                          {canInsert && (
                            <div className="pointer-events-none absolute bottom-[-7px] left-12 right-3 z-10 flex h-3.5 items-center gap-1 opacity-0 transition-opacity group-hover:pointer-events-auto group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100">
                              <span
                                className="h-px flex-1 bg-brand-border"
                                aria-hidden="true"
                              />
                              <Tooltip
                                content={t.simpleInsertAfterStep}
                                side="top"
                              >
                                <button
                                  type="button"
                                  aria-label={t.simpleInsertAfterStep}
                                  onClick={(event) => {
                                    event.stopPropagation();
                                    openMenuAt(event.currentTarget, step.id);
                                  }}
                                  className="grid h-4 w-4 flex-none place-items-center rounded-full border border-brand-border bg-card text-[12px] leading-none text-brand transition-colors hover:bg-brand-soft"
                                >
                                  +
                                </button>
                              </Tooltip>
                              <span
                                className="h-px flex-1 bg-brand-border"
                                aria-hidden="true"
                              />
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </ScrollArea>
              )}

              <div className="flex h-7 flex-none items-center justify-end px-4">
                <button
                  type="button"
                  data-equivalent-command-trigger
                  aria-haspopup="dialog"
                  aria-expanded={equivalentAnchor !== null}
                  onClick={(event) => {
                    const rect = event.currentTarget.getBoundingClientRect();
                    setCommandCopied(false);
                    setEquivalentAnchor(
                      equivalentAnchor
                        ? null
                        : {
                            left: rect.left,
                            top: rect.top,
                            bottom: rect.bottom,
                            right: rect.right,
                          },
                    );
                  }}
                  className="flex h-7 items-center gap-1 text-[10.5px] text-muted-foreground transition-colors hover:text-foreground"
                >
                  <span aria-hidden="true" className="text-[8px]">
                    ▸
                  </span>
                  {t.tableXanEquivalent}
                </button>
              </div>
            </section>
          </div>

          {/* Status lives at the bottom-left of the sheet, quiet and out of the
              way; the header keeps only file meta and the two actions. */}
          <footer className="flex h-9 flex-none items-center gap-2 px-4 text-[11px]">
            {isExecuting ? (
              <div
                role="status"
                className="flex min-w-0 items-center gap-2 text-foreground/80"
              >
                <span
                  className="relative grid h-3 w-3 flex-none place-items-center"
                  aria-hidden="true"
                >
                  <span className="absolute inset-0 animate-spin rounded-full border border-warning/30 border-t-warning motion-reduce:animate-none" />
                  <span className="h-1.5 w-1.5 rounded-full bg-warning" />
                </span>
                <span className="truncate">
                  {t.simpleRunning} · {steps.length} {t.simpleStepUnit} ·
                </span>
                <RunTimer running intervalMs={1000} className="shrink-0" />
              </div>
            ) : cancelRequested ? (
              <div
                role="status"
                className="flex min-w-0 items-center gap-2 text-muted-foreground"
              >
                <span
                  className="h-1.5 w-1.5 flex-none rounded-full bg-muted-foreground/50"
                  aria-hidden="true"
                />
                <span className="truncate">{t.simpleRunCancelled}</span>
              </div>
            ) : status ? (
              <div role="status" className="flex min-w-0 items-center gap-2">
                <span
                  className={cn(
                    "h-1.5 w-1.5 flex-none rounded-full",
                    status.tone === "error" ? "bg-danger" : "bg-success",
                  )}
                  aria-hidden="true"
                />
                <span
                  className={cn(
                    "min-w-0 truncate",
                    status.tone === "error"
                      ? "text-danger"
                      : "text-foreground/80",
                  )}
                  title={status.text}
                >
                  {status.text}
                </span>
              </div>
            ) : null}
            <div className="ml-auto flex shrink-0 items-center gap-2">
              {isExecuting && (
                <button
                  type="button"
                  onClick={() => {
                    setCancelRequested(true);
                    onCancel?.();
                  }}
                  className="h-6 shrink-0 rounded-md px-2 text-[10.5px] font-medium text-muted-foreground transition-colors hover:bg-foreground/5 hover:text-foreground"
                >
                  {t.simpleCancelRun}
                </button>
              )}
              {exportedPath && (
                <Button
                  variant="ghost"
                  size="xs"
                  disabled={!onOpenExportFolder}
                  onClick={() => onOpenExportFolder?.(exportedPath)}
                  className="-mr-2 h-6 px-2 text-[10.5px]"
                >
                  {t.simpleOpenExportFolder}
                </Button>
              )}
            </div>
          </footer>
        </div>
      </div>

      {exportOpen && lastExecutable && onRunAndExport && (
        <SimpleExportDialog
          defaultFormat={exportFormat}
          defaultDelimiter={
            exportDelimiterPreference === "auto"
              ? exportDelimiter
              : exportDelimiterPreference
          }
          defaultPath={exportPath}
          onClose={() => setExportOpen(false)}
          onSubmit={async (options) => {
            setExportOpen(false);
            setExportedPath(null);
            setCancelRequested(false);
            const path = await onRunAndExport({
              stepId: lastExecutable.id,
              ...options,
            });
            if (path) setExportedPath(path);
          }}
        />
      )}

      <EquivalentCommandDialog
        open={equivalentAnchor !== null}
        anchor={equivalentAnchor}
        command={equivalentCommand}
        copied={commandCopied}
        onCopy={() => {
          void navigator.clipboard
            ?.writeText(equivalentCommand)
            .then(() => {
              setCommandCopied(true);
              window.setTimeout(() => setCommandCopied(false), 1400);
            })
            .catch(() => {});
        }}
        onClose={() => setEquivalentAnchor(null)}
      />

      <SimpleAddStepMenu
        open={menu.open}
        anchor={menu.anchor}
        onClose={() => setMenu({ open: false, anchor: null })}
        onQuick={(kind, x, y) => quickAt(kind, x, y, menu.insertAfterStepId)}
        onCommand={(command: CommandDialogType, params) =>
          onOpenCommand({
            type: command,
            params,
            ...(menu.insertAfterStepId
              ? { insertAfterStepId: menu.insertAfterStepId }
              : {}),
          })
        }
      />

      {/* Floating copy that follows the pointer while a step is dragged. */}
      {dragGhost &&
        steps[dragGhost.index] &&
        (() => {
          const ghostStep = steps[dragGhost.index];
          const { verb, detail } = describeRow(ghostStep);
          return (
            <div
              ref={ghostRef}
              aria-hidden="true"
              className="pointer-events-none fixed z-50 will-change-transform"
              style={{
                left: dragGhost.left,
                top: dragGhost.top,
                width: dragGhost.width,
                height: dragGhost.height,
              }}
            >
              <div className="simple-drag-ghost grid h-full min-h-[52px] grid-cols-[56px_minmax(0,1fr)_108px] items-center rounded-lg border border-border bg-card pr-4 shadow-[0_18px_40px_-18px_rgba(0,0,0,0.4),0_2px_6px_rgba(0,0,0,0.08)]">
                <div className="flex items-center justify-center self-stretch">
                  <span className="px-1.5 py-1 font-mono text-[10.5px] leading-3.5 tabular-nums text-muted-foreground">
                    {String(dragGhost.index + 1).padStart(2, "0")}
                  </span>
                </div>
                <div className="grid min-w-0 grid-cols-[56px_minmax(0,1fr)] items-baseline gap-2 py-1">
                  <span className="truncate text-[10.5px] font-medium leading-[22px] text-muted-foreground">
                    {verb}
                  </span>
                  <span className="truncate text-[13px] leading-[22px] text-foreground">
                    {detail || "\u00a0"}
                  </span>
                </div>
                <div />
              </div>
            </div>
          );
        })()}
    </div>
  );
}
