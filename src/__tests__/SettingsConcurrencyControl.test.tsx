import { describe, it, expect, vi } from "vitest";
import { render, fireEvent } from "@testing-library/react";
import { LanguageProvider } from "@/i18n";
import { SettingsTabContent } from "@/components/setting/SettingsTabContent";
import { buildSettingsModel } from "@/components/setting/settingsSections";
import { filterSettings } from "@/utils/settingsSearch";
import { DEFAULT_SHORTCUTS } from "@/lib/shortcuts";
import type { Translations } from "@/i18n/translations/types";

// Structure lives in `settingsSections`; these suites only care about one
// control, so the model is built from a stub `t` (titles become their keys).
const stubT = new Proxy({}, {
  get: (_target, key) => String(key),
}) as unknown as Translations;
const groups = filterSettings(buildSettingsModel(stubT), "");
import type { DelimiterMode } from "@/types/xan";

/**
 * Concurrency limit control (design 028 §7.1).
 *
 * The settings page owns the value; the backend clamps it to 1..=16 on save, so
 * the input clamps too and never reports an invalid number to the caller.
 */
const aiConfig = {
  provider: "deepseek",
  model: "deepseek-chat",
  baseUrl: "",
  providerName: "",
  models: [],
} as any;

function renderSettings(maxConcurrentRuns: number) {
  const onMaxConcurrentRunsChange = vi.fn();
  const utils = render(
    <LanguageProvider>
      <SettingsTabContent
        groups={groups}
        query=""
        theme="light"
        onThemeChange={vi.fn()}
        accent="ink"
        onAccentChange={vi.fn()}
        effectiveHue={250}
        onAccentHueChange={vi.fn()}
        surfaceTint={false}
        onSurfaceTintChange={vi.fn()}
        canvasTone="paper"
        onCanvasToneChange={vi.fn()}
        delimiterMode={"auto" as DelimiterMode}
        onDelimiterModeChange={vi.fn()}
        noHeaders={false}
        onNoHeadersChange={vi.fn()}
        simpleExportFormat="csv"
        onSimpleExportFormatChange={vi.fn()}
        simpleExportDelimiter="auto"
        onSimpleExportDelimiterChange={vi.fn()}
        systemNotification={true}
        onSystemNotificationChange={vi.fn()}
        minimizeToTray={true}
        onMinimizeToTrayChange={vi.fn()}
        doubleClickFitView={true}
        onDoubleClickFitViewChange={vi.fn()}
        restoreSession={true}
        onRestoreSessionChange={vi.fn()}
        autoCheckUpdate={true}
        onAutoCheckUpdateChange={vi.fn()}
        updateSource="github"
        onUpdateSourceChange={vi.fn()}
        maxConcurrentRuns={maxConcurrentRuns}
        onMaxConcurrentRunsChange={onMaxConcurrentRunsChange}
        executionHistoryLimit={50}
        onExecutionHistoryLimitChange={vi.fn()}
        logRetentionDays={7}
        onLogRetentionDaysChange={vi.fn()}
        autoShowLogPanel={false}
        onAutoShowLogPanelChange={vi.fn()}
        onOpenLogsDir={vi.fn()}
        aiConfig={aiConfig}
        onAIConfigChange={vi.fn()}
        shortcuts={DEFAULT_SHORTCUTS}
        onShortcutChange={vi.fn()}
        onResetShortcuts={vi.fn()}
        showToast={vi.fn()}
      />
    </LanguageProvider>,
  );
  const input = utils.container.querySelector(
    'input[type="number"]',
  ) as HTMLInputElement;
  return { ...utils, input, onMaxConcurrentRunsChange };
}

describe("settings concurrency limit (design 028 §7.1)", () => {
  it("shows the stored limit", () => {
    const { input } = renderSettings(6);
    expect(input).toBeTruthy();
    expect(input.value).toBe("6");
    expect(input.min).toBe("1");
    expect(input.max).toBe("16");
  });

  it("reports an edited value", () => {
    const { input, onMaxConcurrentRunsChange } = renderSettings(4);
    fireEvent.change(input, { target: { value: "8" } });
    expect(onMaxConcurrentRunsChange).toHaveBeenCalledWith(8);
  });

  it("clamps out-of-range input instead of passing it through", () => {
    const { input, onMaxConcurrentRunsChange } = renderSettings(4);

    fireEvent.change(input, { target: { value: "99" } });
    expect(onMaxConcurrentRunsChange).toHaveBeenLastCalledWith(16);

    fireEvent.change(input, { target: { value: "0" } });
    expect(onMaxConcurrentRunsChange).toHaveBeenLastCalledWith(1);
  });
});