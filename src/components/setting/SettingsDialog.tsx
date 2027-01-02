import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Check, X } from "lucide-react";

import { Button } from "@/components/ui/Button";
import { useLanguage } from "@/i18n";
import { useTheme } from "@/components/setting/ThemeProvider";
import { AIConfig } from "@/services/ai/types";
import type { UpdateSource } from "@/services/update";
import type { DelimiterMode, SimpleExportFormat } from "@/types/xan";
import type { ShortcutActionId, ShortcutMap } from "@/lib/shortcuts";
import { countMatches, filterSettings } from "@/utils/settingsSearch";
import { SettingsNav } from "./SettingsNav";
import { SettingsSearch } from "./SettingsSearch";
import { SettingsTabContent } from "./SettingsTabContent";
import { SETTINGS_GROUP_IDS, buildSettingsModel } from "./settingsSections";

/**
 * The settings dialog. Two columns inside one frame:
 *
 * ```
 * ┌ title ────────────────────────────────────X─┐
 * │ directory   │ search                        │
 * │ (  groups ) │ sticky group heading          │
 * │             │ one row per setting           │
 * ├─────────────┴───────────────────────────────┤
 * │                                    [reset]  │
 * └─────────────────────────────────────────────┘
 * ```
 *
 * Every control writes its value through immediately (no manual save step);
 * the footer only explains that and offers "reset to defaults".
 *
 * The dialog owns the search query and the layout; the directory answers "where
 * else can I go", the search answers "where is the one I want".
 */
interface SettingsDialogProps {
  isOpen: boolean;
  onClose: () => void;
  delimiterMode: DelimiterMode;
  onDelimiterModeChange: (mode: DelimiterMode) => void;
  noHeaders: boolean;
  onNoHeadersChange: (value: boolean) => void;
  simpleExportFormat: SimpleExportFormat;
  onSimpleExportFormatChange: (value: SimpleExportFormat) => void;
  simpleExportDelimiter: string;
  onSimpleExportDelimiterChange: (value: string) => void;
  systemNotification: boolean;
  onSystemNotificationChange: (value: boolean) => void;
  minimizeToTray: boolean;
  onMinimizeToTrayChange: (value: boolean) => void;
  doubleClickFitView: boolean;
  onDoubleClickFitViewChange: (value: boolean) => void;
  restoreSession: boolean;
  onRestoreSessionChange: (value: boolean) => void;
  autoCheckUpdate: boolean;
  onAutoCheckUpdateChange: (value: boolean) => void;
  updateSource: UpdateSource;
  onUpdateSourceChange: (value: UpdateSource) => void;
  catalogRevision?: number;
  maxConcurrentRuns: number;
  onMaxConcurrentRunsChange: (value: number) => void;
  executionHistoryLimit: number;
  onExecutionHistoryLimitChange: (value: number) => void;
  logRetentionDays: number;
  onLogRetentionDaysChange: (value: number) => void;
  autoShowLogPanel: boolean;
  onAutoShowLogPanelChange: (value: boolean) => void;
  onOpenLogsDir: () => void;
  onResetOnboarding?: () => void;
  shortcuts: ShortcutMap;
  onShortcutChange: (id: ShortcutActionId, combo: string) => void;
  onResetShortcuts: () => void;
  aiConfig: AIConfig;
  onAIConfigChange: (config: AIConfig) => void;
  showToast: (
    message: string,
    type?: "info" | "success" | "warning" | "error",
  ) => void;
}

/** Typing `/` must not steal the keystroke from a field the user is in. */
function isTextEntry(element: Element | null): boolean {
  if (!element) return false;
  const tag = element.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    (element as HTMLElement).isContentEditable
  );
}

export function SettingsDialog({
  isOpen,
  onClose,
  delimiterMode,
  onDelimiterModeChange,
  noHeaders,
  onNoHeadersChange,
  simpleExportFormat,
  onSimpleExportFormatChange,
  simpleExportDelimiter,
  onSimpleExportDelimiterChange,
  systemNotification,
  onSystemNotificationChange,
  minimizeToTray,
  onMinimizeToTrayChange,
  doubleClickFitView,
  onDoubleClickFitViewChange,
  restoreSession,
  onRestoreSessionChange,
  autoCheckUpdate,
  onAutoCheckUpdateChange,
  updateSource,
  onUpdateSourceChange,
  catalogRevision,
  maxConcurrentRuns,
  onMaxConcurrentRunsChange,
  executionHistoryLimit,
  onExecutionHistoryLimitChange,
  logRetentionDays,
  onLogRetentionDaysChange,
  autoShowLogPanel,
  onAutoShowLogPanelChange,
  onOpenLogsDir,
  onResetOnboarding,
  shortcuts,
  onShortcutChange,
  onResetShortcuts,
  aiConfig,
  onAIConfigChange,
  showToast,
}: SettingsDialogProps) {
  const { t } = useLanguage();
  const {
    theme,
    setTheme,
    accent,
    setAccent,
    effectiveHue,
    setAccentHue,
    surfaceTint,
    setSurfaceTint,
    canvasTone,
    setCanvasTone,
  } = useTheme();
  const [query, setQuery] = useState("");
  const [activeGroupId, setActiveGroupId] = useState(
    SETTINGS_GROUP_IDS[0] ?? "",
  );
  const [isResetClicked, setIsResetClicked] = useState(false);
  const dialogRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const resetTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const model = useMemo(() => buildSettingsModel(t), [t]);
  const filtered = useMemo(() => filterSettings(model, query), [model, query]);
  const searching = query.trim().length > 0;
  const resultCount = useMemo(() => countMatches(filtered), [filtered]);
  const dimmedIds = useMemo(() => {
    const kept = new Set(filtered.map((group) => group.id));
    return new Set(
      model.filter((group) => !kept.has(group.id)).map((g) => g.id),
    );
  }, [model, filtered]);

  // Normal mode shows exactly one category; search temporarily replaces it
  // with every matching category grouped together.
  const visibleGroups = useMemo(() => {
    if (searching) return filtered;
    const current = model.find((group) => group.id === activeGroupId);
    return current ? [current] : [];
  }, [searching, filtered, model, activeGroupId]);

  const handleNavigate = useCallback((groupId: string) => {
    setQuery("");
    setActiveGroupId(groupId);
  }, []);

  const handleReset = useCallback(() => {
    // Appearance + accent back to their defaults, plus the five other values
    // the pre-030 footer reset (design 034 §2.5).
    setTheme("system");
    setAccent("ink");
    setAccentHue(null);
    setSurfaceTint(false);
    setCanvasTone("paper");
    onDelimiterModeChange("auto");
    onNoHeadersChange(false);
    onSystemNotificationChange(true);
    onMinimizeToTrayChange(true);
    onDoubleClickFitViewChange(true);
    setIsResetClicked(true);
    if (resetTimerRef.current) clearTimeout(resetTimerRef.current);
    resetTimerRef.current = setTimeout(() => setIsResetClicked(false), 3000);
  }, [
    setTheme,
    setAccent,
    setAccentHue,
    setSurfaceTint,
    setCanvasTone,
    onDelimiterModeChange,
    onNoHeadersChange,
    onSystemNotificationChange,
    onMinimizeToTrayChange,
    onDoubleClickFitViewChange,
  ]);

  const handleKeyDown = useCallback(
    (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // First Escape clears the search, a second one closes the dialog.
        if (query.length > 0) setQuery("");
        else onClose();
        return;
      }
      if (event.key === "/" && !isTextEntry(document.activeElement)) {
        event.preventDefault();
        searchInputRef.current?.focus();
        return;
      }
      if (event.key === "Tab" && dialogRef.current) {
        const focusable = dialogRef.current.querySelectorAll<HTMLElement>(
          'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
        );
        if (focusable.length === 0) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    },
    [onClose, query],
  );

  useEffect(() => {
    if (isOpen) dialogRef.current?.focus();
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, handleKeyDown]);

  useEffect(
    () => () => {
      if (resetTimerRef.current) clearTimeout(resetTimerRef.current);
    },
    [],
  );

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-100 flex items-center justify-center"
      onContextMenu={(e) => e.preventDefault()}
    >
      <div
        className="absolute inset-0 bg-black/20 backdrop-blur-xs"
        onClick={onClose}
        onContextMenu={(e) => e.preventDefault()}
      />
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={t.settings}
        tabIndex={-1}
        className="relative flex h-[min(680px,86vh)] w-full max-w-5xl flex-col overflow-hidden rounded-xl border border-border bg-canvas-bg shadow-xl outline-none"
        onClick={(e) => e.stopPropagation()}
      >
        {/* No divider and no tinted strip: the window's own grey is the header's
            background, so the title, the directory and the content read as one
            surface (design 040 §2). */}
        <div className="flex h-13 flex-none items-center justify-between pl-5 pr-3">
          <h2 className="text-[13px] font-medium">{t.settings}</h2>
          <button
            onClick={onClose}
            aria-label={t.close}
            className="flex h-7 w-7 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-foreground/5 hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex min-h-0 flex-1">
          <SettingsNav
            groups={model.map((group) => ({
              id: group.id,
              name: group.name,
            }))}
            activeId={searching ? null : activeGroupId}
            dimmedIds={dimmedIds}
            onNavigate={handleNavigate}
          />
          <div className="relative flex min-w-0 flex-1 flex-col">
            <SettingsSearch
              value={query}
              onChange={setQuery}
              resultCount={resultCount}
              inputRef={searchInputRef}
            />
            <SettingsTabContent
              groups={visibleGroups}
              query={query}
              theme={theme}
              onThemeChange={setTheme}
              accent={accent}
              onAccentChange={setAccent}
              effectiveHue={effectiveHue}
              onAccentHueChange={setAccentHue}
              surfaceTint={surfaceTint}
              onSurfaceTintChange={setSurfaceTint}
              canvasTone={canvasTone}
              onCanvasToneChange={setCanvasTone}
              delimiterMode={delimiterMode}
              onDelimiterModeChange={onDelimiterModeChange}
              noHeaders={noHeaders}
              onNoHeadersChange={onNoHeadersChange}
              simpleExportFormat={simpleExportFormat}
              onSimpleExportFormatChange={onSimpleExportFormatChange}
              simpleExportDelimiter={simpleExportDelimiter}
              onSimpleExportDelimiterChange={onSimpleExportDelimiterChange}
              systemNotification={systemNotification}
              onSystemNotificationChange={onSystemNotificationChange}
              minimizeToTray={minimizeToTray}
              onMinimizeToTrayChange={onMinimizeToTrayChange}
              doubleClickFitView={doubleClickFitView}
              onDoubleClickFitViewChange={onDoubleClickFitViewChange}
              restoreSession={restoreSession}
              onRestoreSessionChange={onRestoreSessionChange}
              autoCheckUpdate={autoCheckUpdate}
              onAutoCheckUpdateChange={onAutoCheckUpdateChange}
              updateSource={updateSource}
              onUpdateSourceChange={onUpdateSourceChange}
              catalogRevision={catalogRevision}
              maxConcurrentRuns={maxConcurrentRuns}
              onMaxConcurrentRunsChange={onMaxConcurrentRunsChange}
              executionHistoryLimit={executionHistoryLimit}
              onExecutionHistoryLimitChange={onExecutionHistoryLimitChange}
              logRetentionDays={logRetentionDays}
              onLogRetentionDaysChange={onLogRetentionDaysChange}
              autoShowLogPanel={autoShowLogPanel}
              onAutoShowLogPanelChange={onAutoShowLogPanelChange}
              onOpenLogsDir={onOpenLogsDir}
              onResetOnboarding={onResetOnboarding}
              shortcuts={shortcuts}
              onShortcutChange={onShortcutChange}
              onResetShortcuts={onResetShortcuts}
              aiConfig={aiConfig}
              onAIConfigChange={onAIConfigChange}
              showToast={showToast}
            />
          </div>
        </div>

        {/* A real footer band, not buttons floating over the list: rows used
            to scroll underneath the old overlay, which read as a
            rendering bug. Every change writes itself through immediately, so
            the global reset action sits alone at the bottom-right. */}
        <div className="flex h-8 flex-none items-center justify-end gap-4 px-5 mb-2">
          <div className="flex flex-none items-center gap-2">
            <Button variant="ghost" onClick={handleReset} size="sm">
              {isResetClicked && <Check className="h-4 w-4" />}
              {t.resetToDefaults}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
