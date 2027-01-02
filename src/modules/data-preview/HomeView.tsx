import React, {
  useState,
  useCallback,
  useEffect,
  useMemo,
  useRef,
} from "react";
import { ReactFlowProvider } from "reactflow";
import { ScrollArea, ScrollBar } from "@/components/ui/ScrollArea";
import { X, Square } from "lucide-react";
import {
  PipelineStep,
  PipelineEdge,
  XanCommand,
  PipelineTab,
  DelimiterMode,
  DelimiterSource,
  TabularFormat,
} from "@/types/xan";
import { xanCommands } from "@/data/commands";
import { useLanguage } from "@/i18n";
import {
  CommandDialog,
  CommandDialogState,
} from "@/modules/dialogs/command/CommandDialog";
import { QuickActionDialog } from "@/modules/dialogs/quick/QuickActionDialog";
import {
  buildInstantColumnAction,
  isInstantColumnAction,
  type InstantColumnActionKind,
} from "@/modules/dialogs/quick/lib/instantColumnAction";
import type {
  QuickActionRequest,
  QuickBuildResult,
  QuickDraft,
} from "@/modules/dialogs/quick/types";
import { FlowPanel, type StepMoveApi } from "@/modules/pipeline/FlowPanel";
import { SimpleWorkspace } from "@/modules/simple-mode/SimpleWorkspace";
import type { SimpleExportRequest } from "@/modules/simple-mode/lib/simpleExport";
import type { SimpleExportFormat } from "@/types/xan";
import { draftFromStep } from "@/modules/simple-mode/lib/draftFromStep";
import {
  buildSimpleEdges,
  isLinearChain,
  isSimpleChain,
} from "@/modules/simple-mode/lib/simpleEdges";
import type { ViewMode } from "@/hooks/useViewMode";
import { FirstStepGuide } from "@/components/onboarding/FirstStepGuide";
import { RunTimer } from "@/components/ui/RunTimer";
import {
  EmptyState,
  RecentFile,
  type EmptyStateTasks,
  type RecentFlow,
} from "@/modules/data-preview/EmptyState";
interface HomeViewProps {
  tabs: PipelineTab[];
  selectedTabId: string;
  viewMode?: ViewMode;
  onRunAndExport?: (
    request: SimpleExportRequest,
  ) => Promise<string | null> | void;
  simpleExportFormat?: SimpleExportFormat;
  simpleExportDelimiter?: string;
  onOpenExportFolder?: (path: string) => void;
  isSimpleExporting?: boolean;
  onCancelSimpleExport?: () => void;
  onTabChange: (tabId: string) => void;
  onRemoveTab: (tabId: string) => void;
  onRenameTab: (tabId: string, name: string) => void;
  onAddCommand: (
    command: XanCommand,
    initialParameters?: Record<string, any>,
    alias?: string,
    autoConnect?: boolean,
    simpleDraft?: Record<string, unknown>,
    insertAfterStepId?: string,
  ) => void;
  onStepClick?: (step: PipelineStep) => void;
  onStepUpdate?: (
    stepId: string,
    parameters: Record<string, any>,
    simpleDraft?: Record<string, unknown>,
    commandType?: string,
  ) => void;
  onStepAliasUpdate?: (stepId: string, alias: string) => void;
  onStepDelete?: (stepId: string | string[], extraEdgeIds?: string[]) => void;
  onSimpleReorder?: (fromIndex: number, toIndex: number) => void;
  onSimpleDuplicateStep?: (step: PipelineStep) => void;
  onPipelineReorder?: (tabId: string, newPipeline: PipelineStep[]) => void;
  onTableDelete?: () => void;
  selectedStepId?: string;
  onEdgesChange?: (tabId: string, edges: PipelineEdge[]) => void;
  onInputPositionChange?: (
    tabId: string,
    position: { x: number; y: number },
  ) => void;
  onOpenFile?: () => void;
  onImportPipeline?: () => void;
  onOpenUrl?: (url: string) => void;
  /** Landing task cards (design 097 §5.2) - each opens a real tool dialog. */
  tasks?: EmptyStateTasks;
  branchProgress?: {
    current: number;
    total: number;
    name: string;
    status: "executing" | "completed" | "error";
  } | null;
  /** Step states of the current run, projected onto the canvas (design 086). */
  executionStates?: Record<string, import("@/types/execution").StepExecutionStatus>;
  showProgressBar?: boolean;
  isExecuting?: boolean;
  /** Per-tab run state, used for the tab-strip badges (design 028 §5.4). */
  tabRuns?: Record<string, import("@/types/execution").RunSession>;
  /** Tabs other than the current one still running - shown as a weak hint. */
  otherRunningCount?: number;
  onCancelExecution?: () => void;
  recentFiles?: RecentFile[];
  onOpenRecentFile?: (filePath: string) => void;
  /** Saved flows shown on the empty landing page (design 097 §7.4). */
  recentFlows?: RecentFlow[];
  onOpenFlow?: (flowId: string) => void;
  reactFlowInstanceRef?: React.RefObject<any>;
  doubleClickFitView?: boolean;
  onSavePipeline?: () => void;
  onSaveIntermediate?: (stepId: string) => void;
  /** Run this step and everything downstream on an exported CSV (design 078). */
  onRunFromStep?: (stepId: string) => void;
  pipelineSavedAt?: number;
  /** Delimiter the selected tab's input file. */
  delimiter?: string;
  delimiterMode?: DelimiterMode;
  delimiterSource?: DelimiterSource;
  delimiterConfidence?: "high" | "low" | "none";
  /** Input file format; non-CSV inputs show a read-only badge. */
  inputFormat?: TabularFormat;
  /** Chosen table when the input is a `.duckdb` file. */
  sourceTable?: string;
  onDelimiterChange?: (mode: DelimiterMode) => void;
  /** Hide canvas chrome while a workspace view (e.g. CSV diff) covers it. */
  hideCanvasStatus?: boolean;
  /** First-run guide card over the canvas. */
  showOnboardingGuide?: boolean;
  /** xan command count, shown in the guide card's add-step line. */
  commandCount?: number;
  /** Open the menu-bar command field - the single "add an operation" entry. */
  onOpenCommandSearch?: () => void;
  /** Per-command docs from the command form header (design 074). */
  onShowCommandHelp?: (commandName: string) => void;
  onOpenAIPanel?: () => void;
  /** Load the built-in sample data + demo pipeline. */
  onLoadDemo?: () => void;
  onDismissOnboardingGuide?: () => void;
  /** Caption shown while the sample pipeline reveals itself step by step. */
  demoReveal?: {
    caption: string;
    step?: { index: number; total: number };
  } | null;
  /** Advance the reveal one step, then run it (click-driven). */
  onAdvanceDemoReveal?: () => void;
  onSkipDemoReveal?: () => void;
}

export const HomeView = React.memo(function HomeView({
  tabs,
  selectedTabId,
  viewMode = "advanced",
  onRunAndExport,
  simpleExportFormat = "csv",
  simpleExportDelimiter = "auto",
  onOpenExportFolder,
  isSimpleExporting = false,
  onCancelSimpleExport,
  onTabChange,
  onRemoveTab,
  onRenameTab,
  onAddCommand,
  onStepClick,
  onStepUpdate,
  onStepAliasUpdate,
  onStepDelete,
  onSimpleReorder,
  onSimpleDuplicateStep,
  onPipelineReorder,
  onTableDelete,
  selectedStepId,
  onEdgesChange,
  onInputPositionChange,
  onOpenFile,
  onImportPipeline,
  onOpenUrl,
  tasks,
  branchProgress,
  executionStates,
  showProgressBar,
  recentFiles = [],
  onOpenRecentFile,
  recentFlows = [],
  onOpenFlow,
  reactFlowInstanceRef,
  isExecuting = false,
  tabRuns = {},
  otherRunningCount = 0,
  onCancelExecution,
  doubleClickFitView = true,
  onSavePipeline,
  onSaveIntermediate,
  onRunFromStep,
  pipelineSavedAt,
  delimiter,
  delimiterMode,
  delimiterSource,
  delimiterConfidence,
  inputFormat,
  sourceTable,
  onDelimiterChange,
  hideCanvasStatus = false,
  showOnboardingGuide = false,
  commandCount = 0,
  onOpenCommandSearch,
  onShowCommandHelp,
  onOpenAIPanel,
  onLoadDemo,
  onDismissOnboardingGuide,
  demoReveal,
  onAdvanceDemoReveal,
  onSkipDemoReveal,
}: HomeViewProps) {
  const { t } = useLanguage();
  const [columnWidths, _setColumnWidths] = useState<Record<number, number>>({});
  const [quickAction, setQuickAction] = useState<QuickActionRequest | null>(
    null,
  );

  const [commandDialog, setCommandDialog] = useState<CommandDialogState | null>(
    null,
  );
  /** Canvas handle for dragging a step by the parameter popover's title bar. */
  const stepMoveApiRef = useRef<StepMoveApi | null>(null);
  const [editingTabId, setEditingTabId] = useState<string | null>(null);
  const [editingTabName, setEditingTabName] = useState<string>("");
  const [renamedColumns, setRenamedColumns] = useState<Record<number, string>>(
    {},
  );

  const currentTab = tabs.find((tab) => tab.id === selectedTabId);
  const currentRun = tabRuns[selectedTabId];
  /** Show the readout while running, and the frozen duration while the pill lingers. */
  const showPillTimer =
    !!branchProgress &&
    (branchProgress.status === "executing" ||
      currentRun?.durationMs !== undefined);
  /** Success lingers for 2.5s, then the readout and rail fade away; errors stay. */
  const [runReadoutDismissed, setRunReadoutDismissed] = useState(false);
  useEffect(() => {
    if (branchProgress?.status !== "completed") {
      setRunReadoutDismissed(false);
      return;
    }
    const timer = window.setTimeout(() => setRunReadoutDismissed(true), 2500);
    return () => window.clearTimeout(timer);
  }, [branchProgress?.status, selectedTabId]);
  const showRunReadout =
    !!showProgressBar &&
    !!branchProgress &&
    !(branchProgress.status === "completed" && runReadoutDismissed);
  const runFillRatio = branchProgress
    ? Math.min(
        1,
        Math.max(0, branchProgress.current / Math.max(1, branchProgress.total)),
      )
    : 0;
  const data = currentTab?.data || [];
  const headers = currentTab?.headers || [];
  const displayHeaders = headers.map((header, index) =>
    renamedColumns[index] !== undefined ? renamedColumns[index] : header,
  );
  const pipeline = useMemo(
    () => currentTab?.pipeline || [],
    [currentTab?.pipeline],
  );
  const inputFile = currentTab?.inputFile || "";
  const inputFileName = inputFile
    ? inputFile.split(/[/\\]/).pop() || inputFile
    : undefined;
  const edges = useMemo(
    () => currentTab?.edges || [],
    [currentTab?.edges],
  );
  const inputPosition = currentTab?.inputPosition;

  /**
   * Simple mode is one straight branch (design 089). Pipelines created before
   * auto-wiring, or only partially wired by an old action, are repaired once
   * on entering simple mode. An intentionally branched advanced graph is left
   * untouched: its next edge is not a prefix of the linear chain.
   */
  useEffect(() => {
    if (viewMode !== "simple" || !selectedTabId || !onEdgesChange) return;
    if (pipeline.length < 2 || isSimpleChain(pipeline, edges)) return;
    if (edges.length > 0 && !isLinearChain(pipeline, edges)) return;
    onEdgesChange(selectedTabId, buildSimpleEdges(pipeline));
  }, [viewMode, selectedTabId, pipeline, edges, onEdgesChange]);

  /**
   * Right-click quick actions: FlowPanel reports the clicked column, transform
   * kind and pointer position. Column actions that need no guided form run here
   * immediately; everything else opens the floating dialog.
   */
  const handleQuickAction = useCallback(
    (request: QuickActionRequest) => {
      const col = request.col;
      const column = col !== undefined ? request.headers[col] : undefined;

      if (col !== undefined && column) {
        if (request.kind === "copy-column-name") {
          void navigator.clipboard?.writeText(column).catch(() => {});
          return;
        }
        if (request.kind === "copy-column") {
          const text = data.map((row) => row[col] ?? "").join("\n");
          void navigator.clipboard?.writeText(text).catch(() => {});
          return;
        }
        if (isInstantColumnAction(request.kind)) {
          const built = buildInstantColumnAction(request.kind, column);
          const command = built
            ? xanCommands.find((cmd) => cmd.id === built.type)
            : undefined;
          if (built && command) {
            const labels: Record<InstantColumnActionKind, string> = {
              "search-empty": t.onlyEmptyAction,
              "search-non-empty": t.excludeEmptyAction,
              "blank-column": t.blankDownAction,
              "drop-column": t.deleteColumnAction,
              "keep-column": t.keepOnlyColumnAction,
            };
            onAddCommand(
              command,
              built.params,
              `${labels[request.kind]} · ${column}`,
            );
          }
          return;
        }
      }

      setQuickAction(request);
    },
    [data, onAddCommand, t],
  );

  const handleQuickApply = useCallback(
    (result: QuickBuildResult, draft: QuickDraft) => {
      const command = xanCommands.find((cmd) => cmd.id === result.type);
      const simpleDraft = draft as unknown as Record<string, unknown>;
      if (command) {
        if (quickAction?.stepId) {
          onStepUpdate?.(
            quickAction.stepId,
            result.params,
            simpleDraft,
            result.type,
          );
        } else {
          onAddCommand(
            command,
            result.params,
            result.alias,
            undefined,
            viewMode === "simple" ? simpleDraft : undefined,
            viewMode === "simple" ? quickAction?.insertAfterStepId : undefined,
          );
        }
      }
      setQuickAction(null);
    },
    [onAddCommand, onStepUpdate, quickAction, viewMode],
  );

  /** Hand the guided draft over to the full parameter form. */
  const handleQuickAdvanced = useCallback(
    (result: QuickBuildResult) => {
      const editingId = quickAction?.stepId;
      setQuickAction(null);
      setCommandDialog({
        type: result.type,
        params: result.params,
        ...(editingId ? { isUpdate: true, stepId: editingId } : {}),
        ...(!editingId && quickAction?.insertAfterStepId
          ? { insertAfterStepId: quickAction.insertAfterStepId }
          : {}),
      });
    },
    [quickAction],
  );

  /**
   * Simple-mode row click. Steps created through a guided form carry its
   * draft, so reopen that same form with the old values. Advanced-created
   * steps (and command-only simple operations) still use the full form.
   */
  const handleSimpleEditStep = useCallback(
    (step: PipelineStep, anchor?: { x: number; y: number }) => {
      const draft = step.simpleDraft ?? draftFromStep(step);
      if (viewMode === "simple" && draft && typeof draft.kind === "string") {
        setQuickAction({
          kind: draft.kind as QuickActionRequest["kind"],
          x: anchor?.x ?? window.innerWidth / 2,
          y: anchor?.y ?? window.innerHeight / 2,
          col: 0,
          headers,
          initialDraft: draft as unknown as Record<string, unknown>,
          stepId: step.id,
        });
        return;
      }
      setCommandDialog({
        type: step.command.name as any,
        params: { ...step.parameters },
        isUpdate: true,
        stepId: step.id,
        stepLabel: step.alias || step.command.name,
      });
    },
    [viewMode, headers],
  );

  const handleTableRename = useCallback((col: number, newName: string) => {
    setRenamedColumns((prev) => ({ ...prev, [col]: newName }));
  }, []);

  const handleSaveRenames = useCallback(() => {
    if (onAddCommand) {
      const renameCommand = xanCommands.find((cmd) => cmd.id === "rename");
      if (renameCommand) {
        const columns = headers
          .map((header, index) =>
            renamedColumns[index] !== undefined
              ? renamedColumns[index]
              : header,
          )
          .join(",");
        onAddCommand(renameCommand, { columns });
        setRenamedColumns({});
      }
    }
  }, [renamedColumns, headers, onAddCommand]);

  const handleTableDelete = useCallback(() => {
    if (onTableDelete) {
      onTableDelete();
    }
  }, [onTableDelete]);

  if (!inputFile && pipeline.length === 0) {
    return (
      <EmptyState
        onOpenFile={onOpenFile}
        onImportPipeline={onImportPipeline}
        onLoadDemo={onLoadDemo}
        onOpenUrl={onOpenUrl}
        recentFiles={recentFiles}
        onOpenRecentFile={onOpenRecentFile}
        recentFlows={recentFlows}
        onOpenFlow={onOpenFlow}
        tasks={tasks}
      />
    );
  }

  return (
    <ReactFlowProvider>
      <div className="relative h-full min-h-0">
      <div className="absolute inset-0 overflow-hidden">
        {viewMode === "simple" ? (
          <SimpleWorkspace
            tab={currentTab}
            steps={pipeline}
            headers={displayHeaders}
            rows={data}
            inputFileName={inputFileName}
            isExecuting={isExecuting || isSimpleExporting}
            onRunAndExport={onRunAndExport}
            onOpenExportFolder={onOpenExportFolder}
            onCancel={onCancelSimpleExport}
            exportDelimiter={delimiter || ","}
            exportFormat={simpleExportFormat}
            exportDelimiterPreference={simpleExportDelimiter}
            onAddQuick={handleQuickAction}
            onOpenCommand={setCommandDialog}
            onEditStep={handleSimpleEditStep}
            onDeleteStep={(stepId) => onStepDelete?.(stepId)}
            onReorderStep={onSimpleReorder}
            onDuplicateStep={onSimpleDuplicateStep}
          />
        ) : (
          <FlowPanel
          steps={pipeline}
          headers={displayHeaders}
          rows={data}
          columnWidths={columnWidths}
          inputFileName={inputFileName}
          onStepsChange={(newPipeline) => {
            if (onPipelineReorder && selectedTabId) {
              onPipelineReorder(selectedTabId, newPipeline);
            }
          }}
          onStepClick={(s) => {
            if (onStepClick) {
              onStepClick(s);
            }
            setCommandDialog({
              type: s.command.name as any,
              params: { ...s.parameters },
              isUpdate: true,
              stepId: s.id,
              stepLabel: s.alias || s.command.name,
            });
          }}
          onStepAliasUpdate={onStepAliasUpdate || (() => {})}
          onStepRemove={onStepDelete || (() => {})}
          onQuickAction={handleQuickAction}
          onTableRename={handleTableRename}
          onSave={handleSaveRenames}
          onTableDelete={handleTableDelete}
          selectedStepId={selectedStepId}
          executionStates={executionStates}
          savedEdges={edges}
          savedInputPosition={inputPosition}
          reactFlowInstanceRef={reactFlowInstanceRef}
          stepMoveApiRef={stepMoveApiRef}
          onEdgesChange={(edges) => {
            if (onEdgesChange && selectedTabId) {
              onEdgesChange(selectedTabId, edges);
            }
          }}
          onInputPositionChange={(position) => {
            if (onInputPositionChange && selectedTabId) {
              onInputPositionChange(selectedTabId, position);
            }
          }}
          pipelineSavedAt={pipelineSavedAt}
          doubleClickFitView={doubleClickFitView}
          onSavePipeline={onSavePipeline}
          onSaveIntermediate={onSaveIntermediate}
          onRunFromStep={onRunFromStep}
          delimiter={delimiter}
          delimiterMode={delimiterMode}
          delimiterSource={delimiterSource}
          delimiterConfidence={delimiterConfidence}
          inputFormat={inputFormat}
          sourceTable={sourceTable}
          onDelimiterChange={onDelimiterChange}
          hideStatusIndicator={hideCanvasStatus}
        />
        )}
      </div>

      {/* First-run guide (design 027 §4.2). Rendered here rather than inside
          FlowPanel so no canvas gesture code is touched. */}
      <FirstStepGuide
        showGuide={viewMode === "advanced" && showOnboardingGuide}
        commandCount={commandCount}
        reveal={demoReveal}
        onAdvanceReveal={onAdvanceDemoReveal}
        onSkipReveal={onSkipDemoReveal}
        onAddStep={() => onOpenCommandSearch?.()}
        onAskAi={() => onOpenAIPanel?.()}
        onSeeExample={() => onLoadDemo?.()}
        onDismissGuide={() => onDismissOnboardingGuide?.()}
      />

      {showRunReadout && branchProgress && (
        <div className="pointer-events-none absolute left-0 right-0 top-9 z-10 h-[2px] overflow-hidden bg-border/40">
          {/* The same rule the Execute button's underline uses (`.run-rail-sweep`
              shares its declaration), painted behind the fill so it only shows
              in the unfinished part. */}
          {branchProgress.status === "executing" && (
            <span className="run-rail-sweep" />
          )}
          <div
            className={`relative h-full origin-left transition-transform duration-200 ${
              branchProgress.status === "completed"
                ? "bg-success"
                : branchProgress.status === "error"
                  ? "bg-danger"
                  : "bg-info"
            }`}
            style={{ transform: `scaleX(${runFillRatio})` }}
          />
        </div>
      )}

      <div
        className="absolute left-2 right-2 top-9 z-10"
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="flex h-9 items-start px-1.5 pt-1">
          <ScrollArea className="h-full min-w-0 flex-1">
            <div className="flex items-center gap-1 pr-4">
              {tabs.map((tab) => (
                <div
                  key={tab.id}
                  className={`flex h-6 max-w-[220px] shrink-0 cursor-default items-center gap-1.5 rounded pl-[9px] pr-1 text-xs transition-colors duration-150 ${
                    selectedTabId === tab.id
                      ? "tab-selected border border-transparent text-brand font-medium"
                      : "text-muted-foreground hover:bg-accent/50 hover:text-foreground border border-transparent"
                  }`}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    setEditingTabId(tab.id);
                    setEditingTabName(tab.name);
                  }}
                >
                  {editingTabId === tab.id ? (
                    <input
                      type="text"
                      value={editingTabName}
                      onChange={(e) => setEditingTabName(e.target.value)}
                      onBlur={() => {
                        if (editingTabName.trim()) {
                          onRenameTab(tab.id, editingTabName.trim());
                        }
                        setEditingTabId(null);
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          if (editingTabName.trim()) {
                            onRenameTab(tab.id, editingTabName.trim());
                          }
                          setEditingTabId(null);
                        } else if (e.key === "Escape") {
                          setEditingTabId(null);
                        }
                      }}
                      className="h-[22px] w-[120px] shrink-0 rounded border border-brand-border bg-background px-1.5 text-xs leading-[20px] focus:outline-none focus:ring-1 focus:ring-primary/50"
                      autoFocus
                    />
                  ) : (
                    <button
                      onClick={() => onTabChange(tab.id)}
                      className="min-w-0 max-w-[150px] truncate text-left text-xs leading-[18px]"
                    >
                      {tab.name}
                    </button>
                  )}
                  {/* Run state badge: running / needs-input / finished. Informational only - it never disables the tab. */}
                  {(() => {
                    const run = tabRuns[tab.id];
                    if (!run) return null;
                    if (run.state === "queued") {
                      return (
                        <span className="tab-badge rounded-full bg-muted px-1.5 text-[10px] font-medium text-muted-foreground">
                          {t.runStateQueued}
                        </span>
                      );
                    }
                    if (run.state === "running") {
                      return (
                        <span className="tab-badge flex items-center gap-0.5 rounded-full bg-primary/10 px-1.5 text-[10px] font-medium text-primary">
                          <span className="h-1.5 w-1.5 animate-spin rounded-full border border-current border-t-transparent" />
                          {t.executing}
                        </span>
                      );
                    }
                    if (run.state === "preparing") {
                      return (
                        <span className="tab-badge rounded-full bg-warning-soft px-1.5 text-[10px] font-medium text-warning">
                          {t.runStatePending}
                        </span>
                      );
                    }
                    if (run.state === "done" || run.state === "error") {
                      return (
                        <span
                          className={`tab-badge rounded-full px-1.5 text-[10px] font-medium ${
                            run.state === "done"
                              ? "bg-success-soft text-success"
                              : "bg-destructive/10 text-destructive"
                          }`}
                        >
                          {run.state === "done"
                            ? t.runStateDone
                            : t.runStateFailed}
                        </span>
                      );
                    }
                    return null;
                  })()}
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemoveTab(tab.id);
                    }}
                    aria-label={t.close}
                    className="flex h-5 w-5 flex-none items-center justify-center rounded text-muted-foreground/50 transition-colors duration-150 hover:text-foreground"
                  >
                    <X className="h-3.5 w-3.5" strokeWidth={1.5} />
                  </button>
                </div>
              ))}
            </div>
            <ScrollBar orientation="horizontal" />
          </ScrollArea>

          {((showRunReadout && branchProgress) || otherRunningCount > 0) && (
            <div className="ml-2 flex h-6 flex-none items-center gap-2 whitespace-nowrap pl-3 text-[10.5px] text-muted-foreground">
{viewMode === "advanced" && showRunReadout && branchProgress && (
                <>
                  <span className="font-mono text-[10px] tabular-nums">
                    {t.branchProgress} {branchProgress.current}/
                    {branchProgress.total}
                  </span>
                  <span
                    className={`flex h-[18px] max-w-[186px] items-center gap-1 rounded px-1.5 text-[10px] font-medium ${
                      branchProgress.status === "completed"
                        ? "bg-success-soft text-success"
                        : branchProgress.status === "executing"
                          ? "bg-info-soft text-info"
                          : "bg-danger-soft text-danger"
                    }`}
                  >
                    {branchProgress.status === "executing" && (
                      <span className="h-2 w-2 flex-none animate-spin rounded-full border-[1.5px] border-current border-t-transparent" />
                    )}
                    {branchProgress.status === "completed" && (
                      <svg
                        className="h-2.5 w-2.5 flex-none"
                        fill="none"
                        viewBox="0 0 24 24"
                        stroke="currentColor"
                      >
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth={3}
                          d="M5 13l4 4L19 7"
                        />
                      </svg>
                    )}
                    {branchProgress.status === "error" && (
                      <svg
                        className="h-2.5 w-2.5 flex-none"
                        fill="none"
                        viewBox="0 0 24 24"
                        stroke="currentColor"
                      >
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth={3}
                          d="M6 18L18 6M6 6l12 12"
                        />
                      </svg>
                    )}
                    <span className="truncate">{branchProgress.name}</span>
                  </span>
                  {showPillTimer && (
                    <>
                      <span className="h-3 w-px flex-none bg-border" />
                      <RunTimer
                        running={branchProgress.status === "executing"}
                        startedAt={currentRun?.executingStartedAt}
                        frozenMs={currentRun?.durationMs}
                      />
                    </>
                  )}
                  {isExecuting && onCancelExecution && (
                    <>
                      <span className="h-3 w-px flex-none bg-border" />
                      <button
                        onClick={onCancelExecution}
                        className="flex h-5 items-center gap-1 rounded px-1.5 text-[10px] font-medium text-danger transition-colors hover:bg-danger-soft"
                      >
                        <Square className="h-2.5 w-2.5" />
                        {t.cancelExecution}
                      </button>
                    </>
                  )}
                </>
              )}
              {otherRunningCount > 0 && (
                <span className="text-[9.5px] text-muted-foreground/60">
                  {t.otherTabsRunning.replace(
                    "{count}",
                    String(otherRunningCount),
                  )}
                </span>
              )}
            </div>
          )}
        </div>
      </div>

      {quickAction && (
        <QuickActionDialog
          request={quickAction}
          onApply={handleQuickApply}
          onAdvanced={handleQuickAdvanced}
          onClose={() => setQuickAction(null)}
        />
      )}

      {/* Design 081 · B: parameter popover anchored to the clicked step card. */}
      {commandDialog && (
        <CommandDialog
          commandDialog={commandDialog}
          onAddCommand={(command, params) =>
            onAddCommand(
              command,
              params,
              undefined,
              undefined,
              undefined,
              viewMode === "simple"
                ? commandDialog.insertAfterStepId
                : undefined,
            )
          }
          onStepUpdate={onStepUpdate}
          setCommandDialog={setCommandDialog}
          headers={headers}
          sourceTable={sourceTable}
          onShowHelp={onShowCommandHelp}
          stepMoveApiRef={stepMoveApiRef}
        />
      )}
      </div>
    </ReactFlowProvider>
  );
});
