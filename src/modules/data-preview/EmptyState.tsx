import type { ComponentType } from "react";
import {
  ArrowLeftRight,
  ArrowUpRight,
  FileSpreadsheet,
  GitCompareArrows,
  Layers,
  Scissors,
  Search,
  Upload,
} from "lucide-react";

import { GithubIcon } from "@/components/ui/GithubIcon";
import { Button } from "@/components/ui/Button";
import { ScrollArea } from "@/components/ui/ScrollArea";
import { useLanguage } from "@/i18n";
import { formatShortDateTime } from "@/utils/format";

export interface RecentFile {
  path: string;
  name: string;
  openedAt: string;
}

export interface RecentFlow {
  id: string;
  name: string;
  updated: string;
  stepCount: number;
}

export interface EmptyStateTasks {
  mergeCsv?: () => void;
  mergeExcel?: () => void;
  batchSearch?: () => void;
  convertFormat?: () => void;
  diffCsv?: () => void;
  splitBadRows?: () => void;
}

interface EmptyStateProps {
  onOpenFile?: () => void;
  onImportPipeline?: () => void;
  onLoadDemo?: () => void;
  onOpenUrl?: (url: string) => void;
  recentFiles?: RecentFile[];
  onOpenRecentFile?: (filePath: string) => void;
  recentFlows?: RecentFlow[];
  /** Apply a saved flow to a newly picked file (design 097 §7.4). */
  onOpenFlow?: (flowId: string) => void;
  tasks?: EmptyStateTasks;
}

const GITHUB_URL = "https://github.com/tansen87/easy-csv";
const MAX_RECENT_FILES = 5;

/**
 * The landing page shown before any file is open (design 032, reworked by 097).
 *
 * Top: a drop zone with the two entry actions. Below: task cards that each
 * open an existing tool, so every card has a working path to an output. No card
 * is shown for a task that has no callback wired.
 */

type TaskId = keyof EmptyStateTasks;

export const TASK_DEFS: {
  id: TaskId;
  icon: ComponentType<{ className?: string }>;
  titleKey:
    | "emptyTaskMerge"
    | "mergeExcel"
    | "emptyTaskBatchSearch"
    | "emptyTaskConvert"
    | "emptyTaskDiff"
    | "emptyTaskSplitBadRows";
  descKey:
    | "emptyTaskMergeDesc"
    | "mergeExcelHint"
    | "emptyTaskBatchSearchDesc"
    | "emptyTaskConvertDesc"
    | "emptyTaskDiffDesc"
    | "emptyTaskSplitBadRowsDesc";
}[] = [
  { id: "mergeCsv", icon: Layers, titleKey: "emptyTaskMerge", descKey: "emptyTaskMergeDesc" },
  { id: "mergeExcel", icon: FileSpreadsheet, titleKey: "mergeExcel", descKey: "mergeExcelHint" },
  { id: "batchSearch", icon: Search, titleKey: "emptyTaskBatchSearch", descKey: "emptyTaskBatchSearchDesc" },
  { id: "convertFormat", icon: ArrowLeftRight, titleKey: "emptyTaskConvert", descKey: "emptyTaskConvertDesc" },
  { id: "diffCsv", icon: GitCompareArrows, titleKey: "emptyTaskDiff", descKey: "emptyTaskDiffDesc" },
  { id: "splitBadRows", icon: Scissors, titleKey: "emptyTaskSplitBadRows", descKey: "emptyTaskSplitBadRowsDesc" },
];

const SHEET_COLUMNS = ["A", "B", "C", "D", "E", "F", "G", "H"];

/**
 * Landing page shown before a file is open (design 032, reworked by 097).
 *
 * Composed like a sheet on a warm desk: a dropped-file sheet with ledger
 * markings on the left, common tasks as a compact numbered index on the
 * right, and recent files/flows beneath.
 */
export function EmptyState({
  onOpenFile,
  onImportPipeline,
  onLoadDemo,
  onOpenUrl,
  recentFiles = [],
  onOpenRecentFile,
  recentFlows = [],
  onOpenFlow,
  tasks = {},
}: EmptyStateProps) {
  const { t } = useLanguage();
  const visibleTasks = TASK_DEFS.filter((task) => Boolean(tasks[task.id]));
  const hasRecent = recentFiles.length > 0 || recentFlows.length > 0;

  return (
    <div
      className="relative flex h-full min-h-0 flex-col bg-[var(--canvas-bg)]"
      onContextMenu={(e) => e.preventDefault()}
    >
      <ScrollArea
        className="min-h-0 flex-1"
        hideHorizontalScrollbar
        viewportClassName="[&>div]:h-full!"
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="mx-auto flex min-h-full w-full max-w-[1160px] flex-col justify-center px-6 py-10 lg:px-10 lg:py-12">
          <div
            className={`animate-empty-enter grid items-stretch gap-5 ${
              visibleTasks.length > 0
                ? "lg:grid-cols-[minmax(0,1.6fr)_minmax(300px,0.6fr)]"
                : ""
            }`}
          >
            {/* The sheet: a clean raised surface with quiet ledger marks. */}
            <div className="relative flex min-h-[300px] flex-col overflow-hidden rounded-[16px] border border-border bg-card shadow-[0_1px_3px_rgba(0,0,0,.04)] dark:shadow-none">
              <div className="relative flex h-11 shrink-0 items-center justify-between gap-3 border-b border-paper-rule px-5">
                <span className="shrink-0 font-mono text-[11px] text-muted-foreground">
                  {t.emptyFormats}
                </span>
                <div className="flex flex-wrap items-center justify-end gap-x-3 gap-y-1 text-xs text-muted-foreground">
                  <Button
                    variant="link"
                    size="xs"
                    onClick={onImportPipeline}
                    className="h-auto gap-1.5 px-0 text-xs font-normal text-muted-foreground hover:text-foreground hover:no-underline"
                  >
                    {t.emptyImportFlow}
                  </Button>
                  <span className="h-3 w-px bg-border" />
                  <Button
                    variant="link"
                    size="xs"
                    onClick={() => onOpenUrl?.(GITHUB_URL)}
                    className="h-auto gap-1.5 px-0 text-xs font-normal text-muted-foreground hover:text-foreground hover:no-underline"
                  >
                    <GithubIcon className="size-3.5" />
                    {t.starOnGitHub}
                  </Button>
                </div>
              </div>

              <div className="relative flex flex-1 flex-col justify-center px-6 py-8 sm:px-8 lg:px-10">
                <h1 className="text-[28px] font-medium leading-[1.25] tracking-[-0.015em] text-foreground">
                  {t.emptyTitle}
                </h1>
                <p className="mt-2.5 text-[13px] leading-5 text-muted-foreground">
                  {t.emptySubtitle}
                </p>

                <div className="mt-8 flex flex-wrap items-center gap-3">
                  <Button
                    size="lg"
                    onClick={onOpenFile}
                    className="px-5 text-[13px]"
                  >
                    {t.openFile}
                  </Button>
                  <Button
                    variant="outline"
                    size="lg"
                    onClick={onLoadDemo}
                    className="px-5 text-[13px]"
                  >
                    {t.onboardingSeeExample}
                  </Button>
                </div>

                <p className="mt-5 flex items-center gap-2 font-mono text-[11px] text-muted-foreground">
                  <Upload className="h-3.5 w-3.5" />
                  {t.emptyDropHint}
                </p>
              </div>

              <div
                aria-hidden
                className="relative flex h-8 shrink-0 border-t border-paper-rule font-mono text-[10px] text-muted-foreground/70"
              >
                {SHEET_COLUMNS.map((column) => (
                  <span
                    key={column}
                    className="flex flex-1 items-center justify-center border-r border-paper-rule last:border-r-0"
                  >
                    {column}
                  </span>
                ))}
              </div>
            </div>

            {visibleTasks.length > 0 && (
              <section
                aria-label={t.emptyTasksTitle}
                className="flex flex-col rounded-[16px] border border-border bg-card/80 p-4 lg:p-5"
              >
                  <div>
                    <h2 className="text-xs font-medium text-muted-foreground">
                      {t.emptyTasksTitle}
                    </h2>
                  </div>
                  <div className="mt-2 flex flex-1 flex-col divide-y divide-border/60">
                    {visibleTasks.map((task, index) => (
                      <button
                        key={task.id}
                        type="button"
                        onClick={tasks[task.id]}
                        className="group flex min-h-[48px] w-full items-center gap-3 py-1.5 text-left transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                      >
                        <span className="w-6 shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground/70">
                          {String(index + 1).padStart(2, "0")}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[13px] font-medium leading-5 text-foreground">
                            {t[task.titleKey]}
                          </span>
                          <span className="block truncate text-xs leading-4 text-muted-foreground">
                            {t[task.descKey]}
                          </span>
                        </span>
                        <ArrowUpRight className="h-3.5 w-3.5 shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100" />
                      </button>
                    ))}
                  </div>
                  <p className="mt-3 border-t border-border/60 pt-3 text-[11px] leading-4 text-muted-foreground">
                    {t.emptyTasksMoreHint}
                  </p>
                </section>
              )}
          </div>

          {hasRecent && (
            <div className="mt-4 grid gap-8 border-t border-border pt-3 md:grid-cols-2">
              {recentFiles.length > 0 && (
                <div>
                  <p className="mb-2 text-xs font-medium text-muted-foreground">
                    {t.recentFiles}
                  </p>
                  <div className="flex flex-col">
                    {recentFiles
                      .slice(0, MAX_RECENT_FILES)
                      .map((file, index) => (
                        <button
                          key={file.path}
                          type="button"
                          onClick={() => onOpenRecentFile?.(file.path)}
                          className="grid h-10 w-full grid-cols-[28px_minmax(0,1fr)_auto] items-center gap-2.5 border-b border-border/50 px-1 text-left transition-colors last:border-b-0 hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        >
                          <span className="text-right font-mono text-[11px] tabular-nums text-muted-foreground/70">
                            {String(index + 1).padStart(2, "0")}
                          </span>
                          <span className="min-w-0">
                            <span className="block truncate text-[13px] leading-5 text-foreground">
                              {file.name}
                            </span>
                            <span className="block truncate text-xs leading-4 text-muted-foreground">
                              {file.path}
                            </span>
                          </span>
                          <span className="shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground">
                            {formatShortDateTime(file.openedAt)}
                          </span>
                        </button>
                      ))}
                  </div>
                </div>
              )}
              {recentFlows.length > 0 && (
                <div>
                  <p className="mb-2 text-xs font-medium text-muted-foreground">
                    {t.emptyRecentFlows}
                  </p>
                  <div className="flex flex-col">
                    {recentFlows
                      .slice(0, MAX_RECENT_FILES)
                      .map((flow) => (
                        <button
                          key={flow.id}
                          type="button"
                          onClick={() => onOpenFlow?.(flow.id)}
                          className="flex h-10 w-full items-center gap-2.5 border-b border-border/50 px-1 text-left transition-colors last:border-b-0 hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        >
                          <span className="min-w-0 flex-1 truncate text-[13px] leading-5 text-foreground">
                            {flow.name}
                          </span>
                          <span className="shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground">
                            {flow.stepCount} {t.simpleStepUnit}
                          </span>
                          <span className="shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground">
                            {formatShortDateTime(flow.updated)}
                          </span>
                        </button>
                      ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      </ScrollArea>
    </div>
  );
}
