import React from "react";
import { createPortal } from "react-dom";
import {
  ChevronRight,
  ScrollText,
  Bot,
  Settings,
  Search,
} from "lucide-react";

import { PipelineStep } from "@/types/xan";
import type { RunSession, TabBranches } from "@/types/execution";
import { BranchPicker } from "@/components/menu/BranchPicker";
import { useLanguage } from "@/i18n";
import { Tooltip } from "@/components/ui/Tooltip";
import { cn } from "@/lib/utils";
import { usesCustomTitleBar } from "@/lib/platform";
import { formatRunningTime } from "@/components/ui/RunTimer";
import type { ToolRuns } from "@/hooks/useToolRuns";
import type { ViewPanelId, ViewPanelMenuItem } from "@/types/viewDock";
import type { ViewMode } from "@/hooks/useViewMode";

/** "0.8.0" → "v0.8.0"; an already-prefixed value is left as is. */
const withVersionPrefix = (version: string) =>
  version.startsWith("v") ? version : `v${version}`;

/**
 * Width of the run panel. 320 is what the branch picker needs for a checkbox,
 * a chain and a step count on one row (design 086 · A6).
 */
const RUN_PANEL_WIDTH = 320;

/**
 * Shell of all five dropdowns (design 054). Width follows the content instead
 * of a fixed 180: `min` keeps the 2-item menus from looking like a stub, `max`
 * stops a long localized label from turning the menu into a banner.
 */
const MENU_PANEL = cn(
  "absolute left-0 top-full z-50 mt-1.5 w-max min-w-[208px] max-w-[268px] rounded-[10px]",
  "border border-border bg-card p-1.5",
  "shadow-[0_12px_28px_-14px_rgba(0,0,0,0.22),0_1px_3px_rgba(0,0,0,0.05)]",
  "dark:shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)]",
);

/**
 * Quiet elapsed readout for a tool that is still running (design 077 · C): a
 * 4px dot plus the number. The word "运行中" only survives in the accessible
 * name — the row already sits under 「工具」, so the dot is enough of a signal.
 */
function ToolElapsed({ startedAt }: { startedAt: number }) {
  const [now, setNow] = React.useState(() => Date.now());
  React.useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 500);
    return () => window.clearInterval(id);
  }, []);
  const { value, unit } = formatRunningTime(Math.max(0, now - startedAt));
  return (
    <span className="flex shrink-0 items-center gap-1.5 font-mono text-[10px] tabular-nums text-muted-foreground/70">
      <span className="h-1 w-1 rounded-full bg-primary" aria-hidden="true" />
      <span>
        {value}
        {unit ? ` ${unit}` : ""}
      </span>
      <span className="sr-only">运行中</span>
    </span>
  );
}

/** The 12px underline that means "this entry has something open behind it". */
const OPEN_UNDERLINE =
  "absolute bottom-0.5 left-1/2 h-0.5 w-3 -translate-x-1/2 rounded-full bg-primary";

interface MainMenuProps {
  activeMenu: "file" | "edit" | "view" | "tools" | "help" | null;
  setActiveMenu: (
    menu: "file" | "edit" | "view" | "tools" | "help" | null,
  ) => void;
  isMenuActivated: boolean;
  setIsMenuActivated: (activated: boolean) => void;
  undoStack: Array<{ pipeline: PipelineStep[] }>;
  redoStack: Array<{ pipeline: PipelineStep[] }>;
  onUndo: () => void;
  onRedo: () => void;
  /** Tab strip + run registry backing the execute menu. */
  tabs: { id: string; name: string }[];
  runs: Record<string, RunSession>;
  currentTabId: string;
  /** Switch to a tab without running it (clicking a running row). */
  onSelectTab: (tabId: string) => void;
  /** Switch to a tab and start its run (clicking an idle row). */
  onRunTab: (tabId: string, selectedBranchIndexes?: number[]) => void;
  /**
   * Branch plan per tab, for the Execute menu's picker (design 086). A tab with
   * >1 branch shows "分支 ›" and opens the picker instead of running at once.
   */
  branchesByTab?: Record<string, TabBranches>;
  /** Cancel one tab's run (the "取消" button inside a running row). */
  onCancelTab: (tabId: string) => void;
  onOpenFile: () => void;
  onOpenNewTabWithFile: () => void;
  onSavePipeline: () => void;
  onImportPipeline: () => void;
  onExportPipeline: () => void;
  onUseOrSaveTemplate: () => void;
  /** Opens the built-in sample. Sits first in the Help menu. */
  onLoadDemo: () => void;
  onHelp: () => void;
  /** Opens the GitHub issues page for bug reports. */
  onReportIssue: () => void;
  onCheckUpdate: () => void;
  onShowAbout: () => void;
  onShowSettings: () => void;
  onOpenPalette: () => void;
  onOpenCsvDiff: () => void;
  onOpenCsvEncoding: () => void;
  onOpenSeparateCsv: () => void;
  onOpenCleanChars: () => void;
  onOpenSplitLines: () => void;
  onOpenEnumerateByGroup: () => void;
  onOpenCsvToExcel: () => void;
  onOpenMergeExcel: () => void;
  isExecuting: boolean;
  /** Concurrency limit, shown in the run panel footer so queueing is explained. */
  maxConcurrentRuns: number;
  isCheckingUpdate: boolean;
  hasUpdate: boolean;
  /**
   * Remote version when `hasUpdate` is true (e.g. "0.8.0"). Shown next to the
   * "检查更新" item so the Help menu says which version is waiting; the dot
   * alone still renders if the version is not known yet.
   */
  updateVersion?: string;
  /**
   * Version of the running build, shown next to "检查更新" when no update is
   * waiting (and before any check has run). No dot in that state.
   */
  currentVersion?: string;
  showLogErrorBadge: boolean;
  currentPipelineLength: number;
  /** Start times of the one-shot tools that are still running (design 077). */
  toolRuns?: ToolRuns;
  showLogPanel: boolean;
  onToggleLogPanel: () => void;
  /**
   * Which panel the right-hand dock is showing (design 076 · option A). One
   * slot means one value: the menu's radio, the rail and the canvas all read
   * the same field, so a checkmark can never point at a panel you cannot see.
   */
  activeViewPanel: ViewPanelId | null;
  /** The four rows, in dock order; the shell owns labels and disabled state. */
  viewPanels: ViewPanelMenuItem[];
  /** Selecting the panel that is already open closes the dock. */
  onSelectViewPanel: (id: ViewPanelId) => void;
  showAIPanel: boolean;
  onToggleAIPanel: () => void;
  /**
   * Referenced pipeline variables whose default value is empty (design 046).
   * Rendered as a small amber count next to the 管道变量 entry so the "this
   * run will stop and ask for values" state is visible before opening the
   * panel; 0 renders nothing.
   */
  pendingVariables?: number;
  /**
   * Whether the settings dialog is open. The Settings entry sits in the
   * right-hand icon group, which highlights the panel it toggles; the dialog is
   * that group's counterpart for this entry, so it drives the same
   * `commandButtonClass(active)` state.
   */
  showSettingsDialog: boolean;
  /** Simple / advanced workspace switch (design 089). */
  viewMode: ViewMode;
  onViewModeChange: (mode: ViewMode) => void;
}

export const MainMenu = React.memo(function MainMenu({
  activeMenu,
  setActiveMenu,
  isMenuActivated,
  setIsMenuActivated,
  undoStack,
  redoStack,
  onUndo,
  onRedo,
  tabs,
  runs,
  currentTabId,
  onSelectTab,
  onRunTab,
  branchesByTab,
  onCancelTab,
  onOpenFile,
  onOpenNewTabWithFile,
  onSavePipeline,
  onImportPipeline,
  onExportPipeline,
  onUseOrSaveTemplate,
  onLoadDemo,
  onHelp,
  onReportIssue,
  onCheckUpdate,
  onShowAbout,
  onShowSettings,
  onOpenPalette,
  onOpenCsvDiff,
  onOpenCsvEncoding,
  onOpenSeparateCsv,
  onOpenCleanChars,
  onOpenSplitLines,
  onOpenEnumerateByGroup,
  onOpenCsvToExcel,
  onOpenMergeExcel,
  isExecuting,
  maxConcurrentRuns,
  isCheckingUpdate,
  hasUpdate,
  updateVersion,
  currentVersion,
  showLogErrorBadge,
  currentPipelineLength,
  toolRuns,
  showLogPanel,
  onToggleLogPanel,
  activeViewPanel,
  viewPanels,
  onSelectViewPanel,
  showAIPanel,
  onToggleAIPanel,
  pendingVariables = 0,
  showSettingsDialog,
  viewMode,
  onViewModeChange,
}: MainMenuProps) {
  const { t } = useLanguage();
  /** The version the Help menu advertises: the offered one, else the installed one. */
  const updateHintVersion = hasUpdate ? updateVersion : currentVersion;

  // Execute menu
  // The toolbar "Execute" opens a per-tab menu instead of running immediately:
  // the current tab is pinned on top, a thin divider separates the rest.
  const [execMenuOpen, setExecMenuOpen] = React.useState(false);
  const execMenuRef = React.useRef<HTMLDivElement>(null);
  const execButtonRef = React.useRef<HTMLButtonElement>(null);
  const execPanelRef = React.useRef<HTMLDivElement>(null);
  const [execPanelPos, setExecPanelPos] = React.useState<{
    left: number;
    top: number;
  } | null>(null);
  /** Tab whose branch picker is open (second level of the panel). */
  const [pickerTabId, setPickerTabId] = React.useState<string | null>(null);
  const [branchSelection, setBranchSelection] = React.useState<number[]>([]);

  /**
   * The panel is portalled out of the title bar. Inside it, the empty rows and
   * footer were part of the header's `data-tauri-drag-region="deep"`, so
   * dragging or double-clicking them moved / maximised the window instead of
   * acting on the panel.
   */
  const placeExecPanel = React.useCallback(() => {
    const rect = execButtonRef.current?.getBoundingClientRect();
    if (!rect) return;
    const width = RUN_PANEL_WIDTH;
    setExecPanelPos({
      left: Math.max(8, Math.min(rect.left, window.innerWidth - width - 8)),
      top: rect.bottom + 6,
    });
  }, []);

  React.useLayoutEffect(() => {
    if (!execMenuOpen) {
      setExecPanelPos(null);
      setPickerTabId(null);
      setBranchSelection([]);
      return;
    }
    placeExecPanel();
    const onResize = () => placeExecPanel();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, [execMenuOpen, placeExecPanel]);

  React.useEffect(() => {
    if (!execMenuOpen) return;
    const onDocMouseDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        !execMenuRef.current?.contains(target) &&
        !execPanelRef.current?.contains(target)
      ) {
        setExecMenuOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (pickerTabId) {
        setPickerTabId(null);
        setBranchSelection([]);
        return;
      }
      setExecMenuOpen(false);
    };
    document.addEventListener("mousedown", onDocMouseDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onDocMouseDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [execMenuOpen, pickerTabId]);

  /** Current tab first inside every group, so its action is always one glance away. */
  const withCurrentFirst = (list: typeof tabs) =>
    [...list].sort((a, b) =>
      a.id === currentTabId ? -1 : b.id === currentTabId ? 1 : 0,
    );

  const runningTabs = withCurrentFirst(
    tabs.filter((tab) => runs[tab.id]?.state === "running"),
  );
  const queuedTabs = withCurrentFirst(
    tabs.filter((tab) => runs[tab.id]?.state === "queued"),
  );
  const pendingTabs = withCurrentFirst(
    tabs.filter((tab) => runs[tab.id]?.state === "preparing"),
  );
  const idleTabs = withCurrentFirst(
    tabs.filter((tab) => {
      const state = runs[tab.id]?.state;
      return (
        !state || state === "done" || state === "error" || state === "cancelled"
      );
    }),
  );

  /** Drives the 6px dot after the label: another tab is running / queued / waiting. */
  const hasOtherActive = tabs.some((tab) => {
    if (tab.id === currentTabId) return false;
    const state = runs[tab.id]?.state;
    return state === "running" || state === "queued" || state === "preparing";
  });

  const pickerPlan = pickerTabId ? branchesByTab?.[pickerTabId] : undefined;
  const pickerTabName =
    tabs.find((tab) => tab.id === pickerTabId)?.name ?? "";

  /**
   * One row of the run panel. The row itself only switches tabs; every action
   * lives in the trailing button, so a click never means two different things.
   * Left lamp + mono readout carry the state, never a coloured pill.
   *
   * Idle rows with >1 branch open the branch picker instead of running at once
   * (design 086 · A6); single-branch rows keep the one-click run.
   */
  const renderExecRow = (
    tab: { id: string; name: string } | undefined,
    isCurrent: boolean,
  ) => {
    if (!tab) return null;
    const run = runs[tab.id];
    const state = run?.state ?? "idle";
    const running = state === "running";
    const queued = state === "queued";
    const pending = state === "preparing";
    const failed = state === "error";
    const branchCount = branchesByTab?.[tab.id]?.branches.length ?? 0;
    const multiBranch = branchCount > 1;

    const switchTo = () => {
      setExecMenuOpen(false);
      onSelectTab(tab.id);
    };
    const runNow = () => {
      setExecMenuOpen(false);
      onRunTab(tab.id);
    };
    const openPicker = () => {
      const plan = branchesByTab?.[tab.id];
      if (!plan || plan.branches.length <= 1) {
        runNow();
        return;
      }
      onSelectTab(tab.id);
      setPickerTabId(tab.id);
      setBranchSelection(plan.branches.map((branch) => branch.index));
    };
    const stopNow = () => {
      setExecMenuOpen(false);
      onCancelTab(tab.id);
    };
    /** Idle multi-branch rows open the picker; everything in flight switches. */
    const activate = () => {
      if (running || queued || pending) switchTo();
      else if (multiBranch) openPicker();
      else runNow();
    };

    return (
      <div
        key={tab.id}
        role="menuitem"
        tabIndex={0}
        data-tab-id={tab.id}
        data-state={state}
        onClick={activate}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            activate();
          }
        }}
        className="group relative grid h-8 cursor-pointer grid-cols-[10px_minmax(0,1fr)_auto_auto] items-center gap-2 rounded-md px-2 transition-colors hover:bg-foreground/8"
      >
        {isCurrent && (
          <span
            aria-hidden="true"
            className="absolute top-1 bottom-1 left-0 w-0.5 rounded-full bg-primary"
          />
        )}
        <span
          aria-hidden="true"
          className={cn(
            "h-[7px] w-[7px] justify-self-center rounded-full",
            running && "bg-primary ring-[3px] ring-primary/10",
            queued && "border-[1.5px] border-muted-foreground/60",
            pending && "bg-warning",
            failed && "bg-destructive",
          )}
        />
        <span className="truncate text-[12.5px] font-medium text-foreground">
          {tab.name}
        </span>
        <span className="whitespace-nowrap font-mono text-[10.5px] text-muted-foreground">
          {running
            ? `${t.branchProgress} ${
                run?.branch ? `${run.branch.current}/${run.branch.total}` : "-"
              }`
            : failed
              ? t.runStateFailed
              : branchCount > 0
                ? t.runBranchCount.replace("{count}", String(branchCount))
                : ""}
        </span>
        {running || queued ? (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              stopNow();
            }}
            className="h-[22px] rounded-[5px] border border-destructive/25 px-2 text-[11px] font-medium text-destructive transition-colors hover:bg-destructive/5"
          >
            {t.runStop}
          </button>
        ) : pending ? (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              switchTo();
            }}
            className="h-[22px] rounded-[5px] bg-warning-soft px-2 text-[11px] font-medium text-warning transition-colors hover:bg-warning/15"
          >
            {t.runHandle}
          </button>
        ) : multiBranch ? (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              openPicker();
            }}
            className="flex h-[22px] items-center gap-0.5 rounded-[5px] bg-primary/10 pl-2 pr-1.5 text-[11px] font-medium text-primary transition-colors hover:bg-primary/15"
          >
            {t.runPickBranches}
            <ChevronRight className="h-3 w-3" strokeWidth={1.8} />
          </button>
        ) : (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              runNow();
            }}
            className="h-[22px] rounded-[5px] bg-primary/10 px-2 text-[11px] font-medium text-primary transition-colors hover:bg-primary/15"
          >
            {t.execute}
          </button>
        )}
      </div>
    );
  };

  const renderGroup = (
    key: "running" | "queued" | "preparing" | "idle",
    label: string,
    list: typeof tabs,
  ) => {
    if (list.length === 0) return null;
    return (
      <div data-group={key}>
        <div className="flex items-center gap-1.5 px-2 pt-2 pb-0.5 font-mono text-[10px] text-muted-foreground/70">
          {label}
          <span className="text-muted-foreground">{list.length}</span>
        </div>
        {list.map((tab) => renderExecRow(tab, tab.id === currentTabId))}
      </div>
    );
  };

  // Menu-bar behaviour: a click opens a menu; while any menu is open, hovering
  // another menu button switches to it (design: File / Edit / View / Tools / Help).
  const toggleMenu = (menu: "file" | "edit" | "view" | "tools" | "help") => {
    setExecMenuOpen(false);
    if (!isMenuActivated) {
      setIsMenuActivated(true);
      setActiveMenu(menu);
    } else {
      setActiveMenu(activeMenu === menu ? null : menu);
    }
  };

  const hoverMenu = (menu: "file" | "edit" | "view" | "tools" | "help") => {
    // The execute menu is a peer of File/Edit/View/Tools/Help: hovering a menu-bar
    // button while it is open hands the menu bar over to that button.
    if (execMenuOpen) {
      setExecMenuOpen(false);
      setActiveMenu(menu);
      return;
    }
    if (activeMenu && activeMenu !== menu) setActiveMenu(menu);
  };

  /** Click on "执行": open its tab menu and disarm the other menus. */
  const toggleExecuteMenu = () => {
    setActiveMenu(null);
    setIsMenuActivated(true);
    setExecMenuOpen((open) => !open);
  };

  /**
   * Hover on "执行" follows the menu bar: it switches to this menu only while
   * another menu is already open. The guard must be `activeMenu`, not the
   * sticky `isMenuActivated` (it is never reset), otherwise a bare hover
   * expanded this menu after the first click of the session.
   */
  const hoverExecuteMenu = () => {
    if (execMenuOpen) return;
    if (!activeMenu) return;
    setActiveMenu(null);
    setIsMenuActivated(true);
    setExecMenuOpen(true);
  };

  /**
   * Keyboard for the open dropdown (design 054 §4). Items are read from the DOM
   * because the five panels are separate trees and only one is ever open.
   * Focus stays on the trigger until the user presses an arrow key, and Escape
   * hands it back - a menu that steals focus on open also steals it from the
   * click that opened it.
   */
  React.useEffect(() => {
    if (!activeMenu) return;
    const items = () =>
      Array.from(
        document.querySelectorAll<HTMLButtonElement>(
          '[role="menu"] button:not([disabled])',
        ),
      );
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setActiveMenu(null);
        document
          .querySelector<HTMLElement>(`[data-menu-trigger="${activeMenu}"]`)
          ?.focus();
        return;
      }
      if (
        e.key !== "ArrowDown" &&
        e.key !== "ArrowUp" &&
        e.key !== "Home" &&
        e.key !== "End"
      ) {
        return;
      }
      const list = items();
      if (list.length === 0) return;
      const current = list.indexOf(document.activeElement as HTMLButtonElement);
      let next: number;
      if (e.key === "Home") next = 0;
      else if (e.key === "End") next = list.length - 1;
      else if (current === -1)
        next = e.key === "ArrowDown" ? 0 : list.length - 1;
      else if (e.key === "ArrowDown") next = (current + 1) % list.length;
      else next = (current - 1 + list.length) % list.length;
      e.preventDefault();
      list[next]?.focus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeMenu, setActiveMenu]);

  const anyCollapsedPanelOpen = activeViewPanel !== null;

  const commandButtonClass = (active: boolean) =>
    cn(
      "relative flex items-center justify-center h-7 w-7 rounded-md text-primary transition-colors",
      active ? "bg-primary/12" : "hover:bg-primary/10",
    );

  return (
    <div className="relative w-full">
      <div className="flex rounded-md">
        <div className="relative">
          <button
            onClick={() => toggleMenu("file")}
            onMouseEnter={() => hoverMenu("file")}
            aria-haspopup="menu"
            aria-expanded={activeMenu === "file"}
            data-menu-trigger="file"
            className={cn(
              "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium text-primary transition-colors",
              activeMenu === "file" ? "bg-primary/12" : "hover:bg-primary/10",
            )}
          >
            {t.file}
          </button>
          {activeMenu === "file" && (
            <div role="menu" className={MENU_PANEL}>
              <button
                onClick={() => {
                  onOpenFile();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left">{t.open}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl O
                </kbd>
              </button>
              <button
                onClick={() => {
                  onOpenNewTabWithFile();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left">{t.openNewTab}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl N
                </kbd>
              </button>
              <button
                onClick={() => {
                  onUseOrSaveTemplate();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left">{t.paletteTemplates}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl T
                </kbd>
              </button>
              <div className="mx-2.5 my-1.5 border-t border-foreground/15" />
              <button
                onClick={() => {
                  onSavePipeline();
                  setActiveMenu(null);
                }}
                disabled={currentPipelineLength === 0}
                className={`group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium transition-colors ${
                  currentPipelineLength === 0
                    ? "text-foreground/40 cursor-not-allowed"
                    : "text-foreground hover:bg-foreground/8"
                }`}
              >
                <span className="flex-1 text-left">{t.savePipeline}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl S
                </kbd>
              </button>
              <button
                onClick={() => {
                  onImportPipeline();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left">{t.importWorkflow}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl I
                </kbd>
              </button>
              <button
                onClick={() => {
                  onExportPipeline();
                  setActiveMenu(null);
                }}
                disabled={currentPipelineLength === 0}
                className={`group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium transition-colors ${
                  currentPipelineLength === 0
                    ? "text-foreground/40 cursor-not-allowed"
                    : "text-foreground hover:bg-foreground/8"
                }`}
              >
                <span className="flex-1 text-left">{t.exportWorkflow}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl E
                </kbd>
              </button>
            </div>
          )}
        </div>

        {/* Edit menu - undo/redo */}
        <div className="relative">
          <button
            onClick={() => toggleMenu("edit")}
            onMouseEnter={() => hoverMenu("edit")}
            aria-haspopup="menu"
            aria-expanded={activeMenu === "edit"}
            data-menu-trigger="edit"
            className={cn(
              "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium text-primary transition-colors",
              activeMenu === "edit" ? "bg-primary/12" : "hover:bg-primary/10",
            )}
          >
            {t.edit}
          </button>
          {activeMenu === "edit" && (
            <div role="menu" className={MENU_PANEL}>
              <button
                onClick={() => {
                  onUndo();
                  setActiveMenu(null);
                }}
                disabled={undoStack.length === 0}
                className={`group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium transition-colors ${
                  undoStack.length === 0
                    ? "text-foreground/40 cursor-not-allowed"
                    : "text-foreground hover:bg-foreground/8"
                }`}
              >
                <span className="flex-1 text-left">{t.undo}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl Z
                </kbd>
              </button>
              <button
                onClick={() => {
                  onRedo();
                  setActiveMenu(null);
                }}
                disabled={redoStack.length === 0}
                className={`group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium transition-colors ${
                  redoStack.length === 0
                    ? "text-foreground/40 cursor-not-allowed"
                    : "text-foreground hover:bg-foreground/8"
                }`}
              >
                <span className="flex-1 text-left">{t.redo}</span>
                <kbd className="text-[10px] text-muted-foreground/70 border border-border rounded px-1 leading-4 group-disabled:opacity-50">
                  Ctrl Y
                </kbd>
              </button>
            </div>
          )}
        </div>

        {/* View menu - renamed from "More panels"; command palette sits first */}
        <div className={cn("relative", viewMode !== "advanced" && "hidden")}>
          <button
            onClick={() => toggleMenu("view")}
            onMouseEnter={() => hoverMenu("view")}
            aria-haspopup="menu"
            aria-expanded={activeMenu === "view"}
            data-menu-trigger="view"
            className={cn(
              "relative flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium text-primary transition-colors",
              activeMenu === "view" ? "bg-primary/12" : "hover:bg-primary/10",
            )}
          >
            {t.view}
            {/* Two separate signals: the surface says "this menu is open",
                the underline says "a panel it controls is open". */}
            {anyCollapsedPanelOpen && (
              <span aria-hidden="true" className={OPEN_UNDERLINE} />
            )}
          </button>
          {activeMenu === "view" && (
            <div role="menu" className={MENU_PANEL}>
              {viewPanels.map((panel) => {
                const disabled = panel.disabled === true;
                const active = activeViewPanel === panel.id;
                return (
                  <button
                    key={panel.id}
                    role="menuitemradio"
                    aria-checked={active}
                    aria-disabled={disabled}
                    disabled={disabled}
                    title={
                      disabled && panel.id === "profile"
                        ? t.dataProfileRequiresInput
                        : undefined
                    }
                    onClick={() => {
                      if (disabled) return;
                      onSelectViewPanel(panel.id);
                      setActiveMenu(null);
                    }}
                    className={cn(
                      "group flex h-8 w-full items-center gap-2 rounded-lg px-2.5 text-xs font-medium transition-colors",
                      disabled
                        ? "text-foreground/40 cursor-not-allowed"
                        : active
                          ? "bg-primary/10 text-foreground"
                          : "text-muted-foreground hover:bg-foreground/8",
                    )}
                  >
                    <span className="whitespace-nowrap">{panel.label}</span>
                    {panel.id === "variables" && pendingVariables > 0 && (
                      <span
                        data-testid="pending-variable-count"
                        className="ml-auto rounded-full bg-warning-soft px-1.5 font-mono text-[9.5px] leading-[15px] tabular-nums text-warning"
                      >
                        {pendingVariables}
                      </span>
                    )}
                    <kbd
                      className={cn(
                        "text-[10px] leading-4 text-muted-foreground/70 border border-border rounded px-1",
                        (panel.id !== "variables" || pendingVariables === 0) &&
                          "ml-auto",
                      )}
                    >
                      Alt {panel.key}
                    </kbd>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Tools menu - one-shot file utilities that never touch the pipeline:
            diff / encoding conversion / separate good-bad rows / split by line
            count / number rows by group / merge Excel workbooks. They open a
            dialog and call one backend command; unlike the File menu they do
            not participate in the pipeline lifecycle (open / new tab /
            templates / save / import / export), so they live in their own
            menu. */}
        <div className="relative">
          <button
            onClick={() => toggleMenu("tools")}
            onMouseEnter={() => hoverMenu("tools")}
            aria-haspopup="menu"
            aria-expanded={activeMenu === "tools"}
            data-menu-trigger="tools"
            className={cn(
              "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium text-primary transition-colors",
              activeMenu === "tools" ? "bg-primary/12" : "hover:bg-primary/10",
            )}
          >
            {t.tools}
          </button>
          {activeMenu === "tools" && (
            <div role="menu" className={MENU_PANEL}>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenCsvDiff();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.csvDiff}
                </span>
                {toolRuns?.csvDiff !== undefined && (
                  <ToolElapsed startedAt={toolRuns.csvDiff} />
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenCsvEncoding();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.csvEncoding}
                </span>
                {toolRuns?.csvEncoding !== undefined && (
                  <ToolElapsed startedAt={toolRuns.csvEncoding} />
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenSeparateCsv();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.separateGoodBad}
                </span>
                {toolRuns?.separateGoodBad !== undefined && (
                  <ToolElapsed startedAt={toolRuns.separateGoodBad} />
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenCleanChars();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.cleanChars}
                </span>
                {toolRuns?.cleanChars !== undefined && (
                  <ToolElapsed startedAt={toolRuns.cleanChars} />
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenSplitLines();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.splitLines}
                </span>
                {toolRuns?.splitLines !== undefined && (
                  <ToolElapsed startedAt={toolRuns.splitLines} />
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenEnumerateByGroup();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.enumerateByGroup}
                </span>
                {toolRuns?.enumerateByGroup !== undefined && (
                  <ToolElapsed startedAt={toolRuns.enumerateByGroup} />
                )}
              </button>
              {/* Tools split in two: six one-file utilities, then the format
                  and merge jobs that read or write more than one file. */}
              <div className="mx-2.5 my-1.5 border-t border-foreground/15" />
              <button
                role="menuitem"
                onClick={() => {
                  onOpenCsvToExcel();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.csvToExcel}
                </span>
                {toolRuns?.csvToExcel !== undefined && (
                  <ToolElapsed startedAt={toolRuns.csvToExcel} />
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onOpenMergeExcel();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.mergeExcel}
                </span>
                {toolRuns?.mergeExcel !== undefined && (
                  <ToolElapsed startedAt={toolRuns.mergeExcel} />
                )}
              </button>
            </div>
          )}
        </div>

        {/* Help menu - help dialog + check update. The entry stays clickable in
            every state: a slow check must not lock away the Help Center. The
            "update found" dot inherited from the former standalone button lives
            on this button's top-right. There is deliberately **no** in-flight
            animation: the check reports through a toast when it lands (design
            084 feedback), so the menu bar never flickers. `data-checking` is a
            test hook only, deliberately not `data-busy` - the execute button is
            the only `data-busy` menu trigger (ExecuteMenu.test.tsx). */}
        <div className="relative">
          <button
            onClick={() => toggleMenu("help")}
            onMouseEnter={() => hoverMenu("help")}
            aria-haspopup="menu"
            aria-expanded={activeMenu === "help"}
            data-checking={isCheckingUpdate ? "true" : "false"}
            data-menu-trigger="help"
            className={cn(
              "relative flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium text-primary transition-colors",
              activeMenu === "help" ? "bg-primary/12" : "hover:bg-primary/10",
            )}
          >
            {t.help}
            {hasUpdate && !isCheckingUpdate && (
              <span className="absolute top-0.5 right-0.5 h-2 w-2 rounded-full bg-success" />
            )}
          </button>
          {activeMenu === "help" && (
            <div role="menu" className={MENU_PANEL}>
              <button
                role="menuitem"
                onClick={() => {
                  onLoadDemo();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.viewSample}
                </span>
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onHelp();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.helpCenter}
                </span>
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onReportIssue();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.reportIssue}
                </span>
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onCheckUpdate();
                  setActiveMenu(null);
                }}
                disabled={isCheckingUpdate}
                className={cn(
                  "group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium transition-colors",
                  isCheckingUpdate
                    ? "text-foreground/40 cursor-not-allowed"
                    : "text-foreground hover:bg-foreground/8",
                )}
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.checkUpdate}
                </span>
                {!isCheckingUpdate && (hasUpdate || currentVersion) && (
                  <span
                    title={hasUpdate ? t.newVersionAvailable : t.currentVersion}
                    className="flex flex-none items-center gap-1.5"
                  >
                    {hasUpdate && (
                      <span className="h-1.5 w-1.5 rounded-full bg-success" />
                    )}
                    {updateHintVersion && (
                      <span className="font-mono text-[10.5px] leading-none text-muted-foreground tabular-nums">
                        {withVersionPrefix(updateHintVersion)}
                      </span>
                    )}
                  </span>
                )}
              </button>
              <button
                role="menuitem"
                onClick={() => {
                  onShowAbout();
                  setActiveMenu(null);
                }}
                className="group flex items-center gap-2 w-full h-8 px-2.5 rounded-lg text-xs font-medium text-foreground transition-colors hover:bg-foreground/8"
              >
                <span className="flex-1 text-left whitespace-nowrap">
                  {t.about}
                </span>
              </button>
            </div>
          )}
        </div>

        {/* "Execute" became a per-tab menu. The button itself keeps
            its label and size in every state - while a run is in flight only a
            2px indeterminate line appears along its bottom edge (`.exec-busy`),
            no icon is added. The menu lists the current tab first, a thin divider,
            then the other tabs.

            It stays a peer of the other menu items: click opens it, and while
            another menu-bar menu is open a hover switches to it. Hovering with
            nothing open must do nothing - the old guard used the sticky
            `isMenuActivated` flag, so after the first menu click of the session
            a bare hover expanded it ("sometimes you must click, sometimes not"). */}
        <div className={cn("relative", viewMode !== "advanced" && "hidden")} ref={execMenuRef}>
          <button
            ref={execButtonRef}
            onClick={toggleExecuteMenu}
            onMouseEnter={hoverExecuteMenu}
            disabled={currentPipelineLength === 0}
            aria-haspopup="menu"
            aria-expanded={execMenuOpen}
            data-busy={isExecuting ? "true" : "false"}
            className={cn(
              "relative overflow-hidden flex items-center px-3 py-1.5 rounded-md text-xs font-medium transition-colors",
              currentPipelineLength === 0
                ? "text-foreground/40 cursor-not-allowed"
                : execMenuOpen
                  ? "bg-primary/12 text-primary"
                  : isExecuting
                    ? "exec-busy text-muted-foreground hover:bg-primary/10 cursor-pointer"
                    : "text-primary hover:bg-primary/10 cursor-pointer",
            )}
          >
            {t.execute}
            {hasOtherActive && (
              <span
                aria-hidden="true"
                className="ml-1.5 h-1.5 w-1.5 rounded-full bg-primary"
              />
            )}
          </button>

          {execMenuOpen &&
            currentPipelineLength > 0 &&
            execPanelPos &&
            createPortal(
              <div
                ref={execPanelRef}
                role="menu"
                style={{
                  position: "fixed",
                  left: execPanelPos.left,
                  top: execPanelPos.top,
                  width: RUN_PANEL_WIDTH,
                }}
                className="z-50 overflow-hidden rounded-[10px] border border-border bg-popover shadow-lg"
              >
                {pickerTabId && pickerPlan ? (
                  <BranchPicker
                    tabName={pickerTabName}
                    branches={pickerPlan.branches}
                    outputPath={pickerPlan.outputPath}
                    selected={branchSelection}
                    onToggle={(index) =>
                      setBranchSelection((prev) =>
                        prev.includes(index)
                          ? prev.filter((value) => value !== index)
                          : [...prev, index].sort((a, b) => a - b),
                      )
                    }
                    onSelectAll={() => {
                      const all = pickerPlan.branches.map(
                        (branch) => branch.index,
                      );
                      setBranchSelection((prev) =>
                        prev.length === all.length ? [] : all,
                      );
                    }}
                    onRun={(indexes) => {
                      if (!pickerTabId) return;
                      onRunTab(pickerTabId, indexes);
                      setExecMenuOpen(false);
                      setPickerTabId(null);
                      setBranchSelection([]);
                    }}
                    onBack={() => {
                      const returnTo = pickerTabId;
                      setPickerTabId(null);
                      setBranchSelection([]);
                      window.requestAnimationFrame(() => {
                        (
                          execPanelRef.current?.querySelector(
                            `[data-tab-id="${returnTo}"]`,
                          ) as HTMLElement | null
                        )?.focus();
                      });
                    }}
                  />
                ) : (
                  <>
                    <div className="max-h-[320px] overflow-y-auto p-1">
                      {renderGroup("running", t.runGroupRunning, runningTabs)}
                      {renderGroup("queued", t.runStateQueued, queuedTabs)}
                      {renderGroup("preparing", t.runStatePending, pendingTabs)}
                      {renderGroup("idle", t.runGroupIdle, idleTabs)}
                    </div>
                    <div className="flex h-8 items-center justify-between border-t border-border-soft px-2.5 text-[11px] text-muted-foreground">
                      <span>
                        {t.runLimitHint.replace(
                          "{count}",
                          String(maxConcurrentRuns),
                        )}
                      </span>
                      <span className="flex items-center gap-1">
                        <kbd className="rounded border border-border bg-card px-1 py-px font-mono text-[10px] leading-4 text-muted-foreground">
                          Ctrl R
                        </kbd>
                      </span>
                    </div>
                  </>
                )}
              </div>,
              document.body,
            )}
        </div>

        {/* Spacer - doubles as the window drag area under the custom title bar */}
        <div
          className="flex-1"
          {...(usesCustomTitleBar ? { "data-tauri-drag-region": "deep" } : {})}
        />

        {/* Right side buttons */}
        <div className="flex items-center rounded-md gap-0.5">
          {/* Below 960px the menu-bar field collapses into this icon (design 073). */}
          <Tooltip content={t.commandPalette}>
            <button
              onClick={onOpenPalette}
              aria-label={t.commandPalette}
              className={cn(
                "command-field-compact h-7 w-7 rounded-md text-primary hover:bg-primary/10",
                viewMode !== "advanced" && "hidden",
              )}
            >
              <Search className="h-4 w-4" />
            </button>
          </Tooltip>
          {/* Simple / advanced workspace switch (design 089). It sits directly
              left of the log toggle in advanced mode; in simple mode the
              advanced-only toggles are hidden and it becomes the first control
              of the group. */}
          <div
            role="tablist"
            aria-label={`${t.simpleMode} / ${t.advancedMode}`}
            className="mr-1.5 flex items-center gap-0.5 rounded-md bg-foreground/5 p-0.5"
          >
            {(["simple", "advanced"] as const).map((mode) => (
              <button
                key={mode}
                role="tab"
                aria-selected={viewMode === mode}
                onClick={() => onViewModeChange(mode)}
                className={cn(
                  "h-5 rounded px-2 text-[10.5px] leading-5 transition-colors",
                  viewMode === mode
                    ? "border border-border bg-card font-medium text-foreground shadow-[0_1px_1px_rgba(0,0,0,0.05)]"
                    : "border border-transparent text-muted-foreground hover:text-foreground",
                )}
              >
                {mode === "simple" ? t.simpleMode : t.advancedMode}
              </button>
            ))}
          </div>
          {/* High-frequency panel toggles */}
          <Tooltip content={t.logPanel}>
            <button
              onClick={onToggleLogPanel}
              className={cn(
                commandButtonClass(showLogPanel),
                viewMode !== "advanced" && "hidden",
              )}
            >
              <ScrollText className="h-4 w-4" />
              {showLogPanel && (
                <span className="absolute bottom-0.5 left-1/2 -translate-x-1/2 h-0.5 w-3 rounded-full bg-current" />
              )}
              {showLogErrorBadge && (
                <span className="absolute top-0.5 right-0.5 h-2 w-2 rounded-full bg-danger" />
              )}
            </button>
          </Tooltip>
          <Tooltip content={t.ai}>
            <button
              onClick={onToggleAIPanel}
              className={cn(
                commandButtonClass(showAIPanel),
                viewMode !== "advanced" && "hidden",
              )}
            >
              <Bot className="h-4 w-4" />
              {showAIPanel && (
                <span className="absolute bottom-0.5 left-1/2 -translate-x-1/2 h-0.5 w-3 rounded-full bg-current" />
              )}
            </button>
          </Tooltip>
          {/* Settings sits last, right of AI, and is icon-only with a tooltip so
              the widest label in the bar stops pushing "Execute" around. Its
              highlight tracks the open dialog, matching the panel toggles it
              sits beside - including the 12px underline that marks them as
              "open" rather than merely hovered. */}
          <Tooltip content={t.settings}>
            <button
              onClick={onShowSettings}
              aria-label={t.settings}
              aria-expanded={showSettingsDialog}
              className={commandButtonClass(showSettingsDialog)}
            >
              <Settings className="h-4 w-4" />
              {showSettingsDialog && (
                <span className="absolute bottom-0.5 left-1/2 -translate-x-1/2 h-0.5 w-3 rounded-full bg-current" />
              )}
            </button>
          </Tooltip>
        </div>
      </div>
    </div>
  );
});
