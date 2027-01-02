import React, { useCallback, useMemo, useRef, useState } from "react";
import {
  ChevronDown,
  ExternalLink,
  Eye,
  EyeOff,
  Minus,
  Plus,
  X,
} from "lucide-react";
import { open } from "@tauri-apps/plugin-shell";
import { invoke } from "@tauri-apps/api/core";

import { Button } from "@/components/ui/Button";
import { ScrollArea } from "@/components/ui/ScrollArea";
import { Select } from "@/components/ui/Select";
import { DelimiterModeSelect } from "@/components/ui/DelimiterModeSelect";
import { PluginSection } from "./PluginSection";
import { ShortcutsSection } from "./ShortcutsSection";
import { SettingsAboutCard } from "./SettingsAboutCard";
import { SettingsGroupCard } from "./SettingsGroupCard";
import { SettingsSectionHeading } from "./SettingsSectionHeading";
import { SettingsSwitch } from "./SettingsSwitch";
import { cn } from "@/lib/utils";
import { useLanguage } from "@/i18n";
import {
  AIConfig,
  PROVIDERS,
  AVAILABLE_MODELS,
  isBuiltinProvider,
} from "@/services/ai/types";
import { loadProviderApiKey } from "@/services/ai";
import type { DelimiterMode, SimpleExportFormat } from "@/types/xan";
import type { UpdateSource } from "@/services/update";
import type { ShortcutActionId, ShortcutMap } from "@/lib/shortcuts";
import { SettingsRow } from "./SettingsRow";
import { ACCENTS, type Accent, type CanvasTone } from "./ThemeProvider";
import {
  sectionElementId,
  type SettingsGroupModel,
  type SettingsRowModel,
} from "./settingsSections";

/**
 * The settings content pane: a scrolling list of
 * `sticky group heading + one row per setting`. Structure lives in
 * `settingsSections.ts`; this file only knows how to render each control.
 */
interface SettingsTabContentProps {
  /** Groups to render: the active category, or search-matched categories. */
  groups: SettingsGroupModel[];
  /** Current query, used for `<mark>` highlighting only. */
  query: string;
  theme: "dark" | "light" | "system";
  onThemeChange: (theme: "dark" | "light" | "system") => void;
  accent: Accent;
  onAccentChange: (accent: Accent) => void;
  /** Effective hue (preset / custom / system) shown by the slider. */
  effectiveHue: number;
  onAccentHueChange: (hue: number | null) => void;
  surfaceTint: boolean;
  onSurfaceTintChange: (on: boolean) => void;
  canvasTone: CanvasTone;
  onCanvasToneChange: (tone: CanvasTone) => void;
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

type ClearTarget = "conversations" | "feedback" | "corrections" | "history";

/** Row id → which dataset its 「清除」 button wipes. */
const CLEAR_TARGETS: Record<string, ClearTarget> = {
  "clear-execution-history": "history",
  "ai-clear-conversations": "conversations",
  "ai-clear-feedback": "feedback",
  "ai-clear-corrections": "corrections",
};

const CLEAR_COMMANDS: Record<ClearTarget, string> = {
  conversations: "clear_conversations",
  feedback: "clear_feedback",
  corrections: "clear_corrections",
  history: "clear_execution_history",
};

/**
 * Shared segmented picker (language / theme).
 *
 * 040 §3: the thumb is positioned by `transform` and sized by `width`, both
 * fixed, so the only animated property is `transform`. The old version animated
 * `left` (a layout property) through `transition-all`, which stuttered and made
 * every neighbouring style change a candidate for animation.
 */
function SegmentChoice<T extends string>({
  value,
  options,
  onChange,
  ariaLabel,
  disabled,
  width = 280,
}: {
  value: T;
  options: { label: string; value: T }[];
  onChange: (value: T) => void;
  ariaLabel: string;
  disabled?: boolean;
  width?: number;
}) {
  const columns = options.length;
  const index = Math.max(
    0,
    options.findIndex((option) => option.value === value),
  );
  return (
    <div
      role="radiogroup"
      aria-label={ariaLabel}
      className="relative grid h-8 rounded-lg border border-border/60 bg-muted p-0.5"
      style={{
        width,
        gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
      }}
    >
      <div
        className="absolute top-0.5 left-0.5 h-7 rounded-md bg-primary transition-transform duration-200 ease-out"
        style={{
          width: `calc((100% - 4px) / ${columns})`,
          transform: `translateX(${index * 100}%)`,
        }}
      />
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={option.value === value}
          disabled={disabled}
          onClick={() => onChange(option.value)}
          className={cn(
            "relative z-10 rounded-md text-[11.5px] font-medium transition-colors",
            option.value === value
              ? "text-primary-foreground"
              : "text-muted-foreground hover:text-foreground",
            disabled && "opacity-60",
          )}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

/**
 * The four accent presets as real colour chips (040 §3, the screen's one
 * colourful moment). The colour itself comes from `index.css`
 * (`[data-swatch="…"]`), which owns every accent value - the component only
 * picks which preset to show.
 */
function AccentChips({
  value,
  onChange,
  labels,
  ariaLabel,
}: {
  value: Accent;
  onChange: (value: Accent) => void;
  labels: Record<Accent, string>;
  ariaLabel: string;
}) {
  return (
    <div role="radiogroup" aria-label={ariaLabel} className="flex items-center">
      <span className="mr-2 font-mono text-[11px] tabular-nums text-muted-foreground">
        {labels[value]}
      </span>
      <div className="flex items-center gap-2.5">
        {ACCENTS.map((preset) => (
          <button
            key={preset}
            type="button"
            role="radio"
            aria-checked={preset === value}
            aria-label={labels[preset]}
            data-swatch={preset}
            onClick={() => onChange(preset)}
            className={cn(
              "h-5 w-5 rounded-[5px] outline outline-1 outline-offset-2",
              "transition-[outline-color]",
              "focus-visible:outline-2 focus-visible:outline-ring",
              preset === value ? "outline-foreground" : "outline-transparent",
            )}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * The settings dialog stacks at `z-100` (see `SettingsDialog`), so a portaled
 * dropdown list — default `z-[60]` - has to be lifted above it.
 */
const DIALOG_LIST_CLASS = "z-[110]";

export function SettingsTabContent({
  groups,
  query,
  theme,
  onThemeChange,
  accent,
  onAccentChange,
  effectiveHue,
  onAccentHueChange,
  surfaceTint,
  onSurfaceTintChange,
  canvasTone,
  onCanvasToneChange,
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
}: SettingsTabContentProps) {
  const { language, setLanguage, t } = useLanguage();
  const [clearTarget, setClearTarget] = useState<ClearTarget | null>(null);
  const [clearing, setClearing] = useState(false);
  const [customExpanded, setCustomExpanded] = useState(false);
  const [themeTransitioning, setThemeTransitioning] = useState(false);
  const [keyVisible, setKeyVisible] = useState(false);
  const themeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const numberRefs = useRef<Record<string, HTMLInputElement | null>>({});
  const passwordRefs = useRef<Record<string, HTMLInputElement | null>>({});
  const switchRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const selectRefs = useRef<Record<string, HTMLDivElement | null>>({});

  const handleClearData = useCallback(async () => {
    if (!clearTarget) return;
    setClearing(true);
    try {
      await invoke(CLEAR_COMMANDS[clearTarget]);
    } catch (error) {
      console.error("Failed to clear data:", error);
    } finally {
      setClearing(false);
      setClearTarget(null);
    }
  }, [clearTarget]);

  const handleThemeChange = useCallback(
    (next: "dark" | "light" | "system") => {
      if (themeTimerRef.current) clearTimeout(themeTimerRef.current);
      setThemeTransitioning(true);
      themeTimerRef.current = setTimeout(() => {
        onThemeChange(next);
        setThemeTransitioning(false);
      }, 50);
    },
    [onThemeChange],
  );

  const updateCustomModels = useCallback(
    (models: string[]) => {
      const cleaned = models.map((model) => model.trim()).filter(Boolean);
      onAIConfigChange({
        ...aiConfig,
        models,
        model: cleaned.includes(aiConfig.model)
          ? aiConfig.model
          : cleaned[0] || "",
      });
    },
    [aiConfig, onAIConfigChange],
  );

  const providerOptions = useMemo(
    () =>
      PROVIDERS.map((provider) => ({
        label: provider.name,
        value: provider.id,
      })),
    [],
  );

  const modelOptions = useMemo(
    () =>
      isBuiltinProvider(aiConfig.provider)
        ? (
            AVAILABLE_MODELS[
              aiConfig.provider as keyof typeof AVAILABLE_MODELS
            ] || []
          ).map((model) => ({ label: model.name, value: model.id }))
        : (aiConfig.models || [])
            .map((model) => model.trim())
            .filter(Boolean)
            .map((model) => ({ label: model, value: model })),
    [aiConfig.provider, aiConfig.models],
  );

  /** Whole-row delegation: it does what clicking the control would do. */
  const activateSelect = (id: string) => () => {
    const input = selectRefs.current[id]?.querySelector<HTMLInputElement>("input");
    if (!input) return;
    input.focus();
    // `Select` no longer opens on focus, so a row click has to click the
    // control explicitly to keep design 030 §4.2's whole-row activation.
    input.click();
  };

  const renderControl = (row: SettingsRowModel) => {
    switch (row.control) {
      case "delimiter":
        return (
          <div
            ref={(node) => {
              selectRefs.current[row.id] = node;
            }}
          >
            <DelimiterModeSelect
              value={delimiterMode}
              onChange={onDelimiterModeChange}
              placeholder={t.selectDelimiter}
              size="sm"
              width={160}
              listMaxHeight="max-h-36"
              // The group card clips its rows to the rounded corners
              // (`overflow-hidden`), so an in-flow list would be cut at the
              // card edge — float it, and lift it above the dialog (`z-100`).
              portal
              listClassName={DIALOG_LIST_CLASS}
            />
          </div>
        );

      case "checkbox": {
        const checked =
          row.id === "no-headers"
            ? noHeaders
            : row.id === "notification"
              ? systemNotification
              : row.id === "tray"
                ? minimizeToTray
                : row.id === "fit-view"
                  ? doubleClickFitView
                  : row.id === "auto-open-logs"
                    ? autoShowLogPanel
                    : row.id === "surface-tint"
                      ? surfaceTint
                      : row.id === "restore-session"
                        ? restoreSession
                        : autoCheckUpdate;
        const change =
          row.id === "no-headers"
            ? onNoHeadersChange
            : row.id === "notification"
              ? onSystemNotificationChange
              : row.id === "tray"
                ? onMinimizeToTrayChange
                : row.id === "fit-view"
                  ? onDoubleClickFitViewChange
                  : row.id === "auto-open-logs"
                    ? onAutoShowLogPanelChange
                    : row.id === "surface-tint"
                      ? onSurfaceTintChange
                      : row.id === "restore-session"
                        ? onRestoreSessionChange
                        : onAutoCheckUpdateChange;
        return (
          <SettingsSwitch
            ref={(node) => {
              switchRefs.current[row.id] = node;
            }}
            checked={checked}
            onChange={change}
            label={row.title}
          />
        );
      }

      case "number": {
        // One stepper control shared by two numeric rows; bounds come from
        // the row, not the control (028 §7.1 concurrency, 071 retention).
        const isRetention = row.id === "log-retention";
        const value = isRetention ? logRetentionDays : maxConcurrentRuns;
        const change = isRetention
          ? onLogRetentionDaysChange
          : onMaxConcurrentRunsChange;
        const min = isRetention ? 0 : 1;
        const max = isRetention ? 90 : 16;
        return (
          <div className="flex h-8 w-[108px] items-center overflow-hidden rounded-lg border border-border bg-card">
            <button
              type="button"
              aria-label={t.settingsDecrease}
              disabled={value <= min}
              onClick={() => change(Math.max(min, value - 1))}
              className="flex h-full w-7 items-center justify-center text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
            >
              <Minus className="h-3 w-3" />
            </button>
            <input
              ref={(node) => {
                numberRefs.current[row.id] = node;
              }}
              type="number"
              min={min}
              max={max}
              aria-label={row.title}
              value={value}
              onChange={(event) => {
                const next = Number.parseInt(event.target.value, 10);
                if (Number.isNaN(next)) return;
                change(Math.min(max, Math.max(min, next)));
              }}
              className="h-full min-w-0 flex-1 border-x border-border/60 bg-transparent text-center font-mono text-xs tabular-nums outline-none [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
            />
            <button
              type="button"
              aria-label={t.settingsIncrease}
              disabled={value >= max}
              onClick={() => change(Math.min(max, value + 1))}
              className="flex h-full w-7 items-center justify-center text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
            >
              <Plus className="h-3 w-3" />
            </button>
          </div>
        );
      }

      case "language":
        return (
          <SegmentChoice
            ariaLabel={row.title}
            value={language}
            onChange={setLanguage}
            options={[
              { label: t.system, value: "system" as const },
              { label: "中文", value: "zh" as const },
              { label: "English", value: "en" as const },
            ]}
          />
        );

      case "theme":
        return (
          <SegmentChoice
            ariaLabel={row.title}
            value={theme}
            onChange={handleThemeChange}
            disabled={themeTransitioning}
            options={[
              { label: t.system, value: "system" as const },
              { label: t.light, value: "light" as const },
              { label: t.dark, value: "dark" as const },
            ]}
          />
        );

      case "canvasTone":
        return (
          <SegmentChoice
            ariaLabel={row.title}
            value={canvasTone}
            onChange={onCanvasToneChange}
            width={280}
            options={[
              { label: t.canvasTonePaper, value: "paper" as const },
              { label: t.canvasToneNeutral, value: "neutral" as const },
              { label: t.canvasToneCool, value: "cool" as const },
              { label: t.canvasToneWhite, value: "white" as const },
            ]}
          />
        );

      case "accent":
        return (
          <AccentChips
            ariaLabel={row.title}
            value={accent}
            onChange={onAccentChange}
            labels={{
              ink: t.accentInk,
              teal: t.accentTeal,
              clay: t.accentClay,
              graphite: t.accentGraphite,
              pink: t.accentPink,
              purple: t.accentPurple,
              olive: t.accentOlive,
              indigo: t.accentIndigo,
            }}
          />
        );

      case "hue":
        return (
          <div className="flex items-center gap-2">
            <input
              type="range"
              min={0}
              max={360}
              step={1}
              value={effectiveHue}
              aria-label={row.title}
              onChange={(event) =>
                onAccentHueChange(Number(event.target.value))
              }
              className="hue-slider"
            />
            <span className="w-9 text-right font-mono text-[10.5px] tabular-nums text-muted-foreground">
              {effectiveHue}°
            </span>
          </div>
        );

      case "updateSource":
        return (
          <SegmentChoice
            ariaLabel={row.title}
            value={updateSource}
            onChange={onUpdateSourceChange}
            options={[
              { label: "GitHub", value: "github" as const },
              { label: "Gitee", value: "gitee" as const },
            ]}
            width={200}
          />
        );

      case "exportFormat":
        return (
          <SegmentChoice
            ariaLabel={row.title}
            value={simpleExportFormat}
            onChange={onSimpleExportFormatChange}
            options={[
              { label: "CSV", value: "csv" as const },
              { label: "Excel", value: "xlsx" as const },
            ]}
            width={160}
          />
        );

      case "exportDelimiter":
        return (
          <div
            ref={(node) => {
              selectRefs.current[row.id] = node;
            }}
          >
            <Select
              ariaLabel={row.title}
              value={simpleExportDelimiter}
              onChange={onSimpleExportDelimiterChange}
              options={[
                { label: t.settingsExportDelimiterFollow, value: "auto" },
                { label: t.splitComma, value: "," },
                { label: t.splitSemicolon, value: ";" },
                { label: t.splitTab, value: "\t" },
                { label: t.splitPipe, value: "|" },
                { label: "^", value: "^" },
              ]}
              placeholder={row.title}
              size="sm"
              width={160}
              listMaxHeight="max-h-36"
              portal
              listClassName={DIALOG_LIST_CLASS}
            />
          </div>
        );

      case "historyLimit":
        return (
          <div
            ref={(node) => {
              selectRefs.current[row.id] = node;
            }}
          >
            <Select
              ariaLabel={row.title}
              value={String(executionHistoryLimit)}
              onChange={(value) =>
                onExecutionHistoryLimitChange(Number(value))
              }
              options={[
                { label: "20", value: "20" },
                { label: "50", value: "50" },
                { label: "100", value: "100" },
              ]}
              placeholder={row.title}
              size="sm"
              width={108}
              listMaxHeight="max-h-36"
              portal
              listClassName={DIALOG_LIST_CLASS}
            />
          </div>
        );

      case "action":
        if (row.id === "open-logs-dir") {
          return (
            <Button
              variant="secondary"
              size="sm"
              className="min-w-[108px]"
              onClick={onOpenLogsDir}
            >
              {t.logOpenDirAction}
            </Button>
          );
        }
        return (
          <Button variant="secondary" size="sm" onClick={onResetOnboarding}>
            {t.settingsShowAgain}
          </Button>
        );

      case "disclosure": {
        const enabled = aiConfig.provider === "custom";
        return (
          <Button
            variant="secondary"
            size="sm"
            disabled={!enabled}
            aria-expanded={customExpanded}
            onClick={() => setCustomExpanded((open) => !open)}
          >
            {customExpanded ? t.settingsCollapse : t.settingsExpand}
            <ChevronDown
              className={cn(
                "h-3 w-3 transition-transform",
                customExpanded && "rotate-180",
              )}
            />
          </Button>
        );
      }

      case "provider":
        return (
          <div
            ref={(node) => {
              selectRefs.current[row.id] = node;
            }}
          >
            <Select
              ariaLabel={row.title}
              value={aiConfig.provider}
              onChange={async (provider) => {
                const next = provider as string;
                const apiKey = await loadProviderApiKey(next);
                if (next === "custom") {
                  onAIConfigChange({ ...aiConfig, provider: next, apiKey });
                } else {
                  const model =
                    AVAILABLE_MODELS[next as keyof typeof AVAILABLE_MODELS]?.[0]
                      ?.id || "";
                  onAIConfigChange({
                    ...aiConfig,
                    provider: next,
                    model,
                    baseUrl: "",
                    apiKey,
                  });
                }
              }}
              options={providerOptions}
              placeholder={t.aiSelectProvider}
              size="sm"
              width={160}
              portal
              listClassName={DIALOG_LIST_CLASS}
            />
          </div>
        );

      case "model":
        return (
          <div
            ref={(node) => {
              selectRefs.current[row.id] = node;
            }}
          >
            <Select
              ariaLabel={row.title}
              value={aiConfig.model}
              onChange={(model) => onAIConfigChange({ ...aiConfig, model })}
              options={modelOptions}
              placeholder={t.aiSelectModel}
              size="sm"
              width={160}
              portal
              listClassName={DIALOG_LIST_CLASS}
            />
          </div>
        );

      case "apiKey":
        return (
          <div className="flex h-8 w-[280px] items-center rounded-lg border border-border bg-card pl-2.5 focus-within:border-primary focus-within:ring-2 focus-within:ring-ring/20">
            <input
              ref={(node) => {
                passwordRefs.current[row.id] = node;
              }}
              type={keyVisible ? "text" : "password"}
              aria-label={row.title}
              value={aiConfig.apiKey}
              onChange={(event) =>
                onAIConfigChange({ ...aiConfig, apiKey: event.target.value })
              }
              placeholder="sk-xxxxxxxxxxxxxxxxxxxxxxxx"
              className="min-w-0 flex-1 bg-transparent font-mono text-xs outline-none placeholder:text-muted-foreground"
            />
            {/* A masked key you cannot read back is a key you retype. */}
            <button
              type="button"
              aria-label={keyVisible ? t.settingsHideKey : t.settingsShowKey}
              onClick={() => setKeyVisible((visible) => !visible)}
              className="mr-1 flex h-6 w-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
            >
              {keyVisible ? (
                <EyeOff className="h-3.5 w-3.5" />
              ) : (
                <Eye className="h-3.5 w-3.5" />
              )}
            </button>
          </div>
        );

      case "danger": {
        const target = CLEAR_TARGETS[row.id];
        return (
          <Button
            variant="ghost"
            size="sm"
            className="gap-1.5 text-xs text-destructive hover:bg-destructive/10 hover:text-destructive"
            onClick={() => target && setClearTarget(target)}
          >
            {t.settingsClear}
          </Button>
        );
      }
    }
  };

  /**
   * The description column's second line (design 040 §3).
   *
   * This used to be an **extra row** in the card - a bordered sub-row under the
   * API key - which made the setting 60px tall for a reason unrelated to its
   * control. As a second line it costs 16px and stays attached to what it
   * explains.
   */
  const renderExtra = (row: SettingsRowModel) => {
    // Where to get a token / check the balance - only the built-in providers
    // have a console to point at.
    if (row.id === "ai-api-key" && isBuiltinProvider(aiConfig.provider)) {
      const links = [
        {
          label: t.aiGetToken,
          url:
            aiConfig.provider === "deepseek"
              ? "https://platform.deepseek.com/api_keys"
              : aiConfig.provider === "qwen"
                ? "https://bailian.console.aliyun.com/?apiKey=1"
                : "https://bigmodel.cn/usercenter/proj-mgmt/apikeys",
        },
        {
          label: t.aiCheckBalance,
          url:
            aiConfig.provider === "deepseek"
              ? "https://platform.deepseek.com/account_topup"
              : aiConfig.provider === "qwen"
                ? "https://bailian.console.aliyun.com/"
                : "https://bigmodel.cn/usercenter/proj-mgmt/apikeys",
        },
      ];
      return (
        <span className="mt-1 flex items-center gap-4 text-[11.5px]">
          {links.map((link) => (
            <button
              key={link.label}
              type="button"
              onClick={() => open(link.url)}
              className="inline-flex cursor-pointer items-center gap-1 text-primary hover:underline"
            >
              {link.label}
              <ExternalLink className="h-3 w-3" />
            </button>
          ))}
        </span>
      );
    }

    return undefined;
  };

  const activate = (row: SettingsRowModel) => {
    if (row.dangerous) return undefined;
    switch (row.control) {
      case "checkbox":
        // Delegation toggles the switch - that is what clicking the row means
        // on macOS, and clicking the switch itself is not double-counted
        // (SettingsRow ignores clicks that land on a control).
        return () => switchRefs.current[row.id]?.click();
      case "number":
        return () => numberRefs.current[row.id]?.focus();
      case "apiKey":
        return () => passwordRefs.current[row.id]?.focus();
      // Every dropdown delegates a click to its combobox - the delimiter one
      // has to be in this list too, or clicking its row did nothing while the
      // AI dropdowns worked.
      case "delimiter":
      case "exportDelimiter":
      case "historyLimit":
      case "provider":
      case "model":
        return activateSelect(row.id);
      case "action":
        return row.id === "open-logs-dir" ? onOpenLogsDir : onResetOnboarding;
      case "disclosure":
        return () => setCustomExpanded((open) => !open);
      // Danger rows already returned above (`if (row.dangerous)`), but the kind
      // is still part of the union - listing it keeps the switch exhaustive.
      case "danger":
        return undefined;
      // A segmented picker has no single "activate" meaning, so its row stays
      // inert. Listing it explicitly (instead of a `default`) makes the switch
      // exhaustive: a new control kind cannot silently end up inert.
      case "language":
      case "theme":
      case "canvasTone":
      case "accent":
      case "hue":
      case "updateSource":
      case "exportFormat":
        return undefined;
      default: {
        const unhandled: never = row.control;
        return unhandled;
      }
    }
  };

  const renderRow = (row: SettingsRowModel) => (
    <React.Fragment key={row.id}>
      <SettingsRow
        id={row.id}
        title={row.title}
        description={row.description}
        highlight={query}
        extra={renderExtra(row)}
        onActivate={activate(row)}
      >
        {renderControl(row)}
      </SettingsRow>

      {row.id === "ai-custom-provider" && customExpanded && (
        <div className="space-y-3 border-b border-border/60 bg-muted/30 px-4 py-3">
          <div>
            <label className="block text-xs font-medium">
              {t.aiProviderName}
            </label>
            <input
              type="text"
              value={aiConfig.providerName || ""}
              onChange={(event) =>
                onAIConfigChange({
                  ...aiConfig,
                  providerName: event.target.value,
                })
              }
              placeholder="Provider"
              className="mt-1 h-8 w-[280px] rounded-lg border border-border bg-card px-2 text-xs outline-none focus:border-primary focus:ring-2 focus:ring-ring/20"
            />
          </div>
          <div>
            <label className="block text-xs font-medium">{t.aiBaseUrl}</label>
            <input
              type="text"
              value={aiConfig.baseUrl}
              onChange={(event) =>
                onAIConfigChange({
                  ...aiConfig,
                  baseUrl: event.target.value,
                })
              }
              placeholder="https://api.example.com/v1"
              className="mt-1 h-8 w-full max-w-[420px] rounded-lg border border-border bg-card px-2 text-xs outline-none focus:border-primary focus:ring-2 focus:ring-ring/20"
            />
          </div>
          <div>
            <span className="block text-xs font-medium">{t.aiModels}</span>
            <div className="mt-1 space-y-2">
              {(aiConfig.models && aiConfig.models.length > 0
                ? aiConfig.models
                : [""]
              ).map((model, index) => (
                <div key={index} className="flex items-center gap-2">
                  <input
                    type="text"
                    value={model}
                    onChange={(event) => {
                      const models = [
                        ...(aiConfig.models && aiConfig.models.length > 0
                          ? aiConfig.models
                          : [""]),
                      ];
                      models[index] = event.target.value;
                      updateCustomModels(models);
                    }}
                    placeholder="Kimi-K2.6"
                    className="h-8 w-[240px] rounded-lg border border-border bg-card px-2 text-xs outline-none focus:border-primary focus:ring-2 focus:ring-ring/20"
                  />
                  <Button
                    variant="ghost"
                    size="sm"
                    aria-label={t.remove}
                    onClick={() => {
                      const models = [...(aiConfig.models || [])];
                      models.splice(index, 1);
                      updateCustomModels(models);
                    }}
                  >
                    <X className="h-3 w-3" />
                  </Button>
                </div>
              ))}
            </div>
            <Button
              variant="secondary"
              size="sm"
              className="mt-2"
              onClick={() =>
                updateCustomModels([...(aiConfig.models || []), ""])
              }
            >
              <Plus className="h-3 w-3" />
              {t.aiAddModel}
            </Button>
          </div>
        </div>
      )}
    </React.Fragment>
  );

  return (
    // `flex-1 min-h-0`, not `h-full`: this pane sits *below* the dialog's search
    // bar in a flex column, so `height: 100%` would measure the parent's full
    // height and push the bottom ~53px of the list outside the dialog's clip.
    <div className="flex min-h-0 flex-1 flex-col">
      <ScrollArea
        type="auto"
        className="min-h-0 flex-1"
        hideHorizontalScrollbar
        blockContent
      >
        {/* `pb-6`, not the old `pb-16`: the actions moved out of an overlay and
            into a real footer band (design 040 §2), so the list no longer has
            to reserve room for buttons floating on top of it. */}
        <div
          className="px-6 pb-6"
          onContextMenu={(event) => event.preventDefault()}
        >
          {groups.map((group) => (
            <section key={group.id}>
              {/* Deliberately **no** z-index: `position: sticky` already paints
                  the heading above the (static) rows, and the scroll bar is a
                  sibling that comes later in the DOM - so it stays on top. With
                  a z-index here the heading (which spans to the right edge, the
                  bar's track) painted over the bar and made it disappear. */}
              {/* The plugin group renders itself: its rows are dynamic (one per
                  catalogue entry) and it owns the catalogue once, so the heading
                  summary and the rows cannot disagree. */}
              {group.summary === "shortcuts" ? (
                <section className="mb-6">
                  <ShortcutsSection
                    sectionId={sectionElementId(group.id)}
                    name={group.name}
                    shortcuts={shortcuts}
                    onChange={onShortcutChange}
                    onReset={onResetShortcuts}
                  />
                </section>
              ) : group.summary === "plugins" ? (
                <section className="mb-6">
                  <PluginSection
                    sectionId={sectionElementId(group.id)}
                    name={group.name}
                    catalogRevision={catalogRevision}
                    showToast={showToast}
                  />
                </section>
              ) : (
                <section
                  className="mb-6"
                  id={
                    group.id === "about"
                      ? sectionElementId(group.id)
                      : undefined
                  }
                  tabIndex={group.id === "about" ? -1 : undefined}
                >
                  {/* About opens with the brand block, so a group heading above
                      it would only repeat the product name. */}
                  {group.id !== "about" && (
                    <SettingsSectionHeading
                      id={sectionElementId(group.id)}
                      name={group.name}
                    />
                  )}
                  {group.subgroups && group.subgroups.length > 0 ? (
                    <div className="space-y-6">
                      {group.id === "about" && <SettingsAboutCard />}
                      {group.subgroups.map((subgroup) => (
                        <div key={subgroup.id}>
                          <SettingsSectionHeading
                            id={`${sectionElementId(group.id)}-${subgroup.id}`}
                            name={subgroup.name}
                          />
                          <SettingsGroupCard>
                            {subgroup.rows.map(renderRow)}
                          </SettingsGroupCard>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <SettingsGroupCard>
                      {group.rows.map(renderRow)}
                    </SettingsGroupCard>
                  )}
                </section>
              )}
            </section>
          ))}

          {groups.length === 0 && (
            <div className="flex flex-col items-center gap-2 py-16 text-center">
              <p className="text-xs text-foreground">
                {t.settingsSearchEmpty.replace("{query}", query)}
              </p>
              <p className="text-[11px] text-muted-foreground">
                {t.settingsSearchEmptyHint}
              </p>
            </div>
          )}
        </div>
      </ScrollArea>

      {clearTarget && (
        <div className="z-modal fixed inset-0 flex items-center justify-center bg-black/50">
          <div className="w-[min(400px,calc(100vw-32px))] rounded-xl border border-border bg-card p-5 shadow-lg">
            <h3 className="mb-2 text-sm font-medium">
              {t.aiClearConfirmTitle}
            </h3>
            <p className="mb-4 text-xs text-muted-foreground">
              {t.aiClearConfirmDesc}
            </p>
            <div className="mt-3 flex justify-end gap-2">
              <Button
                variant="secondary"
                onClick={() => setClearTarget(null)}
                disabled={clearing}
              >
                {t.cancel}
              </Button>
              <Button
                variant="destructive"
                onClick={handleClearData}
                disabled={clearing}
              >
                {clearing ? "..." : t.confirm}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
