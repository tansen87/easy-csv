import {
  useState,
  useEffect,
  useCallback,
  useRef,
  useMemo,
  useLayoutEffect,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as openUrl } from "@tauri-apps/plugin-shell";
import {
  open as openDialog,
  save as saveDialog,
} from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { FileClock, NotebookTabs, Command } from "lucide-react";

import { LogPanel } from "@/modules/logs/LogPanel";
import {
  BottomDock,
  type BottomDockTab,
  type BottomDockTabItem,
} from "@/components/layout/BottomDock";
import { ResultMeta, ResultsPanel } from "@/modules/results/ResultsPanel";
import { resultPanelHeight } from "@/modules/results/lib/resultTable";
import { ChartPanel } from "@/modules/data-preview/charts/ChartPanel";
import { SettingsDialog } from "@/components/setting/SettingsDialog";
import { HomeView } from "@/modules/data-preview/HomeView";
import { HelpDialog } from "@/components/help/HelpDialog";
import { getHelpContent } from "@/components/help/HelpContent";
import { UpdateDialog } from "@/modules/dialogs/app/UpdateDialog";
import { AboutDialog } from "@/modules/dialogs/app/AboutDialog";
import { PluginSetupDialog } from "@/modules/plugins";
import { ConfirmDialog } from "@/modules/dialogs/common/ConfirmDialog";
import { PipelineTemplateDialog } from "@/modules/dialogs/file/PipelineTemplateDialog";
import { WorkflowImportDialog } from "@/modules/dialogs/file/WorkflowImportDialog";
import { VariableValuesDialog } from "@/modules/dialogs/common/VariableValuesDialog";
import { ExecutionHistoryDialog } from "@/modules/dialogs/app/ExecutionHistoryDialog";
import { VariablePanel } from "@/modules/variables/VariablePanel";
import { ViewDock } from "@/modules/pipeline/ViewDock";
import { VersionControlPanel } from "@/modules/pipeline/panels/VersionControlPanel";
import { useViewDock } from "@/hooks/useViewDock";
import { ToolRunProvider, useToolRuns } from "@/hooks/useToolRuns";
import { CsvDiffDialog } from "@/modules/dialogs/file/CsvDiffDialog";
import { CsvEncodingDialog } from "@/modules/dialogs/file/CsvEncodingDialog";
import { SeparateCSVDialog } from "@/modules/dialogs/file/SeparateCSVDialog";
import { CleanCharsDialog } from "@/modules/dialogs/file/CleanCharsDialog";
import { DuckdbTableDialog } from "@/modules/dialogs/file/DuckdbTableDialog";
import { SplitLinesDialog } from "@/modules/dialogs/file/SplitLinesDialog";
import { BatchSearchDialog } from "@/modules/dialogs/file/BatchSearchDialog";
import { EnumerateByGroupDialog } from "@/modules/dialogs/file/EnumerateByGroupDialog";
import { CsvToExcelDialog } from "@/modules/dialogs/file/CsvToExcelDialog";
import { ConvertFormatDialog } from "@/modules/dialogs/file/ConvertFormatDialog";
import { CatCsvDialog } from "@/modules/dialogs/file/CatCsvDialog";
import { MergeExcelDialog } from "@/modules/dialogs/file/MergeExcelDialog";
import { DataProfilePanel } from "@/modules/data-preview/DataProfilePanel";
import { AIPanel } from "@/modules/ai/AIPanel";
import { ToastContainer } from "@/components/setting/Toast";
import { useOnboarding, useAutoDismissOnboarding } from "@/hooks/useOnboarding";
import {
  getBuiltinDemoTemplate,
  needsBranchSamples,
  needsSampleData,
  resolveBuiltinSnapshot,
} from "@/data/templates/builtin";
import { type PaletteItem } from "@/modules/logs/lib/paletteTypes";
import { xanCommands } from "@/data/commands";
import { helpDocs, helpDocsZh } from "@/generated/help-docs";
import { MainMenu } from "@/components/menu/MainMenu";
import { ViewModeSwitch } from "@/components/menu/ViewModeSwitch";
import { CommandBar } from "@/modules/logs/CommandBar";
import { FOCUS_STEP_EVENT } from "@/modules/pipeline/hooks/useStepFocus";
import { useWindowDrag, WindowControls } from "@/components/titlebar/TitleBar";
import { WindowResizeHandles } from "@/components/titlebar/WindowResizeHandles";
import { usesCustomTitleBar } from "@/lib/platform";
import { usePipelineTabs } from "@/hooks/usePipelineTabs";
import { useFileOpen } from "@/hooks/fileIO/useFileOpen";
import { useFileSave } from "@/hooks/fileIO/useFileSave";
import { useExecution } from "@/hooks/execution/useExecution";
import { useSaveIntermediate } from "@/hooks/execution/useSaveIntermediate";
import { useRunFromStep } from "@/hooks/execution/useRunFromStep";
import { buildRunPlan } from "@/hooks/execution/buildBranches";
import { RunMeta, RunPanel } from "@/modules/runs/RunPanel";
import type {
  BranchRunState,
  StepExecutionStatus,
  TabBranches,
} from "@/types/execution";
import {
  useAppBootstrap,
  useRunCompletionNotification,
} from "@/hooks/useAppBootstrap";
import { useDialogStack } from "@/hooks/useDialogStack";
import { useLanguage } from "@/i18n";
import { useToast } from "@/hooks/useToast";
import { useLogs } from "@/hooks/useLogs";
import { useUIState } from "@/hooks/useUIState";
import { useViewMode } from "@/hooks/useViewMode";
import { useAppSettings } from "@/hooks/useAppSettings";
import { useTabs } from "@/hooks/useTabs";
import { usePipelineState } from "@/hooks/usePipelineState";
import { usePipelineVersions } from "@/hooks/usePipelineVersions";
import { usePipelineTemplates } from "@/hooks/usePipelineTemplates";
import { useSession } from "@/hooks/useSession";
import { useExecutionHistory } from "@/hooks/useExecutionHistory";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { useShortcuts } from "@/hooks/useShortcuts";
import { useUpdater } from "@/hooks/useUpdater";
import { useRequiredPluginCheck } from "@/hooks/usePluginCatalog";

/** Delay before the silent startup update check, in ms (design 022 §5.4). */
const AUTO_UPDATE_CHECK_DELAY_MS = 5000;
import { formatDateTime } from "@/utils/format";
import {
  hasCheckedUpdateToday,
  markUpdateChecked,
} from "@/utils/autoUpdateSchedule";
import {
  delimiterModeFromSettings,
  settingsPatchForMode,
} from "@/utils/delimiterMode";
import {
  stripStepCommand,
  serializeTabSnapshot,
  deserializeTabSnapshot,
} from "@/utils/session";
import {
  buildWorkflowFile,
  parseWorkflowFile,
  workflowSnapshotFromTab,
  withoutSnapshotData,
  type WorkflowFileEntry,
} from "@/utils/workflowFile";
import {
  buildSimpleEdges,
  insertStepAfter,
  isLinearChain,
  moveStepTo,
} from "@/modules/simple-mode/lib/simpleEdges";
import type { SimpleExportRequest } from "@/modules/simple-mode/lib/simpleExport";
import {
  PipelineStep,
  XanCommand,
  PipelineEdge,
  PipelineVariable,
  PipelineTemplate,
  DelimiterMode,
  DuckdbTableInfo,
} from "@/types/xan";
import { AIConfig, DEFAULT_AI_CONFIG } from "@/services/ai/types";
import { loadAIConfig, saveAIConfig, setAIConfig } from "@/services/ai/index";
import type { UpdateSource } from "@/services/update";

function App() {
  return <AppContent />;
}

function AppContent() {
  const { effectiveLanguage, t } = useLanguage();

  // Match DocCraft: frameless, shadowless transparent window; the rounded
  // shape is clipped purely in CSS on `.app-window`.
  useEffect(() => {
    const win = getCurrentWindow();
    void win.setDecorations(false).catch(() => {});
    void win.setShadow(false).catch(() => {});
  }, []);

  // Toast
  const { toasts, showToast, showToastRef, removeToastRef } = useToast();

  // Logs. The tab-name lookup is filled in once tabs exist; the ref indirection
  // keeps the callback identity stable for useLogs' internal effects.
  const tabNameLookupRef = useRef<(tabId: string) => string | undefined>(
    () => undefined,
  );
  const lookupTabName = useCallback(
    (tabId: string) => tabNameLookupRef.current(tabId),
    [],
  );
  const { logs, addLog, removeLog, clearLogs, refreshRetention } =
    useLogs(lookupTabName);

  // UI visibility state
  const ui = useUIState();
  // Simple / advanced workspace preference (design 089). Both surfaces render
  // the same tab pipeline; this only decides which one is mounted.
  const { viewMode, setViewMode } = useViewMode();
  const isSimpleMode = viewMode === "simple";
  const [isSimpleExporting, setIsSimpleExporting] = useState(false);
  // Stable setters used by effects/callbacks declared before `ui` is fully
  // consumed (bottom dock tabs, design 084).
  const { setShowLogPanel, setBottomDockTab, setResultsUnseen } = ui;

  // App settings
  const settings = useAppSettings(showToastRef);
  const shortcutsUi = useShortcuts();

  // Startup guidance for a missing xan. The probe is owned
  // here rather than by a dialog so it runs exactly once, and the dialog is
  // rendered from `missingXan` below.
  const xanCheck = useRequiredPluginCheck();

  // `.duckdb` table picker: useTabs asks through this promise-
  // returning callback; the dialog resolves it (null = abort the open).
  const [duckdbTableDialog, setDuckdbTableDialog] = useState<{
    filePath: string;
    tables: DuckdbTableInfo[];
  } | null>(null);
  const duckdbTableResolveRef = useRef<((table: string | null) => void) | null>(
    null,
  );
  const requestDuckdbTableSelection = useCallback(
    (filePath: string, tables: DuckdbTableInfo[]) => {
      return new Promise<string | null>((resolve) => {
        duckdbTableResolveRef.current = resolve;
        setDuckdbTableDialog({ filePath, tables });
      });
    },
    [],
  );
  const resolveDuckdbTable = useCallback((table: string | null) => {
    duckdbTableResolveRef.current?.(table);
    duckdbTableResolveRef.current = null;
    setDuckdbTableDialog(null);
  }, []);

  // Tabular (non-CSV) open failures must be visible (024): otherwise the
  // welcome page stays up with only a log entry. The backend's
  // "DuckDB plugin is required" message is mapped to its localized counterpart.
  const handleTabularOpenError = useCallback(
    (message: string) => {
      const localized = message.includes("DuckDB plugin is required")
        ? t.duckdbPluginRequired
        : message;
      showToast(localized, "error");
    },
    [showToast, t],
  );

  // Tabs + CSV loading
  const tabsHook = useTabs(
    settings.defaultDelimiter,
    addLog,
    settings.autoDetectDelimiter,
    requestDuckdbTableSelection,
    handleTabularOpenError,
  );

  // Fill in the tab-name lookup once tabs exist (re-assigned every render;
  // the assignment itself is idempotent).
  useEffect(() => {
    tabNameLookupRef.current = (tabId: string) =>
      tabsHook.tabs.find((tab) => tab.id === tabId)?.name;
  });

  /**
   * The app-wide delimiter mode, edited from two places that are mirrors of each
   * other: the settings page and the input node's badge (design 018 §3.9).
   */
  const delimiterMode: DelimiterMode = delimiterModeFromSettings(
    settings.autoDetectDelimiter,
    settings.defaultDelimiter,
  );

  const { setDefaultDelimiter, setAutoDetectDelimiter } = settings;
  const onDelimiterModeChange = useCallback(
    (mode: DelimiterMode) => {
      const patch = settingsPatchForMode(mode);
      // The setters persist on change, so a mode picked outside the settings
      // dialog (the input node's badge) survives a restart the same way.
      if (patch.delimiter !== undefined) {
        void setDefaultDelimiter(patch.delimiter);
      }
      void setAutoDetectDelimiter(patch.autoDetectDelimiter);
    },
    [setDefaultDelimiter, setAutoDetectDelimiter],
  );

  // Pipeline state (undo/redo + updateTabPipeline)
  const pipeline = usePipelineState(
    tabsHook.tabs,
    tabsHook.setTabs,
    tabsHook.selectedTabId,
  );

  // Version control
  const versionsHook = usePipelineVersions(
    tabsHook.tabs,
    tabsHook.setTabs,
    tabsHook.selectedTabId,
  );

  // Session persistence (tab snapshots restored on startup)
  const session = useSession(
    tabsHook.tabs,
    tabsHook.setTabs,
    tabsHook.selectedTabId,
    tabsHook.setSelectedTabId,
  );

  // Execution history
  const executionHistory = useExecutionHistory(settings.executionHistoryLimit);

  // Auto-update. `beforeInstall` flushes the session because the
  // Windows installer quits the app before replacing it.
  const updater = useUpdater({
    showToast,
    checkFailedLabel: t.updateCheckFailed,
    beforeInstall: () => session.flushSession(),
  });

  /** Conversation history drawer state for the AI panel. */
  const [aiHistoryOpen, setAiHistoryOpen] = useState(false);

  // Collapsed capsules stack in a fixed order at the top-right corner,
  // below the app header (36px), one slot per collapsed panel.
  const collapsedStack = useMemo(() => {
    const order = ["chartPanel"] as const;
    const result: Partial<Record<(typeof order)[number], number>> = {};
    let slot = 0;
    for (const key of order) {
      if (session.panelStates[key]?.collapsed) {
        result[key] = 44 + slot * 44;
        slot++;
      }
    }
    return result;
  }, [session.panelStates.chartPanel?.collapsed]);

  const headerRef = useRef<HTMLDivElement>(null);
  const switchWrapRef = useRef<HTMLDivElement>(null);
  useWindowDrag(headerRef);

  // The command field is absolutely centred, but the left chrome (workspace
  // switch + menus + Run) is wider than the right group. When its centred
  // position would cross the Run button, nudge it right so the two never
  // overlap. Measured from the live Run button: the switch's width changes
  // between Chinese and English, so a fixed offset would not hold.
  useLayoutEffect(() => {
    const header = headerRef.current;
    if (!header) return;
    const update = () => {
      const run = header.querySelector<HTMLElement>("[data-busy]");
      const right = run?.getBoundingClientRect().right ?? 0;
      if (right > 0) {
        header.style.setProperty(
          "--command-left-min",
          `${Math.ceil(right + 12)}px`,
        );
      } else {
        header.style.removeProperty("--command-left-min");
      }
    };
    update();
    const observer =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
    if (observer && switchWrapRef.current)
      observer.observe(switchWrapRef.current);
    return () => observer?.disconnect();
  }, [effectiveLanguage, viewMode]);

  const reactFlowInstanceRef = useRef<any>(null);

  // Unified dialog switch stack for App-local dialogs. The ui.*
  // switches migrate over in batches; these are the first adopters.
  const dialogs = useDialogStack<"history" | "templates">();

  // Selected step
  const [selectedStep, setSelectedStep] = useState<PipelineStep | null>(null);

  /** Empty state: no input file and no steps; both docks stay closed. */
  const isEmptyState =
    !tabsHook.getCurrentTab()?.inputFile &&
    tabsHook.getCurrentPipeline().length === 0;

  /** Right-hand dock: one slot, rail, width (design 076). */
  const viewDock = useViewDock(isEmptyState);
  /** One-shot tools still running; the Tools menu shows their elapsed time. */
  const toolRuns = useToolRuns();
  const [showAbout, setShowAbout] = useState(false);
  /** Bumped after settings save so the mounted plugin list reloads its catalog. */
  const [pluginCatalogRevision, setPluginCatalogRevision] = useState(0);

  // Pipeline save status tracking
  const [pipelineSavedAt, setPipelineSavedAt] = useState<number>(Date.now());
  const markPipelineSaved = useCallback(() => {
    setPipelineSavedAt(Date.now());
  }, []);

  // AI Config
  const [aiConfig, setAIConfigState] = useState<AIConfig>({
    ...DEFAULT_AI_CONFIG,
  });

  useEffect(() => {
    loadAIConfig().then((config) => {
      setAIConfigState(config);
      setAIConfig(config);
    });
  }, []);

  const handleAIConfigChange = useCallback(async (config: AIConfig) => {
    setAIConfigState(config);
    await saveAIConfig(config);
    setAIConfig(config);
  }, []);

  // Check for updates. The result is reported through a **toast** (design 084
  // feedback): popping the whole dialog to say "no update" was a surface for a
  // one-bit answer. An available update carries an action that opens the
  // dialog — downloading/installing still lives there.
  //
  // The availability toast is raised by the **silent startup check too**
  // (2026-12-11): only lighting a dot in the Help menu meant a new release went
  // unnoticed unless the user opened the menu on their own. It is persistent —
  // it has no timer, so it cannot disappear before it is read; the user closes
  // it or clicks "View details". Everything else about a silent check stays
  // silent (no up-to-date toast, no error toast).
  const checkForUpdates = useCallback(
    async (options?: { silent?: boolean }) => {
      // Any check (silent startup or manual) counts as today's check, so the
      // daily throttle does not fire a redundant startup check after a manual
      // one (design 092).
      markUpdateChecked();
      const result = await updater.check(options);
      if (result?.available) {
        showToast(
          t.updateAvailableToast.replace("{version}", result.version),
          "info",
          {
            persistent: true,
            action: {
              label: t.updateViewDetails,
              onClick: () => ui.setShowUpdateDialog(true),
            },
          },
        );
      } else if (result && !options?.silent) {
        showToast(
          t.updateUpToDate.replace(
            "{version}",
            result.currentVersion || updater.appVersion || "",
          ),
          "success",
        );
      }
      return result;
    },
    [updater, ui, showToast, t],
  );

  // Silent update check shortly after launch. Delayed so it
  // never competes with session restore or the first paint. "Silent" covers the
  // check itself — no dialog, no error/up-to-date toast — but an available
  // release does raise the persistent toast (see `checkForUpdates`); installing
  // stays a user action.
  //
  // Throttled to once per local calendar day (design 092): relaunching the app
  // later the same day skips the check; the next day's first launch runs it.
  // The delay timer is armed only when a check is actually due, and the
  // callback re-checks in case a manual check ran during the delay.
  const checkForUpdatesRef = useRef(checkForUpdates);
  checkForUpdatesRef.current = checkForUpdates;
  const autoCheckStartedRef = useRef(false);
  useEffect(() => {
    if (autoCheckStartedRef.current) return;
    autoCheckStartedRef.current = true;
    let timer: number | undefined;
    void (async () => {
      // Read the persisted preference directly: this effect runs before
      // `settings.loadAll()` resolves, so the state value would still be the
      // default and a user who turned the check off would be ignored.
      const enabled = await invoke<boolean | null>("get_auto_check_update");
      if (enabled === false) return;
      if (hasCheckedUpdateToday()) return;
      timer = window.setTimeout(() => {
        if (hasCheckedUpdateToday()) return;
        void checkForUpdatesRef.current({ silent: true });
      }, AUTO_UPDATE_CHECK_DELAY_MS);
    })();
    return () => {
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, []);

  // Command click handler
  const handleCommandClick = useCallback(
    (
      command: XanCommand,
      initialParameters?: Record<string, any>,
      alias?: string,
      autoConnect = false,
      simpleDraft?: Record<string, unknown>,
      insertAfterStepId?: string,
    ) => {
      const newStep: PipelineStep = {
        id: `${command.id}-${Date.now()}`,
        command,
        parameters: {},
        alias,
        simpleDraft,
      };

      command.parameters.forEach((param) => {
        if (param.default !== undefined) {
          newStep.parameters[param.name] = param.default;
        }
      });

      if (initialParameters) {
        newStep.parameters = { ...newStep.parameters, ...initialParameters };
      }

      const currentPipeline = tabsHook.getCurrentPipeline();
      const currentTab = tabsHook.getCurrentTab();
      const currentEdges = currentTab?.edges || [];

      // Simple mode is one straight line: insert at the requested position (or
      // append) and rebuild the whole chain so display order === run order.
      // A deliberately branched advanced graph is left alone (its edges are
      // not a prefix of the linear chain).
      if (isSimpleMode && isLinearChain(currentPipeline, currentEdges)) {
        const nextPipeline = insertStepAfter(
          currentPipeline,
          newStep,
          insertAfterStepId,
        );
        pipeline.updateTabPipeline(
          nextPipeline,
          undefined,
          buildSimpleEdges(nextPipeline),
        );
        setSelectedStep(newStep);
        return;
      }

      const sourceId =
        currentPipeline.length > 0
          ? currentPipeline[currentPipeline.length - 1].id
          : "table-node";

      const newEdges = [...currentEdges];
      if (
        (autoConnect || isSimpleMode) &&
        !newEdges.some((e) => e.source === sourceId && e.target === newStep.id)
      ) {
        newEdges.push({
          id: `e-${sourceId}-${newStep.id}`,
          source: sourceId,
          target: newStep.id,
        });
      }

      pipeline.updateTabPipeline(
        [...currentPipeline, newStep],
        undefined,
        newEdges,
      );
      setSelectedStep(newStep);
    },
    [tabsHook, pipeline, isSimpleMode],
  );

  // Multiple commands click handler (batch add)
  const handleCommandsClick = useCallback(
    (commands: { command: XanCommand; parameters?: Record<string, any> }[]) => {
      const currentPipeline = tabsHook.getCurrentPipeline();
      const currentTab = tabsHook.getCurrentTab();
      const currentEdges = currentTab?.edges || [];

      let newSteps: PipelineStep[] = [];
      let newEdges = [...currentEdges];
      let lastSourceId =
        currentPipeline.length > 0
          ? currentPipeline[currentPipeline.length - 1].id
          : "table-node";

      commands.forEach(({ command, parameters }) => {
        const newStep: PipelineStep = {
          id: `${command.id}-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          command,
          parameters: {},
        };

        command.parameters.forEach((param) => {
          if (param.default !== undefined) {
            newStep.parameters[param.name] = param.default;
          }
        });

        if (parameters) {
          newStep.parameters = { ...newStep.parameters, ...parameters };
        }

        newEdges.push({
          id: `e-${lastSourceId}-${newStep.id}`,
          source: lastSourceId,
          target: newStep.id,
        });

        lastSourceId = newStep.id;
        newSteps.push(newStep);
      });

      if (newSteps.length > 0) {
        pipeline.updateTabPipeline(
          [...currentPipeline, ...newSteps],
          undefined,
          newEdges,
        );
        setSelectedStep(newSteps[newSteps.length - 1]);
      }
    },
    [tabsHook, pipeline],
  );

  // Per-command docs. Design 074: the old dock's row `?` moved to the command
  // form header and the palette's Shift+Enter, so this takes a command name.
  const showCommandHelp = useCallback(
    (commandName: string) => {
      ui.setShowHelp(true);
      const docs = effectiveLanguage === "zh" ? helpDocsZh : helpDocs;
      const helpText = docs[commandName];
      ui.setHelpContent(
        helpText || `Help not found for command: ${commandName}`,
      );
      ui.setHelpCommandName(commandName);
    },
    [effectiveLanguage, ui],
  );

  // Step click
  const handleStepClick = useCallback((step: PipelineStep) => {
    setSelectedStep(step);
  }, []);

  // Clear input data
  const handleClearInputData = useCallback(() => {
    if (!tabsHook.selectedTabId) return;
    tabsHook.setTabs((prev) =>
      prev.map((tab) =>
        tab.id === tabsHook.selectedTabId
          ? {
              ...tab,
              data: undefined,
              headers: undefined,
              inputFile: undefined,
              updatedAt: formatDateTime(new Date()),
            }
          : tab,
      ),
    );
    setSelectedStep(null);
  }, [tabsHook]);

  // Step remove
  const handleStepRemove = useCallback(
    (stepId: string | string[], extraEdgeIds?: string[]) => {
      const stepIds = Array.isArray(stepId) ? stepId : [stepId];
      const currentPipeline = tabsHook.getCurrentPipeline();
      const currentTab = tabsHook.getCurrentTab();
      const extraIds = new Set(extraEdgeIds || []);
      const currentEdges = currentTab.edges || [];
      const updatedPipeline = currentPipeline.filter(
        (s) => !stepIds.includes(s.id),
      );
      let updatedEdges = currentEdges.filter(
        (e) =>
          !stepIds.includes(e.source) &&
          !stepIds.includes(e.target) &&
          !extraIds.has(e.id),
      );
      // Deleting a middle step would leave a gap in a simple-mode chain.
      // Rebuild the chain around the removed step; leave an intentionally
      // branched advanced graph alone.
      if (isSimpleMode && isLinearChain(currentPipeline, currentEdges)) {
        updatedEdges = buildSimpleEdges(updatedPipeline);
      }
      pipeline.updateTabPipeline(updatedPipeline, undefined, updatedEdges);

      if (selectedStep?.id && stepIds.includes(selectedStep.id)) {
        setSelectedStep(null);
      }
    },
    [tabsHook, pipeline, selectedStep, isSimpleMode],
  );

  // Simple-mode drag / keyboard reorder: one commit with the rebuilt chain.
  const handleSimpleReorder = useCallback(
    (fromIndex: number, toIndex: number) => {
      const currentPipeline = tabsHook.getCurrentPipeline();
      const currentTab = tabsHook.getCurrentTab();
      const currentEdges = currentTab?.edges || [];
      if (!isSimpleMode || !isLinearChain(currentPipeline, currentEdges)) {
        return;
      }
      const nextPipeline = moveStepTo(currentPipeline, fromIndex, toIndex);
      if (nextPipeline === currentPipeline) return;
      pipeline.updateTabPipeline(
        nextPipeline,
        undefined,
        buildSimpleEdges(nextPipeline),
      );
    },
    [tabsHook, pipeline, isSimpleMode],
  );

  // Simple-mode duplicate: clone the step right below the original.
  const handleSimpleDuplicateStep = useCallback(
    (step: PipelineStep) => {
      const currentPipeline = tabsHook.getCurrentPipeline();
      const currentTab = tabsHook.getCurrentTab();
      const currentEdges = currentTab?.edges || [];
      if (!isLinearChain(currentPipeline, currentEdges)) return;
      const index = currentPipeline.findIndex((item) => item.id === step.id);
      if (index < 0) return;
      const newStep: PipelineStep = {
        ...step,
        id: `${step.command.id}-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        parameters: { ...step.parameters },
        ...(step.simpleDraft ? { simpleDraft: { ...step.simpleDraft } } : {}),
      };
      const next = [...currentPipeline];
      next.splice(index + 1, 0, newStep);
      pipeline.updateTabPipeline(next, undefined, buildSimpleEdges(next));
      setSelectedStep(newStep);
    },
    [tabsHook, pipeline],
  );

  // Step update
  const handleStepUpdate = useCallback(    (
      stepId: string,
      parameters: Record<string, any>,
      simpleDraft?: Record<string, unknown>,
      commandType?: string,
    ) => {
      const currentPipeline = tabsHook.getCurrentPipeline();
      const command = commandType
        ? xanCommands.find((candidate) => candidate.id === commandType)
        : undefined;
      // A guided edit always passes its draft; the advanced form passes none
      // and thereby drops a stale guided draft.
      const draftPatch =
        simpleDraft !== undefined
          ? { simpleDraft }
          : { simpleDraft: undefined };
      const updatedPipeline = currentPipeline.map((step) =>
        step.id === stepId
          ? {
              ...step,
              ...(command ? { command } : {}),
              parameters,
              ...draftPatch,
            }
          : step,
      );
      pipeline.updateTabPipeline(updatedPipeline);
      if (selectedStep?.id === stepId) {
        setSelectedStep({
          ...selectedStep,
          ...(command ? { command } : {}),
          parameters,
          ...draftPatch,
        });
      }
    },
    [tabsHook, pipeline, selectedStep],
  );

  // Step alias update
  const handleStepAliasUpdate = useCallback(
    (stepId: string, alias: string) => {
      const currentPipeline = tabsHook.getCurrentPipeline();
      const updatedPipeline = currentPipeline.map((step) =>
        step.id === stepId ? { ...step, alias } : step,
      );
      pipeline.updateTabPipeline(updatedPipeline);
      if (selectedStep?.id === stepId) {
        setSelectedStep({ ...selectedStep, alias });
      }
    },
    [tabsHook, pipeline, selectedStep],
  );

  /** Import destination picked in the import dialog; `null` when it is closed. */
  const [pendingWorkflowImport, setPendingWorkflowImport] = useState<{
    fileName: string;
    entries: WorkflowFileEntry[];
  } | null>(null);

  /**
   * Put one workflow entry into the current tab: pipeline, edges and canvas
   * input position, then re-read its input file. Returns the number of steps
   * applied (0 = nothing usable).
   */
  const applyWorkflowEntryToCurrentTab = useCallback(
    (entry: WorkflowFileEntry): number => {
      const snapshot = entry.snapshot;
      const tab = deserializeTabSnapshot({
        ...snapshot,
        id: snapshot.id || `workflow-${Date.now()}`,
      });
      if (!tab || tab.pipeline.length === 0) return 0;
      pipeline.updateTabPipeline(
        tab.pipeline,
        undefined,
        tab.edges,
        tab.inputPosition,
      );
      if (snapshot.inputFile) {
        void tabsHook.loadCsvData(
          tabsHook.selectedTabId,
          snapshot.inputFile,
          snapshot.defaultDelimiter,
        );
      }
      return tab.pipeline.length;
    },
    [pipeline, tabsHook],
  );

  // Opened from a recent file / "open with": apply straight into the current tab.
  const handleImportPipelineFromPath = useCallback(
    async (filePath: string) => {
      try {
        const { readFile: readFs } = await import("@tauri-apps/plugin-fs");
        const entries = parseWorkflowFile(
          new TextDecoder().decode(await readFs(filePath)),
        );
        if (entries.length === 0) {
          showToastRef.current(t.workflowImportFailed, "error");
          return;
        }
        const count = applyWorkflowEntryToCurrentTab(entries[0]);
        if (count === 0) {
          showToastRef.current(t.workflowImportFailed, "error");
          return;
        }
        showToastRef.current(
          t.workflowOpenedInTab.replace("{count}", String(count)),
          "success",
        );
      } catch (error) {
        showToastRef.current(`Failed to import workflow: ${error}`, "error");
      }
    },
    [applyWorkflowEntryToCurrentTab, showToastRef, t],
  );

  // Open URL
  const handleOpenUrl = useCallback(
    async (url: string) => {
      try {
        await openUrl(url);
      } catch (error) {
        showToastRef.current(`Failed to open URL: ${error}`, "error");
      }
    },
    [showToastRef],
  );

  // App bootstrap & global listeners - owned by useAppBootstrap
  const initializeApp = useCallback(async () => {
    // The result is deliberately not awaited for its value: the guide is shown
    // by `useRequiredPluginCheck` so that a slow probe never delays bootstrap.
    void invoke("check_xan_installed").catch(() => {
      // The dedicated check below reports it properly.
    });
    await settings.loadAll();
    await tabsHook.loadRecentFiles();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings.loadAll, tabsHook.loadRecentFiles]);

  const { restoreSession, markHydrated } = session;
  const restoreSessionWithPreference = useCallback(async () => {
    try {
      // Read the persisted value directly: bootstrap starts before the React
      // settings state has necessarily re-rendered with the loaded value.
      const saved = await invoke<boolean | null>("get_restore_session");
      if (saved === false) return [];
    } catch {
      // Unreadable preference: fall back to restoring the last session.
    }
    return restoreSession();
  }, [restoreSession]);

  useAppBootstrap({
    initialize: initializeApp,
    restoreSession: restoreSessionWithPreference,
    onRestoreComplete: markHydrated,
    loadVersions: versionsHook.loadVersions,
    selectedTabId: tabsHook.selectedTabId,
    loadCsvData: tabsHook.loadCsvData,
    importPipelineFromPath: handleImportPipelineFromPath,
    showRefreshDialog: () => ui.setShowRefreshDialog(true),
  });

  // Click outside menu
  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        ui.activeMenu &&
        headerRef.current &&
        !headerRef.current.contains(event.target as Node)
      ) {
        ui.setActiveMenu(null);
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, [ui.activeMenu]);

  // Pipeline tab helpers (split from former MainMenuHooks)
  const tabsCtl = usePipelineTabs({
    tabs: tabsHook.tabs,
    selectedTabId: tabsHook.selectedTabId,
    defaultDelimiter: settings.defaultDelimiter,
    setTabs: tabsHook.setTabs,
    setSelectedTabId: tabsHook.setSelectedTabId,
    setUndoStack: pipeline.setUndoStack,
    setRedoStack: pipeline.setRedoStack,
    setSelectedStep,
    formatDateTime,
  });

  const { handleOpenFile, handleOpenNewTabWithFile } = useFileOpen({
    selectedTabId: tabsHook.selectedTabId,
    addNewTab: tabsCtl.addNewTab,
    loadCsvData: tabsHook.loadCsvData,
  });

  const { handleSavePipeline } = useFileSave({
    getCurrentPipeline: tabsCtl.getCurrentPipeline,
    getCurrentTab: tabsCtl.getCurrentTab,
    resolveRunDelimiter: tabsCtl.resolveRunDelimiter,
    showToast,
  });

  /** Export the current tab's pipeline as the shared v2 workflow file. */
  const handleExportWorkflow = useCallback(async () => {
    const tab = tabsHook.getCurrentTab();
    if (!tab) return;
    if (tabsCtl.getCurrentPipeline().length === 0) {
      showToast("No pipeline to export", "warning");
      return;
    }
    try {
      const file = buildWorkflowFile([
        {
          name: tab.name,
          snapshot: workflowSnapshotFromTab(tab, tabsCtl.resolveRunDelimiter()),
        },
      ]);
      const filePath = await saveDialog({
        filters: [{ name: "EasyCSV Workflow", extensions: ["json"] }],
        defaultPath: `${tab.name}.easycsv-flow.json`,
      });
      if (!filePath) return;
      await writeFile(
        filePath,
        new TextEncoder().encode(JSON.stringify(file, null, 2)),
      );
      showToast(`Workflow exported to: ${filePath}`, "success");
    } catch (error) {
      showToast(`Failed to export workflow: ${error}`, "error");
    }
  }, [tabsHook, tabsCtl, showToast]);

  /**
   * One picker for both saved templates and workflow files. The destination
   * (template library vs. current tab) is asked afterwards in
   * `WorkflowImportDialog`, so the menu no longer needs two import rows.
   */
  const handleOpenWorkflowFile = useCallback(async () => {
    const file = await openDialog({
      multiple: false,
      filters: [{ name: "EasyCSV Workflow", extensions: ["json"] }],
    });
    if (!file) return;
    try {
      const entries = parseWorkflowFile(
        new TextDecoder().decode(await readFile(file)),
      );
      if (entries.length === 0) {
        showToast(t.workflowImportFailed, "error");
        return;
      }
      setPendingWorkflowImport({
        fileName: file.split(/[\\/]/).pop() || file,
        entries,
      });
    } catch {
      showToast(t.workflowImportFailed, "error");
    }
  }, [showToast, t]);

  /**
   * Open the dock on the log tab — the one entry point for "show me the logs".
   * Named tabs matter now that the dock also holds results: a bare
   * `setShowLogPanel(true)` would re-open whatever tab was last used.
   */
  const openLogsDock = useCallback(() => {
    setBottomDockTab("logs");
    setShowLogPanel(true);
  }, [setBottomDockTab, setShowLogPanel]);

  /**
   * A run produced results (design 084).
   *
   * Only the tab the user is looking at may pull the dock open, and a run must
   * never yank the panel the user is reading: if the dock is already open on
   * logs, the result tab just gets a dot instead of stealing the view.
   */
  /**
   * The dock/selection as of the latest render. `runPipeline` captures the deps
   * bag when a run **starts**, so anything reading live state when the run
   * **finishes** has to come through a ref — otherwise opening the logs
   * mid-run would be invisible to this check.
   */
  const liveViewRef = useRef({
    selectedTabId: tabsHook.selectedTabId,
    dockOpen: ui.showLogPanel,
    dockTab: ui.bottomDockTab,
  });
  liveViewRef.current = {
    selectedTabId: tabsHook.selectedTabId,
    dockOpen: ui.showLogPanel,
    dockTab: ui.bottomDockTab,
  };

  const openResultsForTab = useCallback(
    (tabId: string) => {
      const view = liveViewRef.current;
      if (tabId !== view.selectedTabId) return;
      if (!view.dockOpen) {
        setBottomDockTab("result:0");
        setShowLogPanel(true);
        setResultsUnseen(false);
        return;
      }
      if (!view.dockTab.startsWith("result")) {
        // Reading logs: leave the view alone, mark the result tab.
        setResultsUnseen(true);
        return;
      }
      setBottomDockTab("result:0");
      setResultsUnseen(false);
    },
    [setBottomDockTab, setShowLogPanel, setResultsUnseen],
  );

  const execution = useExecution({
    selectedTabId: tabsHook.selectedTabId,
    defaultDelimiter: settings.defaultDelimiter,
    getCurrentTab: tabsCtl.getCurrentTab,
    getTabById: tabsCtl.getTabById,
    setSelectedTabId: tabsHook.setSelectedTabId,
    maxConcurrentRuns: settings.maxConcurrentRuns,
    autoShowLogPanel: settings.autoShowLogPanel,
    showToast,
    addLog,
    setTabs: tabsHook.setTabs,
    setShowLogPanel: ui.setShowLogPanel,
    openLogs: openLogsDock,
    openResults: openResultsForTab,
    setShowChartPanel: ui.setShowChartPanel,
    setTabChart: ui.setTabChart,
    formatDateTime,
    saveVersion: versionsHook.saveVersion,
    saveExecutionHistory: executionHistory.saveEntry,
  });

  /**
   * Branch plan for every tab, consumed by the Execute menu (design 086).
   * Pure and cheap: paths are enumerated on pipeline/edge changes, not per run.
   */
  const branchesByTab = useMemo(() => {
    const map: Record<string, TabBranches> = {};
    tabsHook.tabs.forEach((tab) => {
      const executable = (tab.pipeline || []).filter(
        (step) => step.command.id !== "output",
      );
      const outputPath = tab.pipeline?.find(
        (step) => step.command.id === "output",
      )?.parameters.path;
      try {
        const plan = buildRunPlan(executable, tab.edges || []);
        map[tab.id] = {
          branches: plan.branches.map((steps, index) => ({
            index,
            stepIds: steps.map((step) => step.id),
            stepNames: steps.map((step) => step.alias || step.command.name),
          })),
          outputPath: outputPath || undefined,
        };
      } catch {
        // A cycle is surfaced when the run starts; the menu stays runnable.
        map[tab.id] = { branches: [] };
      }
    });
    return map;
  }, [tabsHook.tabs]);

  const {
    handleExecute,
    runTab,
    resultPreview,
    overwriteConfirm,
    confirmOverwriteExecution,
    cancelOverwriteExecution,
    variablePrompt,
    confirmVariables,
    cancelVariables,
  } = execution;

  // ── Bottom dock (design 084): 日志 first, then one tab per result branch ──
  const onToggleLogPanel = useCallback(() => {
    if (isEmptyState) return;
    if (ui.showLogPanel && ui.bottomDockTab === "logs") {
      setShowLogPanel(false);
      return;
    }
    openLogsDock();
  }, [
    isEmptyState,
    ui.showLogPanel,
    ui.bottomDockTab,
    openLogsDock,
    setShowLogPanel,
  ]);
  const onToggleResultsPanel = useCallback(() => {
    if (isEmptyState) return;
    if (ui.showLogPanel && ui.bottomDockTab.startsWith("result")) {
      setShowLogPanel(false);
      return;
    }
    // No results yet: land on the log tab rather than a dead key.
    setBottomDockTab(resultPreview.length > 0 ? "result:0" : "logs");
    setShowLogPanel(true);
    setResultsUnseen(false);
  }, [
    isEmptyState,
    ui.showLogPanel,
    ui.bottomDockTab,
    resultPreview.length,
    setBottomDockTab,
    setShowLogPanel,
    setResultsUnseen,
  ]);

  // Switching into an empty tab must not leave the bottom dock open.
  useEffect(() => {
    if (isEmptyState) setShowLogPanel(false);
  }, [isEmptyState, setShowLogPanel]);

  // The dock's tab row: 日志 is always first (design 084 feedback), results
  // follow. A stale `result:<n>` from a previous run falls back to the first
  // branch instead of rendering an empty body.
  const dockResultIndex = useMemo(() => {
    const match = /^result:(\d+)$/.exec(ui.bottomDockTab);
    if (!match) return -1;
    const index = Number(match[1]);
    if (index >= 0 && index < resultPreview.length) return index;
    return resultPreview.length > 0 ? 0 : -1;
  }, [ui.bottomDockTab, resultPreview.length]);

  const dockTabs: BottomDockTabItem[] = useMemo(() => {
    const run = execution.runs[tabsHook.selectedTabId];
    const runCount = run?.branches?.length ?? 0;
    return [
      { id: "logs", label: t.logs, count: logs.length },
      ...(runCount > 0
        ? [{ id: "runs" as BottomDockTab, label: t.runPanel, count: runCount }]
        : []),
      ...resultPreview.map((result, index) => {
        const branchNumber = String((result.branchIndex ?? index) + 1).padStart(
          2,
          "0",
        );
        return {
          id: `result:${index}` as BottomDockTab,
          label:
            result.branchIndex !== undefined
              ? t.resultBranchLabel.replace("{index}", branchNumber)
              : resultPreview.length > 1
                ? `${t.results} ${index + 1}`
                : t.results,
          count: result.error
            ? t.runStateFailed
            : result.truncated
              ? t.resultTruncatedRows.replace("{n}", String(result.totalRows))
              : result.totalRows,
          // A run finished while the logs were being read: dot the first result
          // instead of switching the panel under the user's eyes.
          unseen: index === 0 && ui.resultsUnseen,
        };
      }),
    ];
  }, [
    execution.runs,
    logs.length,
    resultPreview,
    tabsHook.selectedTabId,
    t.logs,
    t.resultBranchLabel,
    t.resultTruncatedRows,
    t.results,
    t.runPanel,
    t.runStateFailed,
    ui.resultsUnseen,
  ]);

  // ── Per-tab execution state (design 028 §5) ───────────────────────────────
  // The toolbar button, progress pill and cancel all follow the *current* tab;
  // runs on other tabs keep going without disabling anything here.
  const currentRun = execution.runs[tabsHook.selectedTabId];
  const isExecuting = execution.isTabExecuting(tabsHook.selectedTabId);
  const otherRunningCount = Object.values(execution.runs).filter(
    (run) =>
      run.tabId !== tabsHook.selectedTabId &&
      (run.state === "running" || run.state === "preparing"),
  ).length;

  const runBranches: BranchRunState[] = useMemo(
    () => currentRun?.branches ?? [],
    [currentRun?.branches],
  );
  const hasRunPanel = runBranches.length > 0;
  const dockRunsActive = ui.bottomDockTab === "runs" && hasRunPanel;

  // An already-open dock follows the new run; a closed dock stays closed
  // (design 071's rule), so the run panel never steals screen space by itself.
  useEffect(() => {
    if (currentRun?.state === "running" && ui.showLogPanel) {
      setBottomDockTab("runs");
    }
  }, [currentRun?.runId, currentRun?.state, setBottomDockTab, ui.showLogPanel]);

  /**
   * Step state projected onto the canvas. A shared step can appear in several
   * selected branches; the most active/severe state wins (running > error >
   * pending > done > skipped).
   */
  const executionStates = useMemo(() => {
    const rank: Record<StepExecutionStatus, number> = {
      skipped: 0,
      pending: 1,
      done: 2,
      error: 3,
      running: 4,
    };
    const map: Record<string, StepExecutionStatus> = {};
    runBranches.forEach((branch) => {
      branch.steps.forEach((step) => {
        const previous = map[step.id];
        if (!previous || rank[step.status] > rank[previous]) {
          map[step.id] = step.status;
        }
      });
    });
    return map;
  }, [runBranches]);

  useRunCompletionNotification(
    execution.runs,
    settings.systemNotification,
    tabsHook.tabs,
  );

  /** Closing a tab stops its run and drops everything the tab owned (§6.2). */
  const handleRemoveTab = useCallback(
    (tabId: string) => {
      execution.handleTabClosed(tabId);
      tabsHook.removeTab(tabId);
    },
    [execution.handleTabClosed, tabsHook.removeTab],
  );

  /** Execute menu: click a row → switch to that tab, run it, mark pipeline saved. */
  const handleRunTab = useCallback(
    (tabId: string, selectedBranchIndexes?: number[]) => {
      void execution.runTab(tabId, selectedBranchIndexes);
      markPipelineSaved();
    },
    [execution.runTab, markPipelineSaved],
  );

  /** Execute menu: cancel one tab's run (never anybody else's). */
  const handleCancelTab = useCallback(
    (tabId: string) => {
      void execution.cancelRun(tabId);
    },
    [execution.cancelRun],
  );

  const { handleSaveIntermediateAsInput, cancelSaveIntermediate } =
    useSaveIntermediate({
      getCurrentTab: tabsCtl.getCurrentTab,
      resolveRunDelimiter: tabsCtl.resolveRunDelimiter,
      showToast,
    });

  const { handleRunFromStep } = useRunFromStep({
    getCurrentTab: tabsCtl.getCurrentTab,
    resolveRunDelimiter: tabsCtl.resolveRunDelimiter,
    showToast,
    addLog,
    setTabResultPreview: execution.setTabResultPreview,
    labels: {
      noSteps: t.runFromStepNoSteps,
      needInput: t.runFromStepNeedInput,
      failed: t.runFromStepFailed,
      done: t.runFromStepDone,
    },
  });

  // Wrap save/execute/export callbacks to update pipeline save timestamp
  const handleExecuteAndMarkSaved = useCallback(() => {
    handleExecute();
    markPipelineSaved();
  }, [handleExecute, markPipelineSaved]);

  /**
   * The simple action bar's single "run & export" action. It runs the prefix
   * once without the preview row cap and writes the chosen format.
   */
  const handleRunAndExportSimple = useCallback(
    async (request: SimpleExportRequest): Promise<string | null> => {
      setIsSimpleExporting(true);
      // A new run starts from a clean slate; only this run may paint errors.
      tabsCtl.setStepErrors({});
      try {
        return await handleSaveIntermediateAsInput(request.stepId, {
          format: request.format,
          delimiter: request.delimiter,
          path: request.path,
          onStepErrors: tabsCtl.setStepErrors,
        });
      } finally {
        setIsSimpleExporting(false);
      }
    },
    [handleSaveIntermediateAsInput, tabsCtl.setStepErrors],
  );

  const handleCancelSimpleExport = useCallback(() => {
    void cancelSaveIntermediate();
  }, [cancelSaveIntermediate]);

  const handleSavePipelineAndMarkSaved = useCallback(() => {
    handleSavePipeline();
    markPipelineSaved();
  }, [handleSavePipeline, markPipelineSaved]);

  const handleExportPipelineAndMarkSaved = useCallback(() => {
    void handleExportWorkflow();
    markPipelineSaved();
  }, [handleExportWorkflow, markPipelineSaved]);

  const handleSaveVersionAndMarkSaved = useCallback(
    async (message?: string, tags?: string[]) => {
      const result = await versionsHook.saveVersion(message, tags);
      markPipelineSaved();
      return result;
    },
    [versionsHook.saveVersion, markPipelineSaved],
  );

  // ── Pipeline templates (F4) ───────────────────────────────────────────────
  const templateStore = usePipelineTemplates();

  const showTemplateDialog = dialogs.isOpen("templates");
  const openTemplates = useCallback(() => dialogs.open("templates"), [dialogs]);
  const [templateToDelete, setTemplateToDelete] =
    useState<PipelineTemplate | null>(null);

  const handleUseOrSaveTemplate = useCallback(
    async (name: string, description?: string) => {
      const currentTab = tabsHook.getCurrentTab();
      if (!currentTab || currentTab.pipeline.length === 0) {
        showToast(t.templateNameRequired, "warning");
        return;
      }
      try {
        const template: PipelineTemplate = {
          id: `tpl-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`,
          name,
          description,
          created: formatDateTime(new Date()),
          updated: formatDateTime(new Date()),
          snapshot: serializeTabSnapshot(currentTab),
        };
        await templateStore.savePipelineTemplate(template);
        showToast(`${t.templateSaved}: ${name}`, "success");
      } catch (error) {
        showToast(`Failed to save template: ${error}`, "error");
      }
    },
    [showToast, tabsHook, templateStore, formatDateTime, t],
  );

  const onboarding = useOnboarding();

  /**
   * Tab whose demo data has finished loading and is waiting for its one
   * automatic run.
   *
   * Deliberately *state set after `loadCsvData` resolves*, not a flag flipped
   * when the tab is created. A demo tab's snapshot already carries an
   * `inputFile` and a pipeline, so gating on those ran the pipeline before the
   * file had been read - at which point `resolveRunDelimiter()` falls back to
   * the global default delimiter instead of the tab's own detected one, and
   * every step dies with "… does not exist as a named header in the given CSV
   * data" (2026-09-30).
   */
  const [demoReadyTabId, setDemoReadyTabId] = useState<string | null>(null);

  /**
   * Sample-pipeline reveal (design 027 §11.2).
   *
   * A finished three-node pipeline appearing the instant you click teaches
   * nothing about *how* a step gets added, so the demo now installs itself one
   * step at a time with a caption naming the action that produced each step.
   *
   * **Entirely click-driven** (design 027 §11.2, second iteration): the first
   * timer-based pacing was still too fast, and no fixed pace fits every reader,
   * so the user advances with "下一步" and runs the pipeline with "跑一遍".
   */
  const [demoReveal, setDemoReveal] = useState<
    | {
        stage: "steps";
        tabId: string;
        steps: PipelineStep[];
        edges: PipelineEdge[];
        captions: string[];
        revealed: number;
      }
    | { stage: "running"; tabId: string }
    | null
  >(null);

  /**
   * Stable alias for the tab setter. `tabsHook` itself is rebuilt on every
   * render, so depending on it directly would restart the reveal's timer over
   * and over and the steps would never appear.
   */
  const setTabsDirect = tabsHook.setTabs;

  /**
   * Open `template` in a new tab, writing the embedded sample first when the
   * template ships its own data. Shared by the empty-state card, the help
   * centre and the template dialog's "apply", so all three behave identically.
   */
  const openSampleTemplate = useCallback(
    async (template: PipelineTemplate) => {
      try {
        const samplePath = await invoke<string>("ensure_sample_data");
        const branches = needsBranchSamples(template)
          ? await invoke<{ branch2: string; branch3: string }>(
              "ensure_branch_samples",
            )
          : undefined;
        const snapshot = resolveBuiltinSnapshot(template, samplePath, branches);
        const tab = deserializeTabSnapshot(snapshot);
        if (!tab) {
          showToast(t.templateImportFailed, "error");
          return;
        }

        // **Every** opening of the sample is click-driven. Gating the reveal on
        // "first time" was wrong: the flag is consumed by the very first test
        // run, after which the user only ever got the finished pipeline with no
        // way to see how it is built (2026-09-30). Opening the example is an
        // explicit request for the walkthrough, so it always plays.
        const fullSteps = tab.pipeline;
        const fullEdges = tab.edges || [];

        const newTabId = `tab-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;
        const newTab = {
          ...tab,
          id: newTabId,
          name: template.name,
          created: formatDateTime(new Date()),
          updated: formatDateTime(new Date()),
          // Start empty: the canvas shows just the input, and the user adds the
          // three steps themselves with the pill's button.
          pipeline: [],
          edges: [],
        };
        tabsHook.setTabs((prev) => [...prev, newTab]);
        tabsHook.setSelectedTabId(newTabId);
        setSelectedStep(null);
        onboarding.markSeen();

        if (snapshot.inputFile) {
          await tabsHook.loadCsvData(
            newTabId,
            snapshot.inputFile,
            snapshot.defaultDelimiter,
          );
        }

        if (fullSteps.length > 0) {
          setDemoReveal({
            stage: "steps",
            tabId: newTabId,
            steps: fullSteps,
            edges: fullEdges,
            captions: fullSteps.map(
              (step, index) => step.alias || `${index + 1}`,
            ),
            revealed: 0,
          });
        }
      } catch (error) {
        showToast(
          t.onboardingSampleFailed.replace("{error}", String(error)),
          "error",
        );
      }
    },
    [showToast, tabsHook, setSelectedStep, t, onboarding],
  );

  /**
   * The "see an example" action. Takes no arguments on purpose: it is wired
   * straight to `onClick`, and an optional parameter would silently receive the
   * click event.
   */
  const handleLoadDemo = useCallback(() => {
    void openSampleTemplate(getBuiltinDemoTemplate(t));
  }, [openSampleTemplate, t]);

  /**
   * Install one more demo step - or, once every step is on the canvas, run the
   * pipeline. Driven entirely by the reveal pill's button ("下一步" for the
   * steps, "跑一遍" for the last one): a fixed pace cannot fit every reader, so
   * the user sets it.
   *
   * `setTabs` directly rather than `updateTabPipeline`: installing the demo is
   * not a user edit, and three undo entries for it would be noise.
   */
  const handleAdvanceDemoReveal = useCallback(() => {
    if (demoReveal?.stage !== "steps") return;
    if (demoReveal.revealed >= demoReveal.steps.length) {
      // Last step is already on the canvas: run the finished pipeline.
      setDemoReveal({ stage: "running", tabId: demoReveal.tabId });
      setDemoReadyTabId(demoReveal.tabId);
      return;
    }
    const next = demoReveal.revealed + 1;
    setTabsDirect((prev) =>
      prev.map((tab) =>
        tab.id === demoReveal.tabId
          ? {
              ...tab,
              pipeline: demoReveal.steps.slice(0, next),
              edges: demoReveal.edges.slice(0, next),
              updated: formatDateTime(new Date()),
            }
          : tab,
      ),
    );
    setDemoReveal({ ...demoReveal, revealed: next });
  }, [demoReveal, setTabsDirect, setDemoReadyTabId]);

  // Clear the reveal pill once the demo's automatic run has finished.
  const demoRunStartedRef = useRef(false);
  useEffect(() => {
    if (isExecuting) {
      demoRunStartedRef.current = true;
      return;
    }
    if (demoRunStartedRef.current) {
      demoRunStartedRef.current = false;
      setDemoReveal(null);
    }
  }, [isExecuting]);

  /** Drop the animation and show (then run) the finished pipeline at once. */
  const handleSkipDemoReveal = useCallback(() => {
    if (demoReveal?.stage !== "steps") return;
    const reveal = demoReveal;
    setDemoReveal({ stage: "running", tabId: reveal.tabId });
    setTabsDirect((prev) =>
      prev.map((tab) =>
        tab.id === reveal.tabId
          ? {
              ...tab,
              pipeline: reveal.steps,
              edges: reveal.edges,
              updated: formatDateTime(new Date()),
            }
          : tab,
      ),
    );
    setDemoReadyTabId(reveal.tabId);
  }, [demoReveal, setTabsDirect]);

  // Run the freshly-opened demo exactly once, after its file has been read.
  useEffect(() => {
    if (!demoReadyTabId || demoReadyTabId !== tabsHook.selectedTabId) return;
    const tab = tabsHook.tabs.find(
      (candidate) => candidate.id === demoReadyTabId,
    );
    if (!tab || !tab.inputFile || tab.pipeline.length === 0) return;
    setDemoReadyTabId(null);
    void handleExecute();
    // `demoReadyTabId` is the trigger and `handleExecute` must be fresh (it
    // reads the current tab through its own closure), so both are listed.
  }, [demoReadyTabId, tabsHook.tabs, tabsHook.selectedTabId, handleExecute]);

  const handleApplyTemplate = useCallback(
    async (id: string) => {
      const template = templateStore.templates.find((tpl) => tpl.id === id);
      if (!template) {
        showToast("Template not found", "error");
        return;
      }
      // The sample-shipping demo carries a placeholder path until the sample
      // has been written, so it must go through the sample loader - otherwise
      // `loadCsvData` is handed "{{easy-csv-sample}}" and the tab comes up
      // empty (2026-09-30). A user's copy of the demo keeps that placeholder,
      // so this is detected on the placeholder rather than on the template id.
      if (needsSampleData(template)) {
        await openSampleTemplate(template);
        return;
      }
      const tab = deserializeTabSnapshot(template.snapshot);
      if (!tab) {
        showToast("Failed to apply template", "error");
        return;
      }
      const newTabId = `tab-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;
      const newTab = {
        ...tab,
        id: newTabId,
        name: template.name,
        created: formatDateTime(new Date()),
        updated: formatDateTime(new Date()),
      };
      tabsHook.setTabs((prev) => [...prev, newTab]);
      tabsHook.setSelectedTabId(newTabId);
      setSelectedStep(null);
      if (template.snapshot.inputFile) {
        await tabsHook.loadCsvData(
          newTabId,
          template.snapshot.inputFile,
          template.snapshot.defaultDelimiter,
        );
      }
      showToast(`${t.templateApplied}: ${template.name}`, "success");
    },
    [
      showToast,
      templateStore.templates,
      tabsHook,
      setSelectedStep,
      formatDateTime,
      t,
      openSampleTemplate,
    ],
  );

  /** Landing page "recent flows": pick a file, then replay the saved steps on it. */
  const handleReplayFlow = useCallback(
    async (templateId: string) => {
      const template = templateStore.templates.find((tpl) => tpl.id === templateId);
      if (!template) {
        showToast("Template not found", "error");
        return;
      }
      try {
        const picked = await openDialog({
          multiple: false,
          filters: [{ name: "CSV", extensions: ["csv", "tsv", "txt"] }],
        });
        if (!picked || Array.isArray(picked)) return;
        const tab = deserializeTabSnapshot({
          ...template.snapshot,
          inputFile: picked,
          data: undefined,
          headers: undefined,
        });
        if (!tab) {
          showToast("Failed to apply template", "error");
          return;
        }
        const newTabId = `tab-${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;
        const newTab = {
          ...tab,
          id: newTabId,
          name: template.name,
          created: formatDateTime(new Date()),
          updated: formatDateTime(new Date()),
        };
        tabsHook.setTabs((prev) => [...prev, newTab]);
        tabsHook.setSelectedTabId(newTabId);
        setSelectedStep(null);
        await tabsHook.loadCsvData(newTabId, picked, undefined);
        showToast(`${t.templateApplied}: ${template.name}`, "success");
      } catch (error) {
        showToast(`Failed to apply template: ${error}`, "error");
      }
    },
    [templateStore.templates, tabsHook, showToast, t, setSelectedStep, formatDateTime],
  );

  const handleRenameTemplate = useCallback(
    async (id: string, name: string, description?: string) => {
      await templateStore.renamePipelineTemplate(id, name, description);
    },
    [templateStore],
  );

  /**
   * "See an example" (design 027 §4.1): write the embedded sample next to the
   * user's data, open it in a new tab with the demo pipeline already wired up,
   * and remember the tab so it runs itself once the state has settled.
   *
   * Nothing here is destructive: `ensure_sample_data` is idempotent, and the
   * demo pipeline deliberately has no export step, so the automatic run cannot
   * write files to disk.
   */

  const confirmDeleteTemplate = useCallback(() => {
    if (templateToDelete) {
      void templateStore.deletePipelineTemplate(templateToDelete.id);
      setTemplateToDelete(null);
    }
  }, [templateStore, templateToDelete]);

  const handleExportTemplate = useCallback(
    async (id: string) => {
      const template = templateStore.templates.find((tpl) => tpl.id === id);
      if (!template) return;
      try {
        const file = buildWorkflowFile([
          {
            name: template.name,
            description: template.description,
            snapshot: withoutSnapshotData(template.snapshot),
          },
        ]);
        const filePath = await saveDialog({
          filters: [{ name: "EasyCSV Workflow", extensions: ["json"] }],
          defaultPath: `${template.name}.easycsv-flow.json`,
        });
        if (!filePath) return;
        await writeFile(
          filePath,
          new TextEncoder().encode(JSON.stringify(file, null, 2)),
        );
        showToast(`Exported: ${template.name}`, "success");
      } catch (error) {
        showToast(`Failed to export template: ${error}`, "error");
      }
    },
    [templateStore.templates, showToast],
  );

  /** "加入模板库" in the import dialog. */
  const handleAddWorkflowToLibrary = useCallback(async () => {
    if (!pendingWorkflowImport) return;
    const entries = pendingWorkflowImport.entries;
    try {
      for (const entry of entries) {
        await templateStore.savePipelineTemplate({
          id: `tpl-${Date.now()}-${Math.random().toString(36).slice(2, 11)}`,
          name: entry.name,
          description: entry.description,
          created: formatDateTime(new Date()),
          updated: formatDateTime(new Date()),
          snapshot: entry.snapshot,
        });
      }
      setPendingWorkflowImport(null);
      showToast(
        t.workflowImportedToLibrary.replace("{count}", String(entries.length)),
        "success",
      );
    } catch (error) {
      showToast(`Failed to import workflow: ${error}`, "error");
    }
  }, [pendingWorkflowImport, templateStore, formatDateTime, showToast, t]);

  /** "在当前标签页打开" in the import dialog (single-entry files only). */
  const handleOpenPendingWorkflowInTab = useCallback(() => {
    if (!pendingWorkflowImport) return;
    const count = applyWorkflowEntryToCurrentTab(
      pendingWorkflowImport.entries[0],
    );
    setPendingWorkflowImport(null);
    if (count > 0) {
      showToast(
        t.workflowOpenedInTab.replace("{count}", String(count)),
        "success",
      );
    } else {
      showToast(t.workflowImportFailed, "error");
    }
  }, [pendingWorkflowImport, applyWorkflowEntryToCurrentTab, showToast, t]);

  // Keyboard shortcuts
  useKeyboardShortcuts(
    {
      onOpenFile: handleOpenFile,
      onOpenNewTabWithFile: handleOpenNewTabWithFile,
      onSavePipeline: handleSavePipelineAndMarkSaved,
      onImportPipeline: handleOpenWorkflowFile,
      onExportPipeline: handleExportPipelineAndMarkSaved,
      onUndo: () => {
        pipeline.undo();
        setSelectedStep(null);
      },
      onRedo: () => {
        pipeline.redo();
        setSelectedStep(null);
      },
      onExecute: handleExecuteAndMarkSaved,
      onLogs: onToggleLogPanel,
      onResults: onToggleResultsPanel,
      onAI: () => viewDock.togglePanel("ai"),
      onCommandPalette: () => ui.setShowCommandPalette(!ui.showCommandPalette),
      onOpenTemplates: openTemplates,
    },
    {
      undoStackLength: pipeline.undoStack.length,
      redoStackLength: pipeline.redoStack.length,
      currentPipelineLength: tabsHook.getCurrentPipeline().length,
      isExecuting,
    },
    shortcutsUi.shortcuts,
  );

  // Memoized callbacks for HomeView (O-5)
  const onEdgesChange = useCallback(
    (tabId: string, edges: PipelineEdge[]) => {
      tabsHook.setTabs((prev) =>
        prev.map((tab) =>
          tab.id === tabId
            ? { ...tab, edges, updatedAt: formatDateTime(new Date()) }
            : tab,
        ),
      );
    },
    [tabsHook.setTabs],
  );

  const onInputPositionChange = useCallback(
    (tabId: string, position: { x: number; y: number }) => {
      tabsHook.setTabs((prev) =>
        prev.map((tab) =>
          tab.id === tabId
            ? {
                ...tab,
                inputPosition: position,
                updatedAt: formatDateTime(new Date()),
              }
            : tab,
        ),
      );
    },
    [tabsHook.setTabs],
  );

  // persist declared pipeline variables for the active tab.
  const onVariablesChange = useCallback(
    (next: PipelineVariable[]) => {
      tabsHook.setTabs((prev) =>
        prev.map((tab) =>
          tab.id === tabsHook.selectedTabId
            ? {
                ...tab,
                variables: next,
                updatedAt: formatDateTime(new Date()),
              }
            : tab,
        ),
      );
    },
    [tabsHook.setTabs, tabsHook.selectedTabId],
  );

  // Stable HomeView callbacks so the memoized HomeView (and the React Flow
  // canvas beneath it) do not re-render on unrelated context changes (theme,
  // language). Inline arrows below would otherwise defeat React.memo.
  const currentTab = tabsHook.getCurrentTab();

  const currentSnapshot = useMemo(
    () =>
      currentTab
        ? {
            steps: (currentTab.pipeline || []).map(stripStepCommand),
            edges: currentTab.edges || [],
          }
        : undefined,
    [currentTab],
  );

  const onOpenRecentFile = useCallback(
    async (filePath: string) => {
      const fileExists = await invoke<boolean>("file_exists", { filePath });
      if (fileExists) {
        tabsHook.loadCsvData(tabsHook.selectedTabId, filePath);
      } else {
        const updated = tabsHook.recentFiles.filter((f) => f.path !== filePath);
        tabsHook.setRecentFiles(updated);
        try {
          await invoke("save_recent_files", {
            recentFiles: JSON.stringify(updated, null, 2),
          });
        } catch {
          /* ignore: pruning the recent-files list is best-effort */
        }
        showToastRef.current("File does not exist", "info");
      }
    },
    [tabsHook, showToastRef],
  );

  const onHelp = useCallback(() => {
    ui.setHelpCommandName(t.helpCenter);
    ui.setHelpContent(getHelpContent(effectiveLanguage));
    ui.setShowHelp(true);
  }, [effectiveLanguage, t.helpCenter, ui]);

  const onShowSettings = useCallback(() => ui.setShowSettingsDialog(true), []);

  /** Export the filtered log lines the drawer shows (design 071 §2.5). */
  const handleExportLogs = useCallback(
    async (text: string) => {
      if (!text.trim()) return;
      try {
        const path = await saveDialog({
          title: t.logExport,
          defaultPath: "easy-csv-logs.log",
          filters: [{ name: "Log", extensions: ["log"] }],
        });
        if (!path) return;
        await writeFile(path, new TextEncoder().encode(text));
        showToastRef.current(t.logExportSuccess, "success");
      } catch (error) {
        showToastRef.current(`Failed to export logs: ${error}`, "error");
      }
    },
    [showToastRef, t],
  );

  const handleOpenLogsDir = useCallback(() => {
    invoke("reveal_logs_dir").catch((error) =>
      showToastRef.current(`Failed to open log folder: ${error}`, "error"),
    );
  }, [showToastRef]);

  /** Re-run the pipeline that produced a log run group. */
  const handleRerunFromLog = useCallback(
    (tabId: string) => void runTab(tabId),
    [runTab],
  );

  // Settings save themselves on change (useAppSettings). Two of them have
  // follow-up work that has to wait until the write has landed.
  const handleUpdateSourceChange = useCallback(
    async (value: UpdateSource) => {
      await settings.setUpdateSource(value);
      // The plugin group is already mounted while the dialog is open; nudge it
      // so a changed plugin source takes effect without reopening settings.
      setPluginCatalogRevision((revision) => revision + 1);
    },
    [settings.setUpdateSource],
  );

  const handleLogRetentionDaysChange = useCallback(
    async (value: number) => {
      await settings.setLogRetentionDays(value);
      await refreshRetention();
    },
    [settings.setLogRetentionDays, refreshRetention],
  );

  const hasInputFile = !!tabsHook.getCurrentTab()?.inputFile;

  const currentPipelineLength = tabsHook.getCurrentPipeline().length;

  // --- First-run onboarding (design 027 §4.2) ---
  // The guide card shows only for the first file the user opens, and only
  // while they have not added a step yet; adding one marks it seen for good.
  // (`onboarding` itself is created above, next to `handleLoadDemo`.)
  const showOnboardingGuide =
    !onboarding.seen && hasInputFile && currentPipelineLength === 0;
  useAutoDismissOnboarding(
    onboarding.seen,
    hasInputFile && currentPipelineLength > 0,
    onboarding.markSeen,
  );

  /**
   * Caption pill for the sample pipeline's step-by-step reveal. **Always
   * visible while the reveal is on** - including before the first step, which
   * is where the user learns that the pill's button is how the pipeline gets
   * built. The counter is the step the *next* click will add.
   */
  const demoRevealPill = useMemo(() => {
    if (!demoReveal) return null;
    if (demoReveal.stage === "running") {
      return { caption: t.onboardingDemoRevealRunning };
    }
    const total = demoReveal.steps.length;
    const isComplete = demoReveal.revealed >= total;
    return {
      // Before the last click this names the step that click will add; once
      // everything is installed it points at the run button.
      caption: isComplete
        ? t.onboardingDemoRevealReady
        : demoReveal.captions[demoReveal.revealed],
      progress: { installed: demoReveal.revealed, total },
      isComplete,
    };
  }, [demoReveal, t]);

  // Command palette items
  const paletteItems = useMemo<PaletteItem[]>(() => {
    const tabs: PaletteItem[] = tabsHook.tabs.map((tab) => ({
      id: `tab-${tab.id}`,
      label: tab.name,
      description: tab.inputFile || tab.id,
      groupIcon: NotebookTabs,
      source: "tab",
      group: t.paletteTabs,
      onSelect: () => tabsHook.setSelectedTabId(tab.id),
    }));

    const recent: PaletteItem[] = tabsHook.recentFiles.map((file) => ({
      id: `recent-${file.path}`,
      label: file.name,
      description: file.path,
      groupIcon: FileClock,
      source: "file",
      group: t.recentFiles,
      onSelect: () => onOpenRecentFile(file.path),
    }));

    const commands: PaletteItem[] = xanCommands.map((cmd) => {
      return {
        id: `cmd-${cmd.id}`,
        label: cmd.name,
        description:
          effectiveLanguage === "zh" ? cmd.descriptionCn : cmd.description,
        // Include the English name, category and description so English input
        // still matches even while the UI (descriptions) is localized to zh.
        keywords: `${cmd.name} ${cmd.category} ${cmd.description}`,
        groupIcon: Command,
        source: "command" as const,
        category: cmd.category,
        group: t.paletteCommands,
        onSelect: () => handleCommandClick(cmd),
        onHelp: () => showCommandHelp(cmd.name),
      };
    });

    // Design 073: steps of the current tab are searchable from the same field
    // (the old Ctrl+F overlay only did this). Selecting one centres the node.
    const steps: PaletteItem[] = tabsHook.getCurrentPipeline().map((step) => {
      const params = Object.entries(step.parameters)
        .filter(
          ([, value]) =>
            value !== undefined &&
            value !== "" &&
            value !== false &&
            (!Array.isArray(value) || value.length > 0),
        )
        .slice(0, 3)
        .map(([key, value]) => {
          const text = Array.isArray(value) ? value.join(", ") : String(value);
          return `${key} ${text}`;
        })
        .join(" · ");
      const commandName = step.command.name;
      return {
        id: `step-${step.id}`,
        label: step.alias || commandName,
        description: params ? `${commandName} · ${params}` : commandName,
        keywords: `${commandName} ${step.alias ?? ""} ${params}`,
        group: t.paletteSteps,
        source: "step" as const,
        onSelect: () => {
          setSelectedStep(step);
          window.dispatchEvent(
            new CustomEvent(FOCUS_STEP_EVENT, { detail: step.id }),
          );
        },
      };
    });

    return [...steps, ...tabs, ...recent, ...commands];
  }, [
    t,
    effectiveLanguage,
    tabsHook.tabs,
    tabsHook.recentFiles,
    tabsHook.getCurrentPipeline,
    handleCommandClick,
    showCommandHelp,
    onOpenRecentFile,
    setSelectedStep,
  ]);

  return (
    <ToolRunProvider runs={toolRuns.runs} actions={toolRuns.actions}>
      <>
        {
          <div
            className="app-window h-screen relative overflow-hidden"
            style={{ clipPath: "inset(0 round 8px)" }}
          >
            <WindowResizeHandles />
            <header
              ref={headerRef}
              className={
                usesCustomTitleBar
                  ? "app-header app-titlebar absolute top-0 left-0 right-0 h-9 flex items-center pl-3 z-chrome"
                  : "app-header absolute top-0 left-0 right-0 h-9 flex items-center px-4 gap-4 z-chrome"
              }
              onContextMenu={(e) => e.preventDefault()}
              // The whole bar moves the window and double-clicks to maximise —
              // `useWindowDrag` owns both gestures (buttons and menu items opt
              // out by selector). The attribute is declarative only: Tauri's
              // own drag script is pre-empted on purpose, because two drag
              // implementations in a row leave the window chasing the cursor.
              data-tauri-drag-region={usesCustomTitleBar ? "deep" : undefined}
            >
              <div ref={switchWrapRef} className="mr-1 flex-none">
                <ViewModeSwitch
                  value={viewMode}
                  onChange={setViewMode}
                  onNotify={(message) => showToast(message, "info")}
                />
              </div>
              {!isSimpleMode && (
                <CommandBar
                  items={paletteItems}
                  isOpen={ui.showCommandPalette}
                  onOpenChange={ui.setShowCommandPalette}
                  highlight={showOnboardingGuide}
                />
              )}
              <div className="flex min-w-0 flex-1 items-center">
                <MainMenu
                  activeMenu={ui.activeMenu}
                  setActiveMenu={ui.setActiveMenu}
                  isMenuActivated={ui.isMenuActivated}
                  setIsMenuActivated={ui.setIsMenuActivated}
                  undoStack={pipeline.undoStack}
                  redoStack={pipeline.redoStack}
                  onUndo={() => {
                    pipeline.undo();
                    setSelectedStep(null);
                  }}
                  onRedo={() => {
                    pipeline.redo();
                    setSelectedStep(null);
                  }}
                  tabs={tabsHook.tabs}
                  runs={execution.runs}
                  currentTabId={tabsHook.selectedTabId}
                  onSelectTab={tabsHook.setSelectedTabId}
                  onRunTab={handleRunTab}
                  branchesByTab={branchesByTab}
                  onCancelTab={handleCancelTab}
                  onOpenFile={handleOpenFile}
                  onOpenNewTabWithFile={handleOpenNewTabWithFile}
                  onSavePipeline={handleSavePipelineAndMarkSaved}
                  onUseOrSaveTemplate={openTemplates}
                  onLoadDemo={handleLoadDemo}
                  onHelp={onHelp}
                  onReportIssue={() =>
                    void handleOpenUrl(
                      "https://github.com/tansen87/easy-csv/issues/",
                    )
                  }
                  onCheckUpdate={() => void checkForUpdates()}
                  onShowAbout={() => setShowAbout(true)}
                  onShowSettings={onShowSettings}
                  onOpenPalette={() => ui.setShowCommandPalette(true)}
                  onOpenCsvDiff={() => {
                    // Design 085: the comparison is a workspace view, so its
                    // menu entry stays reachable while it is open. Picking it
                    // again must not wipe the file slots and the result.
                    if (ui.showCsvDiff) return;
                    ui.setCsvDiffInitialFileA(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowCsvDiff(true);
                  }}
                  onOpenCsvEncoding={() => {
                    ui.setCsvEncodingInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowCsvEncoding(true);
                  }}
                  onOpenSeparateCsv={() => {
                    ui.setSeparateCsvInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowSeparateCsv(true);
                  }}
                  onOpenCleanChars={() => {
                    ui.setCleanCharsInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowCleanChars(true);
                  }}
                  onOpenSplitLines={() => {
                    ui.setSplitLinesInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowSplitLines(true);
                  }}
                  onOpenBatchSearch={() => {
                    ui.setBatchSearchInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowBatchSearch(true);
                  }}
                  onOpenEnumerateByGroup={() => {
                    ui.setEnumerateByGroupInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowEnumerateByGroup(true);
                  }}
                  onOpenCatCsv={() => {
                    ui.setCatCsvInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowCatCsv(true);
                  }}
                  onOpenConvertFormat={() => {
                    ui.setConvertFormatInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowConvertFormat(true);
                  }}
                  onOpenCsvToExcel={() => {
                    ui.setCsvToExcelInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowCsvToExcel(true);
                  }}
                  onOpenMergeExcel={() => {
                    ui.setMergeExcelInitialInput(
                      tabsHook.getCurrentTab()?.inputFile || undefined,
                    );
                    ui.setShowMergeExcel(true);
                  }}
                  isExecuting={isExecuting}
                  maxConcurrentRuns={settings.maxConcurrentRuns}
                  isCheckingUpdate={updater.isChecking}
                  hasUpdate={!!updater.updateInfo?.available}
                  updateVersion={updater.updateInfo?.version}
                  currentVersion={
                    updater.appVersion ?? updater.updateInfo?.currentVersion
                  }
                  showSettingsDialog={ui.showSettingsDialog}
                  viewMode={viewMode}
                  showLogErrorBadge={
                    !ui.showLogPanel && logs.some((l) => l.type === "error")
                  }
                  currentPipelineLength={tabsHook.getCurrentPipeline().length}
                  toolRuns={toolRuns.runs}
                  showLogPanel={ui.showLogPanel}
                  onToggleLogPanel={onToggleLogPanel}
                  activeViewPanel={viewDock.activePanel}
                  onSelectViewPanel={viewDock.togglePanel}
                />
              </div>
              {usesCustomTitleBar && <WindowControls />}
            </header>

            <main className="absolute inset-0 flex flex-col overflow-hidden">
              <div className="flex flex-1 overflow-hidden">
                <div className="min-w-0 flex-1">
                  <HomeView
                    viewMode={viewMode}
                    onRunAndExport={handleRunAndExportSimple}
                    simpleExportFormat={settings.simpleExportFormat}
                    simpleExportDelimiter={settings.simpleExportDelimiter}
                    onOpenExportFolder={(path) => {
                      void invoke("reveal_paths", { paths: [path] }).catch(
                        () => {},
                      );
                    }}
                    isSimpleExporting={isSimpleExporting}
                    onCancelSimpleExport={handleCancelSimpleExport}
                    tabs={tabsHook.tabs}
                    selectedTabId={tabsHook.selectedTabId}
                    onTabChange={tabsHook.setSelectedTabId}
                    onRemoveTab={handleRemoveTab}
                    onRenameTab={tabsHook.renameTab}
                    onAddCommand={handleCommandClick}
                    onStepClick={handleStepClick}
                    onStepUpdate={handleStepUpdate}
                    onStepAliasUpdate={handleStepAliasUpdate}
                    onStepDelete={handleStepRemove}
                    onTableDelete={handleClearInputData}
                    onSimpleReorder={handleSimpleReorder}
                    onSimpleDuplicateStep={handleSimpleDuplicateStep}
                    onPipelineReorder={pipeline.updateTabPipeline}
                    onEdgesChange={onEdgesChange}
                    onInputPositionChange={onInputPositionChange}
                    onOpenFile={handleOpenFile}
                    onImportPipeline={() => void handleOpenWorkflowFile()}
                    onOpenUrl={handleOpenUrl}
                    tasks={{
                      mergeCsv: () => {
                        ui.setCatCsvInitialInput(
                          tabsHook.getCurrentTab()?.inputFile || undefined,
                        );
                        ui.setShowCatCsv(true);
                      },
                      mergeExcel: () => {
                        ui.setMergeExcelInitialInput(
                          tabsHook.getCurrentTab()?.inputFile || undefined,
                        );
                        ui.setShowMergeExcel(true);
                      },
                      batchSearch: () => {
                        ui.setBatchSearchInitialInput(
                          tabsHook.getCurrentTab()?.inputFile || undefined,
                        );
                        ui.setShowBatchSearch(true);
                      },
                      convertFormat: () => {
                        ui.setConvertFormatInitialInput(
                          tabsHook.getCurrentTab()?.inputFile || undefined,
                        );
                        ui.setShowConvertFormat(true);
                      },
                      diffCsv: () => {
                        ui.setCsvDiffInitialFileA(
                          tabsHook.getCurrentTab()?.inputFile || undefined,
                        );
                        ui.setShowCsvDiff(true);
                      },
                      splitBadRows: () => {
                        ui.setSeparateCsvInitialInput(
                          tabsHook.getCurrentTab()?.inputFile || undefined,
                        );
                        ui.setShowSeparateCsv(true);
                      },
                    }}
                    branchProgress={currentRun?.branch ?? null}
                    executionStates={executionStates}
                    showProgressBar={!!currentRun?.showProgress}
                    otherRunningCount={otherRunningCount}
                    tabRuns={execution.runs}
                    isExecuting={isExecuting}
                    onCancelExecution={() =>
                      void execution.cancelRun(tabsHook.selectedTabId)
                    }
                    recentFiles={tabsHook.recentFiles}
                    onOpenRecentFile={onOpenRecentFile}
                    recentFlows={[...templateStore.templates]
                      .sort((a, b) =>
                        (b.updated || "").localeCompare(a.updated || ""),
                      )
                      .slice(0, 5)
                      .map((tpl) => ({
                        id: tpl.id,
                        name: tpl.name,
                        updated: tpl.updated,
                        stepCount: tpl.snapshot.pipeline.length,
                      }))}
                    onOpenFlow={(flowId) => void handleReplayFlow(flowId)}
                    reactFlowInstanceRef={reactFlowInstanceRef}
                    pipelineSavedAt={pipelineSavedAt}
                    doubleClickFitView={settings.doubleClickFitView}
                    onSavePipeline={handleSavePipelineAndMarkSaved}
                    onSaveIntermediate={handleSaveIntermediateAsInput}
                    onRunFromStep={handleRunFromStep}
                    delimiter={tabsHook.getCurrentTab()?.defaultDelimiter}
                    delimiterMode={delimiterMode}
                    delimiterSource={tabsHook.getCurrentTab()?.delimiterSource}
                    delimiterConfidence={
                      tabsHook.getCurrentTab()?.delimiterConfidence
                    }
                    inputFormat={tabsHook.getCurrentTab()?.inputFormat}
                    sourceTable={tabsHook.getCurrentTab()?.sourceTable}
                    onDelimiterChange={onDelimiterModeChange}
                    hideCanvasStatus={ui.showCsvDiff}
                    showOnboardingGuide={showOnboardingGuide}
                    commandCount={xanCommands.length}
                    onOpenCommandSearch={() => ui.setShowCommandPalette(true)}
                    onShowCommandHelp={showCommandHelp}
                    onOpenAIPanel={() => viewDock.openPanel("ai")}
                    onLoadDemo={handleLoadDemo}
                    onDismissOnboardingGuide={onboarding.markSeen}
                    demoReveal={demoRevealPill}
                    onAdvanceDemoReveal={handleAdvanceDemoReveal}
                    onSkipDemoReveal={handleSkipDemoReveal}
                  />
                </div>

                {!isSimpleMode && !isEmptyState && (
                  <ViewDock
                    activePanel={viewDock.activePanel}
                    onSelectPanel={viewDock.togglePanel}
                    width={viewDock.panelWidth}
                    onWidthChange={viewDock.setWidth}
                  >
                    {viewDock.activePanel === "profile" && (
                      <DataProfilePanel
                        filePath={tabsHook.getCurrentTab()?.inputFile || ""}
                        delimiter={tabsCtl.resolveRunDelimiter()}
                        isVisible
                        onClose={viewDock.closeDock}
                      />
                    )}
                    {viewDock.activePanel === "version" && (
                      <VersionControlPanel
                        versions={versionsHook.getCurrentVersions()}
                        currentVersionId={
                          tabsHook.getCurrentTab()?.currentVersionId
                        }
                        currentSnapshot={currentSnapshot}
                        onSaveVersion={handleSaveVersionAndMarkSaved}
                        onRestoreVersion={versionsHook.restoreVersion}
                        onDeleteVersion={versionsHook.deleteVersion}
                        onAddTag={versionsHook.addTag}
                        onRemoveTag={versionsHook.removeTag}
                        onRenameVersion={versionsHook.renameVersion}
                        onClearAllVersions={versionsHook.clearAllVersions}
                        isSaving={versionsHook.isSavingVersion}
                        onClose={viewDock.closeDock}
                      />
                    )}
                    {viewDock.activePanel === "variables" && (
                      <VariablePanel
                        steps={tabsHook.getCurrentTab()?.pipeline || []}
                        variables={tabsHook.getCurrentTab()?.variables || []}
                        onChange={onVariablesChange}
                        onClose={viewDock.closeDock}
                      />
                    )}
                    {/* Kept mounted regardless of the active panel so the conversation state
                      survives switching dock tabs. */}
                    <AIPanel
                      isVisible={viewDock.activePanel === "ai"}
                      onClose={() => {
                        viewDock.closeDock();
                        setAiHistoryOpen(false);
                      }}
                      historyOpen={aiHistoryOpen}
                      onHistoryOpenChange={setAiHistoryOpen}
                      context={{
                        headers: tabsHook.getCurrentTab()?.headers || [],
                        pipelineSteps: tabsHook.getCurrentPipeline().length,
                        inputFile: tabsHook.getCurrentTab()?.inputFile,
                      }}
                      onAddCommand={handleCommandClick}
                      onAddCommands={handleCommandsClick}
                    />
                  </ViewDock>
                )}
              </div>
            </main>

            {!isSimpleMode && !isEmptyState && (
              <BottomDock
                open={ui.showLogPanel}
                activeTab={
                  dockRunsActive
                    ? "runs"
                    : dockResultIndex >= 0
                      ? `result:${dockResultIndex}`
                      : "logs"
                }
                onTabChange={(tab) => {
                  setBottomDockTab(tab);
                  if (tab.startsWith("result")) setResultsUnseen(false);
                }}
                onClose={() => ui.setShowLogPanel(false)}
                tabs={dockTabs}
                preferredHeight={
                  dockRunsActive
                    ? Math.min(460, 90 + runBranches.length * 34)
                    : dockResultIndex >= 0
                      ? resultPanelHeight(
                          resultPreview[dockResultIndex].rows.length,
                        )
                      : undefined
                }
                meta={
                  dockRunsActive ? (
                    <RunMeta branches={runBranches} />
                  ) : dockResultIndex >= 0 ? (
                    <>
                      <ResultMeta
                        result={resultPreview[dockResultIndex]}
                        index={dockResultIndex}
                      />
                      {currentRun?.unselectedBranchCount ? (
                        <button
                          type="button"
                          onClick={() =>
                            handleRunTab(
                              tabsHook.selectedTabId,
                              currentRun.unselectedBranchIndexes ?? [],
                            )
                          }
                          className="shrink-0 text-[10px] font-medium text-primary transition-colors hover:text-primary/75"
                        >
                          {t.runRemaining}
                        </button>
                      ) : null}
                    </>
                  ) : null
                }
                panel={
                  dockRunsActive ? (
                    <RunPanel
                      branches={runBranches}
                      unselectedCount={currentRun?.unselectedBranchCount ?? 0}
                      unselectedIndexes={
                        currentRun?.unselectedBranchIndexes ?? []
                      }
                      hasResult={(branchIndex) =>
                        resultPreview.some(
                          (result) => result.branchIndex === branchIndex,
                        )
                      }
                      onOpenResult={(branchIndex) => {
                        const index = resultPreview.findIndex(
                          (result) => result.branchIndex === branchIndex,
                        );
                        if (index < 0) return;
                        setBottomDockTab(`result:${index}`);
                        setResultsUnseen(false);
                      }}
                      onRerun={(branchIndex) =>
                        handleRunTab(tabsHook.selectedTabId, [branchIndex])
                      }
                      onRunRemaining={(indexes) =>
                        handleRunTab(tabsHook.selectedTabId, indexes)
                      }
                      onCancelRun={() =>
                        void execution.cancelRun(tabsHook.selectedTabId)
                      }
                    />
                  ) : dockResultIndex >= 0 ? (
                    <ResultsPanel result={resultPreview[dockResultIndex]} />
                  ) : null
                }
                dockState={session.panelStates.logPanel}
                onDockChange={(patch) =>
                  session.updatePanelState("logPanel", patch)
                }
                rightInset={viewDock.dockWidth}
              >
                <LogPanel
                  embedded
                  embeddedActive={!dockRunsActive && dockResultIndex < 0}
                  logs={logs}
                  onClear={clearLogs}
                  onRemoveLog={removeLog}
                  isVisible={ui.showLogPanel}
                  onClose={() => ui.setShowLogPanel(false)}
                  onShowHistory={() => {
                    dialogs.open("history");
                    executionHistory.loadHistory();
                  }}
                  onExport={(text) => void handleExportLogs(text)}
                  onOpenLogsDir={handleOpenLogsDir}
                  onRerun={handleRerunFromLog}
                  selectedTabId={tabsHook.selectedTabId}
                  tabs={tabsHook.tabs}
                />
              </BottomDock>
            )}

            <ExecutionHistoryDialog
              isOpen={dialogs.isOpen("history")}
              onClose={() => dialogs.close("history")}
              history={executionHistory.history}
              loading={executionHistory.loading}
              onRefresh={executionHistory.loadHistory}
            />

            <ChartPanel
              config={ui.chartsByTab[tabsHook.selectedTabId]?.config ?? null}
              series={ui.chartsByTab[tabsHook.selectedTabId]?.series ?? []}
              isVisible={!isSimpleMode && ui.showChartPanel}
              onClose={() => ui.setShowChartPanel(false)}
              dockState={session.panelStates.chartPanel}
              onDockChange={(patch) =>
                session.updatePanelState("chartPanel", patch)
              }
              capsuleY={collapsedStack.chartPanel}
              capsuleRight={8 + viewDock.dockWidth}
              chartState={ui.chartsByTab[tabsHook.selectedTabId] ?? null}
            />

            <HelpDialog
              isOpen={ui.showHelp}
              onClose={() => ui.setShowHelp(false)}
              commandName={ui.helpCommandName}
              content={ui.helpContent}
            />

            <AboutDialog
              isOpen={showAbout}
              onClose={() => setShowAbout(false)}
            />

            <ToastContainer toasts={toasts} onRemove={removeToastRef.current} />

            <SettingsDialog
              isOpen={ui.showSettingsDialog}
              onClose={() => {
                settings.flushPending();
                ui.setShowSettingsDialog(false);
              }}
              delimiterMode={delimiterMode}
              onDelimiterModeChange={onDelimiterModeChange}
              noHeaders={settings.noHeaders}
              onNoHeadersChange={settings.setNoHeaders}
              simpleExportFormat={settings.simpleExportFormat}
              onSimpleExportFormatChange={settings.setSimpleExportFormat}
              simpleExportDelimiter={settings.simpleExportDelimiter}
              onSimpleExportDelimiterChange={settings.setSimpleExportDelimiter}
              systemNotification={settings.systemNotification}
              onSystemNotificationChange={settings.setSystemNotification}
              minimizeToTray={settings.minimizeToTray}
              onMinimizeToTrayChange={settings.setMinimizeToTray}
              doubleClickFitView={settings.doubleClickFitView}
              onDoubleClickFitViewChange={settings.setDoubleClickFitView}
              restoreSession={settings.restoreSession}
              onRestoreSessionChange={settings.setRestoreSession}
              autoCheckUpdate={settings.autoCheckUpdate}
              onAutoCheckUpdateChange={settings.setAutoCheckUpdate}
              updateSource={settings.updateSource}
              onUpdateSourceChange={handleUpdateSourceChange}
              catalogRevision={pluginCatalogRevision}
              maxConcurrentRuns={settings.maxConcurrentRuns}
              onMaxConcurrentRunsChange={settings.setMaxConcurrentRuns}
              executionHistoryLimit={settings.executionHistoryLimit}
              onExecutionHistoryLimitChange={settings.setExecutionHistoryLimit}
              logRetentionDays={settings.logRetentionDays}
              onLogRetentionDaysChange={handleLogRetentionDaysChange}
              autoShowLogPanel={settings.autoShowLogPanel}
              onAutoShowLogPanelChange={settings.setAutoShowLogPanel}
              onOpenLogsDir={handleOpenLogsDir}
              onResetOnboarding={onboarding.reset}
              shortcuts={shortcutsUi.shortcuts}
              onShortcutChange={shortcutsUi.setShortcut}
              onResetShortcuts={shortcutsUi.resetShortcuts}
              aiConfig={aiConfig}
              onAIConfigChange={handleAIConfigChange}
              showToast={showToast}
            />

            <UpdateDialog
              isOpen={ui.showUpdateDialog}
              onClose={() => ui.setShowUpdateDialog(false)}
              updateInfo={updater.updateInfo}
              installForm={updater.installForm}
              isInstalling={updater.isInstalling}
              progress={updater.progress}
              error={updater.error}
              onInstall={() => void updater.install()}
            />

            {/* One-time guidance: without xan almost every command fails, so this
              is worth interrupting for exactly once per launch. */}
            {xanCheck.missingXan && (
              <PluginSetupDialog
                onClose={xanCheck.dismiss}
                onInstalled={xanCheck.recheck}
              />
            )}

            <ConfirmDialog
              isOpen={ui.showRefreshDialog}
              title={t.refreshTitle}
              message={t.refreshMessage}
              confirmLabel={t.historyRefresh}
              onConfirm={() => {
                ui.setShowRefreshDialog(false);
                window.location.reload();
              }}
              onCancel={() => ui.setShowRefreshDialog(false)}
            />

            {/* Several branches - or another tab - overwriting the same output file */}
            <ConfirmDialog
              isOpen={overwriteConfirm !== null}
              title={
                overwriteConfirm?.reason === "crossTab"
                  ? t.crossTabOverwriteTitle
                  : t.branchOverwriteTitle
              }
              message={
                overwriteConfirm
                  ? overwriteConfirm.reason === "crossTab"
                    ? t.crossTabOverwriteMessage
                        .replace("{name}", overwriteConfirm.otherTabName ?? "")
                        .replace("{path}", overwriteConfirm.outputPath)
                    : t.branchOverwriteMessage.replace(
                        "{count}",
                        String(overwriteConfirm.branchCount),
                      )
                  : ""
              }
              detail={
                overwriteConfirm?.reason === "crossTab"
                  ? undefined
                  : overwriteConfirm?.outputPath
              }
              confirmLabel={t.overwrite}
              onConfirm={() => void confirmOverwriteExecution()}
              onCancel={cancelOverwriteExecution}
            />

            <PipelineTemplateDialog
              isOpen={showTemplateDialog}
              onClose={() => dialogs.close("templates")}
              templates={templateStore.templates}
              canSave={currentPipelineLength > 0}
              currentStepCount={currentPipelineLength}
              defaultName={tabsHook.getCurrentTab()?.name || "Pipeline"}
              onSave={(name, description) =>
                void handleUseOrSaveTemplate(name, description)
              }
              onApply={(id) => void handleApplyTemplate(id)}
              onRename={(id, name, description) =>
                void handleRenameTemplate(id, name, description)
              }
              onDelete={(id) => {
                const tpl = templateStore.templates.find((t) => t.id === id);
                if (tpl) setTemplateToDelete(tpl);
              }}
              onExport={(id) => void handleExportTemplate(id)}
              onImport={() => void handleOpenWorkflowFile()}
              onExportWorkflow={() => void handleExportWorkflow()}
            />

            <WorkflowImportDialog
              isOpen={pendingWorkflowImport !== null}
              fileName={pendingWorkflowImport?.fileName ?? ""}
              entries={pendingWorkflowImport?.entries ?? []}
              onAddToLibrary={() => void handleAddWorkflowToLibrary()}
              onOpenInCurrentTab={handleOpenPendingWorkflowInTab}
              onCancel={() => setPendingWorkflowImport(null)}
            />

            <ConfirmDialog
              isOpen={templateToDelete !== null}
              title={t.confirmDeleteTemplate}
              message={t.confirmDeleteTemplateBody}
              detail={templateToDelete?.name}
              tone="danger"
              confirmLabel={t.templateDelete}
              onConfirm={confirmDeleteTemplate}
              onCancel={() => setTemplateToDelete(null)}
            />

            <CsvDiffDialog
              isOpen={ui.showCsvDiff}
              onClose={() => ui.setShowCsvDiff(false)}
              initialFileA={ui.csvDiffInitialFileA}
              onShowToast={showToast}
            />

            <CsvEncodingDialog
              isOpen={ui.showCsvEncoding}
              onClose={() => ui.setShowCsvEncoding(false)}
              initialInputFile={ui.csvEncodingInitialInput}
              onShowToast={showToast}
            />

            <SeparateCSVDialog
              isOpen={ui.showSeparateCsv}
              onClose={() => ui.setShowSeparateCsv(false)}
              initialInputFile={ui.separateCsvInitialInput}
              defaultDelimiter={settings.defaultDelimiter}
              onDefaultDelimiterChange={settings.setDefaultDelimiter}
              onShowToast={showToast}
            />

            <CleanCharsDialog
              isOpen={ui.showCleanChars}
              onClose={() => ui.setShowCleanChars(false)}
              initialInputFile={ui.cleanCharsInitialInput}
              onShowToast={showToast}
            />

            <SplitLinesDialog
              isOpen={ui.showSplitLines}
              onClose={() => ui.setShowSplitLines(false)}
              initialInputFile={ui.splitLinesInitialInput}
              onShowToast={showToast}
            />

            <BatchSearchDialog
              isOpen={ui.showBatchSearch}
              onClose={() => ui.setShowBatchSearch(false)}
              initialInputFile={ui.batchSearchInitialInput}
              defaultDelimiter={settings.defaultDelimiter}
              onShowToast={showToast}
            />

            <EnumerateByGroupDialog
              isOpen={ui.showEnumerateByGroup}
              onClose={() => ui.setShowEnumerateByGroup(false)}
              initialInputFile={ui.enumerateByGroupInitialInput}
              defaultDelimiter={settings.defaultDelimiter}
              onShowToast={showToast}
            />

            <CsvToExcelDialog
              isOpen={ui.showCsvToExcel}
              onClose={() => ui.setShowCsvToExcel(false)}
              initialInputFile={ui.csvToExcelInitialInput}
              defaultDelimiter={settings.defaultDelimiter}
              onShowToast={showToast}
            />

            <CatCsvDialog
              isOpen={ui.showCatCsv}
              onClose={() => ui.setShowCatCsv(false)}
              initialInputFile={ui.catCsvInitialInput}
              onShowToast={showToast}
            />

            <ConvertFormatDialog
              isOpen={ui.showConvertFormat}
              onClose={() => ui.setShowConvertFormat(false)}
              initialInputFile={ui.convertFormatInitialInput}
              onShowToast={showToast}
            />

            <MergeExcelDialog
              isOpen={ui.showMergeExcel}
              onClose={() => ui.setShowMergeExcel(false)}
              initialInputFile={ui.mergeExcelInitialInput}
              onShowToast={showToast}
            />

            {duckdbTableDialog && (
              <DuckdbTableDialog
                filePath={duckdbTableDialog.filePath}
                tables={duckdbTableDialog.tables}
                onPick={(table) => resolveDuckdbTable(table)}
                onClose={() => resolveDuckdbTable(null)}
              />
            )}

            {variablePrompt && (
              <VariableValuesDialog
                prompt={variablePrompt}
                onConfirm={confirmVariables}
                onCancel={cancelVariables}
              />
            )}
          </div>
        }
      </>
    </ToolRunProvider>
  );
}

export default App;
