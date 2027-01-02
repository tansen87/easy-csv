import { describe, it, expect, vi } from "vitest";
import { render, fireEvent, within } from "@testing-library/react";
import { LanguageProvider } from "@/i18n";
import { SettingsTabContent } from "@/components/setting/SettingsTabContent";
import { buildSettingsModel } from "@/components/setting/settingsSections";
import { filterSettings } from "@/utils/settingsSearch";
import { DEFAULT_SHORTCUTS } from "@/lib/shortcuts";
import type { Translations } from "@/i18n/translations/types";
import type { DelimiterMode } from "@/types/xan";
import type { UpdateSource } from "@/services/update";

const stubT = new Proxy({}, {
  get: (_target, key) => String(key),
}) as unknown as Translations;
const groups = filterSettings(buildSettingsModel(stubT), "");

const aiConfig = {
  provider: "deepseek",
  model: "deepseek-chat",
  baseUrl: "",
  providerName: "",
  models: [],
} as any;

/**
 * Settings -> Update: a single source switch governs app updates, the plugin
 * catalog and plugin downloads. There must be only one source control and no
 * token field.
 */
function renderSettings(options: {
  updateSource?: UpdateSource;
  onUpdateSourceChange?: (value: UpdateSource) => void;
} = {}) {
  const onUpdateSourceChange = options.onUpdateSourceChange ?? vi.fn();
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
        updateSource={options.updateSource ?? "github"}
        onUpdateSourceChange={onUpdateSourceChange}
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
  return { ...utils, onUpdateSourceChange };
}

function row(id: string): HTMLElement {
  return document.getElementById(`settings-row-${id}`)!;
}

function segment(name: "GitHub" | "Gitee"): HTMLElement {
  return within(row("update-source")).getByRole("radio", { name });
}

describe("settings update source (Gitee)", () => {
  it("shows the persisted source as the selected segment", () => {
    renderSettings({ updateSource: "gitee" });
    expect(segment("Gitee")).toHaveAttribute("aria-checked", "true");
    expect(segment("GitHub")).toHaveAttribute("aria-checked", "false");
  });

  it("reports a switch to Gitee", () => {
    const { onUpdateSourceChange } = renderSettings({ updateSource: "github" });
    fireEvent.click(segment("Gitee"));
    expect(onUpdateSourceChange).toHaveBeenCalledWith("gitee");
  });

  it("reports a switch back to GitHub", () => {
    const { onUpdateSourceChange } = renderSettings({ updateSource: "gitee" });
    fireEvent.click(segment("GitHub"));
    expect(onUpdateSourceChange).toHaveBeenCalledWith("github");
  });

  it("has exactly one source switch — no separate plugin source or token row", () => {
    const { container } = renderSettings();
    expect(document.getElementById("settings-row-update-source")).not.toBeNull();
    expect(document.getElementById("settings-row-plugin-source")).toBeNull();
    expect(document.getElementById("settings-row-gitee-token")).toBeNull();
    // Only the language picker (3 options) and the single source picker (2)
    // have radio groups in this dialog: theme uses its own control, accent is
    // colour chips.
    const sources = [
      ...container.querySelectorAll('[data-settings-row="update-source"] [role="radio"]'),
    ];
    expect(sources).toHaveLength(2);
  });

  it("makes the single source discoverable from settings search", () => {
    const idsFor = (query: string) =>
      filterSettings(buildSettingsModel(stubT), query).flatMap((group) =>
        group.rows.map((row) => row.id),
      );

    for (const query of ["gitee", "插件源", "插件"]) {
      const ids = idsFor(query);
      expect(ids).toContain("update-source");
      expect(ids).not.toContain("plugin-source");
      expect(ids).not.toContain("gitee-token");
    }
  });
});