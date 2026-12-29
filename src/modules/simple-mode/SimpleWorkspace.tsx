import React, { useCallback, useMemo, useState } from "react";
import {
  ArrowDownUp,
  ArrowRight,
  Filter,
  Plus,
  Table2,
  Trash2,
} from "lucide-react";

import { useLanguage } from "@/i18n";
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
import { SimpleExportDialog } from "@/modules/simple-mode/SimpleExportDialog";
import type { SimpleExportRequest } from "@/modules/simple-mode/lib/simpleExport";
import { buildExportPath } from "@/modules/simple-mode/lib/simpleExport";
import { SimpleTable } from "@/modules/simple-mode/SimpleTable";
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
  onCancel?: () => void;
  exportDelimiter?: string;
  onAddQuick: (request: QuickActionRequest) => void;
  onOpenCommand: (state: CommandDialogState) => void;
  onEditStep: (step: PipelineStep, anchor?: { x: number; y: number }) => void;
  onDeleteStep: (stepId: string) => void;
}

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
 * Top: one file bar spanning both panes — name and change file.
 * Left: the opened file's input preview, with its meta line in the footer.
 * Right: one worksheet — plain-language steps and the add-step row.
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
  onCancel,
  exportDelimiter = ",",
  onAddQuick,
  onOpenCommand,
  onEditStep,
  onDeleteStep,
}: SimpleWorkspaceProps) {
  const { t } = useLanguage();
  const [menu, setMenu] = useState<{
    open: boolean;
    anchor: { left: number; top: number; bottom: number } | null;
  }>({ open: false, anchor: null });
  const [exportOpen, setExportOpen] = useState(false);
  const [exportPath, setExportPath] = useState("");
  /** Where the last successful run-and-export wrote its file. */
  const [exportedPath, setExportedPath] = useState<string | null>(null);
  /** The user asked to stop the last run; cleared when a new one starts. */
  const [cancelRequested, setCancelRequested] = useState(false);

  const fileName = inputFileName || tab?.name || "";

  const openExport = useCallback(() => {
    // The target name is fixed when the dialog opens: source folder, source
    // name, `_easycsv_` and the export time.
    setExportPath(buildExportPath(tab?.inputFile, fileName, "csv"));
    setExportOpen(true);
  }, [tab?.inputFile, fileName]);

  const openMenuAt = useCallback((element: HTMLElement) => {
    const rect = element.getBoundingClientRect();
    setMenu({
      open: true,
      anchor: { left: rect.left, top: rect.top, bottom: rect.bottom },
    });
  }, []);

  const quickAt = useCallback(
    (kind: QuickActionKind, x: number, y: number) => {
      onAddQuick({ kind, x, y, col: 0, headers });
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

  const failedIndex = steps.findIndex((step) => step.error);
  const status = failedIndex >= 0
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

  const meta = `${headers.length} ${t.simpleColumnUnit}`;
  const previewRows = Math.min(rows.length, 16);
  const previewRowsLabel = t.simplePreviewRows.replace(
    "{count}",
    String(previewRows),
  );

  return (
    <div className="absolute inset-0 flex flex-col bg-canvas-bg">
      <div className="flex min-h-0 flex-1 flex-col px-3 pb-3 pt-[78px]">
        {/* File bar: one strip across both columns. It is the sheet's header;
            the two panels under it keep their own gutter, so the split stays
            visible while the top edge reads as one piece. */}
        <header className="flex h-[44px] flex-none items-center gap-3 rounded-t-xl border border-b-0 border-border bg-card px-4 shadow-[0_12px_30px_-22px_rgba(0,0,0,0.25)]">
          <div className="flex min-w-0 shrink-0 items-center gap-2 text-[10px] text-muted-foreground">
            <span className="truncate text-[11px] font-medium text-foreground/70">
              {t.simpleDataPreview}
            </span>
            <span className="h-2.5 w-px flex-none bg-border" aria-hidden="true" />
            <span className="truncate font-mono text-[10px] tabular-nums">{meta}</span>
            <span className="h-2.5 w-px flex-none bg-border" aria-hidden="true" />
            <span className="truncate">{previewRowsLabel}</span>
          </div>
          <div className="min-w-0 max-w-[220px] shrink-0 truncate text-[13px] font-medium leading-5 text-foreground">
            {fileName}
          </div>
          <div className="min-w-0 flex-1" />
          {steps.length > 0 && (
            <button
              type="button"
              data-simple-add-step
              onClick={(event) => openMenuAt(event.currentTarget)}
              className="flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2.5 text-[11px] font-medium text-foreground/70 transition-colors hover:bg-foreground/5 hover:text-foreground"
            >
              <Plus className="h-3.5 w-3.5" />
              {t.simpleAddStep}
            </button>
          )}
          <button
            type="button"
            disabled={!lastExecutable || isExecuting || !onRunAndExport}
            onClick={() => lastExecutable && onRunAndExport && openExport()}
            className="h-8 shrink-0 rounded-lg border border-transparent bg-primary px-3.5 text-[12px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:border-border disabled:bg-transparent disabled:text-muted-foreground"
          >
            {t.simpleRunAndExport}
          </button>
        </header>

        {/* One sheet: preview | worksheet, then the action bar as its last row.
            A single hairline separates the bar from the panes above it. */}
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-b-xl border border-t-0 border-border bg-card shadow-[0_12px_30px_-22px_rgba(0,0,0,0.25)]">
          <div className="flex min-h-0 flex-1">
          {/* Input preview */}
          <aside className="flex min-w-0 flex-1 flex-col overflow-hidden">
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
                <button
                  type="button"
                  data-simple-add-step
                  onClick={(event) => openMenuAt(event.currentTarget)}
                  className="flex h-11 w-full items-center gap-2 text-[12px] font-medium text-foreground/70 transition-colors hover:text-foreground"
                >
                  <Plus className="h-3.5 w-3.5" />
                  {t.simpleAddOther}
                </button>
              </div>
              </ScrollArea>
            ) : (
              <ScrollArea type="auto" className="min-h-0 flex-1" hideHorizontalScrollbar blockContent>
                <div className="relative">
                  <span
                    className="pointer-events-none absolute bottom-0 left-6 top-0 w-px bg-border"
                    aria-hidden="true"
                  />
                  {steps.map((step, index) => {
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
                    return (
                      <div
                        key={step.id}
                        role="button"
                        tabIndex={0}
                        data-simple-step={step.id}
                        aria-label={t.simpleEditStep}
                        onClick={(event) =>
                          onEditStep(step, {
                            x: event.clientX,
                            y: event.clientY,
                          })
                        }
                        onKeyDown={(event) => {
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
                          "group relative grid min-h-[52px] cursor-pointer grid-cols-[48px_minmax(0,1fr)_32px] items-center pr-4",
                          "border-t border-border-soft first:border-t-0",
                          "transition-colors hover:bg-foreground/[0.025]",
                          step.error && "bg-destructive/[0.04]",
                        )}
                      >
                        <div className="relative z-[1] flex items-center justify-center self-stretch">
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
                        <div className="justify-self-end">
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
                      </div>
                    );
                  })}
                </div>
              </ScrollArea>
            )}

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
              <div
                role="status"
                className="flex min-w-0 items-center gap-2"
              >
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
            {isExecuting && (
              <button
                type="button"
                onClick={() => {
                  setCancelRequested(true);
                  onCancel?.();
                }}
                className="ml-auto h-6 shrink-0 rounded-md px-2 text-[10.5px] font-medium text-muted-foreground transition-colors hover:bg-foreground/5 hover:text-foreground"
              >
                {t.simpleCancelRun}
              </button>
            )}
          </footer>
        </div>
      </div>

      {exportOpen && lastExecutable && onRunAndExport && (
        <SimpleExportDialog
          defaultDelimiter={exportDelimiter}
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

      <SimpleAddStepMenu
        open={menu.open}
        anchor={menu.anchor}
        onClose={() => setMenu({ open: false, anchor: null })}
        onQuick={(kind, x, y) => quickAt(kind, x, y)}
        onCommand={(command: CommandDialogType, params) =>
          onOpenCommand({ type: command, params })
        }
      />
    </div>
  );
}