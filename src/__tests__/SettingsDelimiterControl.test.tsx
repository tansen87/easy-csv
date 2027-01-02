import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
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

// Design 018 §3.9: the settings page and the workflow's input node badge are
// two mirrors of one value, so the settings page must show the app-wide mode
// and report edits with the picker's value verbatim.
const aiConfig = {
  provider: "deepseek",
  model: "deepseek-chat",
  baseUrl: "",
  providerName: "",
  models: [],
} as any;

function renderSettings(
  delimiterMode: DelimiterMode,
  onDelimiterModeChange = vi.fn(),
) {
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
        delimiterMode={delimiterMode}
        onDelimiterModeChange={onDelimiterModeChange}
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
        maxConcurrentRuns={4}
        onMaxConcurrentRunsChange={vi.fn()}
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
  return { ...utils, onDelimiterModeChange };
}

function delimiterCombo() {
  return screen.getByPlaceholderText("Select delimiter") as HTMLInputElement;
}

function pick(label: string) {
  fireEvent.click(delimiterCombo());
  const option = screen
    .getAllByRole("option")
    .find((o) => o.textContent === label);
  fireEvent.click(option!);
}

beforeEach(() => {
  vi.clearAllMocks();
  class ResizeObserverMock {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  (globalThis as any).ResizeObserver = ResizeObserverMock;
});

describe("settings page delimiter control (design 018 §3.9)", () => {
  it("shows auto-detection when the switch is on", () => {
    renderSettings("auto");
    expect(delimiterCombo().value).toBe("Auto-detect");
  });

  it("shows the locked delimiter when detection is off", () => {
    renderSettings(";");
    expect(delimiterCombo().value).toBe("Semicolon (;)");
  });

  it("offers the five delimiters next to auto-detection", () => {
    renderSettings("auto");
    fireEvent.click(delimiterCombo());
    // The list is portaled to `document.body` (the group card clips its rows,
    // design 084 feedback), so it is not under the render container.
    const labels = Array.from(
      document.querySelectorAll("[role='option']"),
    ).map((o) => o.textContent);
    expect(labels).toEqual([
      "Auto-detect",
      "Comma (,)",
      "Semicolon (;)",
      "Tab (\\t)",
      "Pipe (|)",
      "Caret (^)",
    ]);
  });

  it("reports a picked delimiter so the input node can follow", () => {
    const { onDelimiterModeChange } = renderSettings("auto");

    pick("Pipe (|)");
    expect(onDelimiterModeChange).toHaveBeenCalledWith("|");
  });

  it("turns detection back on from the picker", () => {
    const { onDelimiterModeChange } = renderSettings(";");

    pick("Auto-detect");
    expect(onDelimiterModeChange).toHaveBeenCalledWith("auto");
  });

  // The reset button moved to the dialog footer with the 030 layout; its effect
  // on the delimiter is asserted in `SettingsDialog.test.tsx`.
});
