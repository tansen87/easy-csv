import React, { useCallback, useMemo, useState } from "react";
import {
  ArrowDownUp,
  ArrowRight,
  FileText,
  Filter,
  Plus,
  Sigma,
  Trash2,
} from "lucide-react";

import { useLanguage } from "@/i18n";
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
  onRunAndExport?: (request: SimpleExportRequest) => void;
  /** Input delimiter, used as the initial export choice. */
  exportDelimiter?: string;
  onOpenFile?: () => void;
  onAddQuick: (request: QuickActionRequest) => void;
  onOpenCommand: (state: CommandDialogState) => void;
  onEditStep: (step: PipelineStep, anchor?: { x: number; y: number }) => void;
  onDeleteStep: (stepId: string) => void;
}

const VERB_LABEL: Record<SimpleVerb, string | null> = {
  filter: "simpleVerbFilter",
  dedup: "simpleVerbDedup",
  slice: "simpleVerbSlice",
  sort: "simpleVerbSort",
  group: "simpleVerbGroup",
  pivot: "simpleVerbPivot",
  window: "simpleVerbWindow",
  select: "simpleVerbSelect",
  rename: "simpleVerbRename",
  map: "simpleVerbMap",
  replace: "simpleVerbReplace",
  text: "simpleVerbText",
  date: "simpleVerbDate",
  number: "simpleVerbNumber",
  pad: "simpleVerbPad",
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
 * Left: one worksheet — file header, plain-language steps, add-step row.
 * Right: the opened file's input preview, pinned beside the steps.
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
  exportDelimiter = ",",
  onOpenFile,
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

  const fileName = inputFileName || tab?.name || "";

  const defaultExportPath = useMemo(() => {
    const input = tab?.inputFile || "";
    const separator = Math.max(
      input.lastIndexOf("/"),
      input.lastIndexOf("\\"),
    );
    const directory = separator >= 0 ? input.slice(0, separator + 1) : "";
    const base =
      (fileName || "result").replace(/\.[^./\\]+$/, "") || "result";
    return `${directory}${base}_result.csv`;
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

  const status = isExecuting
    ? {
        tone: "warning" as const,
        text: `${t.simpleRunning} · ${steps.length} ${t.simpleStepUnit}`,
      }
    : {
        tone: "idle" as const,
        text: `${t.simpleRead} · ${headers.length} ${t.simpleColumnUnit}`,
      };

  const meta = `${headers.length} ${t.simpleColumnUnit}`;
  const previewRows = Math.min(rows.length, 16);
  const footerLeft = t.simplePreviewRows.replace(
    "{count}",
    String(previewRows),
  );

  return (
    <div className="absolute inset-0 flex flex-col bg-canvas-bg">
      <div className="flex min-h-0 flex-1 gap-6 px-6 pb-6 pt-[88px]">
        {/* Worksheet */}
        <section className="flex h-full min-w-[420px] max-w-[600px] flex-none basis-[46%] flex-col overflow-hidden rounded-xl border border-border bg-card shadow-[0_12px_30px_-22px_rgba(0,0,0,0.25)]">
          <header className="flex h-16 flex-none items-center gap-3 border-b border-border px-4">
            <span className="grid h-8 w-8 place-items-center text-muted-foreground">
              <FileText className="h-4 w-4" />
            </span>
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13px] font-medium leading-5 text-foreground">
                {fileName}
              </div>
              <div className="truncate text-[10.5px] leading-4 text-muted-foreground">
                {t.simpleColumnsCount.replace("{count}", String(headers.length))}
                {" · "}
                {t.simplePreviewRows.replace(
                  "{count}",
                  String(Math.min(rows.length, 16)),
                )}
              </div>
            </div>
            <button
              type="button"
              onClick={onOpenFile}
              className="shrink-0 rounded px-1 text-[11px] text-muted-foreground transition-colors hover:text-foreground"
            >
              {t.simpleChangeFile}
            </button>
          </header>

          {steps.length === 0 ? (
            <ScrollArea
              type="auto"
              className="min-h-0 flex-1"
              hideHorizontalScrollbar
              blockContent
              viewportClassName="[&>div]:min-h-full"
            >
            <div className="flex min-h-full flex-col justify-center px-6 pb-8">
              <h2 className="text-[15px] font-medium leading-[22px] text-foreground">
                {t.simpleEmptyTitle}
              </h2>
              <p className="mb-4 mt-1 text-[11.5px] leading-[17px] text-muted-foreground">
                {t.simpleEmptyHint}
              </p>
              <div className="border-t border-border-soft">
                <SuggestRow
                  icon={Filter}
                  label={t.simpleSuggestFilter}
                  example={t.simpleSuggestFilterEg}
                  onClick={(event) => quickFromEvent("filter", event)}
                />
                <SuggestRow
                  icon={ArrowDownUp}
                  label={t.simpleSuggestSort}
                  example={t.simpleSuggestSortEg}
                  onClick={(event) => quickFromEvent("sort", event)}
                />
                <SuggestRow
                  icon={Sigma}
                  label={t.simpleSuggestGroup}
                  example={t.simpleSuggestGroupEg}
                  onClick={(event) => quickFromEvent("groupby", event)}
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
              {headers.length > 0 && (
                <div className="mt-5 border-t border-border-soft pt-3.5">
                  <div className="mb-1.5 flex items-center gap-1.5 text-[10px] text-muted-foreground">
                    {t.simpleFields}
                    <span className="font-mono tabular-nums">
                      {headers.length}
                    </span>
                  </div>
                  <div className="grid grid-cols-3 gap-x-3">
                    {headers.map((header, index) => (
                      <span
                        key={`${header}-${index}`}
                        className="flex h-6 items-center truncate border-b border-border-soft text-[11px] text-foreground/80"
                        title={header}
                      >
                        {header}
                      </span>
                    ))}
                  </div>
                </div>
              )}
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
                  const detail =
                    desc.detail || (desc.all ? t.simpleAllColumns : "");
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
                        "group relative grid min-h-[76px] cursor-pointer grid-cols-[48px_minmax(0,1fr)_32px] items-center pr-5",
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

          <footer className="flex h-11 flex-none items-center gap-2 border-t border-border px-4 text-[10px] text-muted-foreground">
            <span className="truncate">{t.simpleFooterOrder}</span>
            {steps.length > 0 ? (
              <button
                type="button"
                data-simple-add-step
                onClick={(event) => openMenuAt(event.currentTarget)}
                className="ml-auto flex h-7 shrink-0 items-center gap-1.5 rounded-md px-2 text-[11px] font-medium text-foreground/70 transition-colors hover:bg-foreground/5 hover:text-foreground"
              >
                <Plus className="h-3.5 w-3.5" />
                {t.simpleAddStep}
              </button>
            ) : (
              <span className="ml-auto hidden shrink-0 md:inline">
                {t.simpleFooterAdvanced}
              </span>
            )}
          </footer>
        </section>

        {/* Input preview */}
        <aside className="flex h-full min-w-0 flex-1 flex-col overflow-hidden rounded-xl border border-border bg-card shadow-[0_12px_30px_-22px_rgba(0,0,0,0.25)]">
          <header className="flex h-14 flex-none items-center gap-2.5 border-b border-border px-5">
            <span className="text-[12.5px] font-medium text-foreground">
              {t.simpleDataPreview}
            </span>
            <span className="h-3 w-px bg-border" aria-hidden="true" />
            <span className="font-mono text-[10px] tabular-nums text-muted-foreground">
              {meta}
            </span>
          </header>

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

          <footer className="flex h-9 flex-none items-center gap-2 border-t border-border-soft px-5 text-[10px] text-muted-foreground">
            <span className="truncate">{footerLeft}</span>
          </footer>
        </aside>
      </div>

      {/* Action bar */}
      <footer className="flex h-14 flex-none items-center gap-3 border-t border-border bg-card px-6">
        <div className="flex min-w-0 items-center gap-2 text-[11px] text-foreground/80">
          <span
            className={cn(
              "h-1.5 w-1.5 flex-none rounded-full",
              status.tone === "warning" && "bg-warning",
              status.tone === "idle" && "bg-muted-foreground/40",
            )}
            aria-hidden="true"
          />
          <span className="truncate" title={status.text}>
            {status.text}
          </span>
        </div>
        <div className="ml-auto flex flex-none items-center gap-3">
          <button
            type="button"
            disabled={!lastExecutable || isExecuting || !onRunAndExport}
            onClick={() => lastExecutable && onRunAndExport && setExportOpen(true)}
            className="h-8 rounded-md bg-primary px-4 text-[11.5px] font-medium text-primary-foreground transition-colors hover:bg-primary/90 disabled:pointer-events-none disabled:opacity-40"
          >
            {t.simpleRunAndExport}
          </button>
        </div>
      </footer>

      {exportOpen && lastExecutable && onRunAndExport && (
        <SimpleExportDialog
          defaultDelimiter={exportDelimiter}
          defaultPath={defaultExportPath}
          onClose={() => setExportOpen(false)}
          onSubmit={(options) => {
            setExportOpen(false);
            onRunAndExport({ stepId: lastExecutable.id, ...options });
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