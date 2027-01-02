import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, fireEvent, screen, within } from "@testing-library/react";

import { LanguageProvider } from "@/i18n";
import { ThemeProvider } from "@/components/setting/ThemeProvider";
import { SettingsDialog } from "@/components/setting/SettingsDialog";
import {
  SETTINGS_GROUPS,
  SETTINGS_GROUP_IDS,
  sectionElementId,
} from "@/components/setting/settingsSections";
import { DEFAULT_SHORTCUTS } from "@/lib/shortcuts";
import type { DelimiterMode } from "@/types/xan";

/**
 * The settings dialog as a whole (design 030). Three things are worth pinning:
 *
 * 1. the two **contracts** — every row in `settingsSections` is rendered, and
 *    the directory lists exactly the groups the content renders;
 * 2. search — filtering by title *and* by a `keywords` alias, plus the empty
 *    state;
 * 3. the relocated footer (reset / save) and the keyboard shortcuts.
 */

// The plugin group subscribes to download progress on mount; nothing here needs
// the events. Its catalogue comes from the globally mocked `invoke`, which
// resolves to `undefined`, so it renders an empty catalogue — enough for the
// structure contracts below. Its own behaviour is covered in
// `PluginSection.test.tsx`.
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const aiConfig = {
  provider: "deepseek",
  model: "deepseek-chat",
  baseUrl: "",
  providerName: "",
  apiKeys: {},
  models: [],
} as any;

function renderDialog(overrides: Record<string, unknown> = {}) {
  const props = {
    isOpen: true,
    onClose: vi.fn(),
    delimiterMode: "auto" as DelimiterMode,
    onDelimiterModeChange: vi.fn(),
    noHeaders: false,
    onNoHeadersChange: vi.fn(),
    simpleExportFormat: "csv",
    onSimpleExportFormatChange: vi.fn(),
    simpleExportDelimiter: "auto",
    onSimpleExportDelimiterChange: vi.fn(),
    systemNotification: true,
    onSystemNotificationChange: vi.fn(),
    minimizeToTray: true,
    onMinimizeToTrayChange: vi.fn(),
    doubleClickFitView: true,
    onDoubleClickFitViewChange: vi.fn(),
    restoreSession: true,
    onRestoreSessionChange: vi.fn(),
    autoCheckUpdate: true,
    onAutoCheckUpdateChange: vi.fn(),
    updateSource: "github",
    onUpdateSourceChange: vi.fn(),
    maxConcurrentRuns: 4,
    onMaxConcurrentRunsChange: vi.fn(),
    executionHistoryLimit: 50,
    onExecutionHistoryLimitChange: vi.fn(),
    logRetentionDays: 7,
    onLogRetentionDaysChange: vi.fn(),
    autoShowLogPanel: false,
    onAutoShowLogPanelChange: vi.fn(),
    onOpenLogsDir: vi.fn(),
    onResetOnboarding: vi.fn(),
    shortcuts: { ...DEFAULT_SHORTCUTS },
    onShortcutChange: vi.fn(),
    onResetShortcuts: vi.fn(),
    aiConfig,
    onAIConfigChange: vi.fn(),
    showToast: vi.fn(),
    ...overrides,
  };
  const utils = render(
    <ThemeProvider>
      <LanguageProvider>
        <SettingsDialog
          {...(props as React.ComponentProps<typeof SettingsDialog>)}
        />
      </LanguageProvider>
    </ThemeProvider>,
  );
  return { ...utils, props };
}

const rowIds = (container: HTMLElement) =>
  Array.from(container.querySelectorAll("[data-settings-row]"))
    .map((node) => node.getAttribute("data-settings-row"))
    .filter((id): id is string => id !== null);

const searchbox = () => screen.getByRole("searchbox");

const navButtons = (container: HTMLElement) =>
  Array.from(container.querySelectorAll("nav button")) as HTMLElement[];

const selectGroup = (container: HTMLElement, id: string) => {
  const index = SETTINGS_GROUP_IDS.indexOf(id);
  expect(index).toBeGreaterThanOrEqual(0);
  fireEvent.click(navButtons(container)[index]);
};

const type = (value: string) =>
  fireEvent.change(searchbox(), { target: { value } });

beforeEach(() => {
  vi.clearAllMocks();
  class ResizeObserverMock {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  (globalThis as any).ResizeObserver = ResizeObserverMock;
  window.localStorage.clear();
});

describe("settings dialog — structure contracts (design 030 §0.4)", () => {
  it("renders only one category at a time, with every defined row reachable", () => {
    const { container } = renderDialog();

    // Default: the first category only.
    expect(rowIds(container)).toEqual([
      "language",
      "theme",
      "canvas-tone",
      "accent",
      "hue",
      "surface-tint",
      "fit-view",
      "notification",
      "tray",
      "restore-session",
    ]);

    for (const group of SETTINGS_GROUPS) {
      selectGroup(container, group.id);

      // The active group's heading is present and anchored.
      expect(
        container.querySelector(`#${sectionElementId(group.id)}`),
      ).toBeTruthy();

      if (group.summary) {
        // Runtime-built panels: plugin rows come from the catalogue, shortcut
        // rows from the action registry.
        const rendered = rowIds(container);
        const extra = rendered.filter(
          (id) => !group.rows.some((row) => row.id === id),
        );
        expect(
          extra.every(
            (id) => id.startsWith("plugin-") || id.startsWith("shortcut-"),
          ),
        ).toBe(true);
        continue;
      }

      expect(rowIds(container)).toEqual(group.rows.map((row) => row.id));
    }
  });

  it("renders a heading only for the currently selected category", () => {
    const { container } = renderDialog();

    expect(
      container.querySelector(`#${sectionElementId("general")}`),
    ).toBeTruthy();
    expect(
      container.querySelector(`#${sectionElementId("data")}`),
    ).toBeNull();

    selectGroup(container, "data");
    expect(
      container.querySelector(`#${sectionElementId("data")}`),
    ).toBeTruthy();
    expect(
      container.querySelector(`#${sectionElementId("general")}`),
    ).toBeNull();
  });

  it("renders the plugin group's heading, and no row for the group itself", () => {
    const { container } = renderDialog();
    selectGroup(container, "plugins");

    const heading = container.querySelector(
      `#${sectionElementId("plugins")}`,
    ) as HTMLElement;
    expect(heading).toBeTruthy();
    expect(heading.textContent).toContain("Plugins");
    // Its actions live on the heading (see `PluginSection.test.tsx`), and the
    // group is not a row of its own.
    expect(
      heading.querySelector('button[aria-label="Refresh catalog"]'),
    ).toBeTruthy();
    expect(rowIds(container)).not.toContain("plugins");
  });

  // Group order is a product decision: General, Data, Runs & logs,
  // Shortcuts, Plugins, AI, About (Updates + Maintenance).
  // Plugins precede AI because xan must be installed before anything runs.
  it("orders the directory as defined — plugins before AI", () => {
    const { container } = renderDialog();

    expect(navButtons(container).map((button) => button.textContent)).toEqual([
      "General",
      "Data",
      "Runs & logs",
      "Shortcuts",
      "Plugins",
      "AI",
      "About",
    ]);
  });

  it("renders About as a brand block followed by the Updates and Maintenance cards", () => {
    const { container } = renderDialog();
    selectGroup(container, "about");

    const section = container.querySelector(
      `#${sectionElementId("about")}`,
    ) as HTMLElement;
    expect(section).toBeTruthy();
    // The brand block is the page's title; only the two subsection headings
    // remain.
    expect(
      Array.from(section.querySelectorAll("h3")).map((node) => node.textContent),
    ).toEqual(["Updates", "Maintenance"]);

    // Brand block: icon, product name, and version facts.
    expect(container.querySelector('img[src*="app-icon"]')).toBeTruthy();
    expect(container.textContent).toContain("Easy Csv");

    // Two subsections, in order, each with its own heading and rows.
    const updateHeading = container.querySelector(
      `#${sectionElementId("about")}-update`,
    ) as HTMLElement;
    const maintenanceHeading = container.querySelector(
      `#${sectionElementId("about")}-maintenance`,
    ) as HTMLElement;
    expect(updateHeading.textContent).toContain("Updates");
    expect(maintenanceHeading.textContent).toContain("Maintenance");
    expect(
      updateHeading.compareDocumentPosition(maintenanceHeading) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(rowIds(container)).toEqual([
      "update-source",
      "auto-check-update",
      "onboarding-reset",
      "clear-execution-history",
      "ai-clear-conversations",
      "ai-clear-feedback",
      "ai-clear-corrections",
    ]);
  });

  it("lists exactly the same groups in the directory as in the content", () => {
    const { container } = renderDialog();

    const nav = container.querySelector("nav[aria-label]")!;
    expect(nav.querySelectorAll("button").length).toBe(SETTINGS_GROUPS.length);
  });
});

describe("settings dialog — search (design 030 §4.3)", () => {
  it("filters rows by title, across groups", () => {
    const { container } = renderDialog();

    type("tray");

    expect(rowIds(container)).toEqual(["tray"]);
    // The matching group's heading survives as context.
    expect(container.textContent).toContain("General");
  });

  it("filters by a `keywords` alias, which is invisible in the UI", () => {
    const { container } = renderDialog();

    type("dark");

    expect(rowIds(container)).toEqual(["theme"]);
  });

  it("requires every term", () => {
    const { container } = renderDialog();

    type("tray notification");

    expect(rowIds(container)).toEqual([]);
  });

  it("shows the empty state with the query echoed back", () => {
    const { container } = renderDialog();

    type("zzzz");

    expect(rowIds(container)).toEqual([]);
    expect(container.textContent).toContain("zzzz");
    expect(container.textContent).toMatch(/No settings match/);
  });

  it("clears the search on the first Escape and closes on the second", () => {
    const { container, props } = renderDialog();

    type("tray");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(rowIds(container).length).toBeGreaterThan(1);
    expect(props.onClose).not.toHaveBeenCalled();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(props.onClose).toHaveBeenCalledTimes(1);
  });

  it("focuses the search box on `/` when no field has focus", () => {
    renderDialog();

    fireEvent.keyDown(window, { key: "/" });

    expect(document.activeElement).toBe(searchbox());
  });

  it("matches a subgroup name and keeps only that subsection", () => {
    const { container } = renderDialog();

    type("维护");

    expect(rowIds(container)).toEqual([
      "onboarding-reset",
      "clear-execution-history",
      "ai-clear-conversations",
      "ai-clear-feedback",
      "ai-clear-corrections",
    ]);
    expect(container.textContent).toContain("Maintenance");
    expect(container.textContent).not.toContain("Updates");
  });

  it("matches a row inside About and keeps its subsection heading", () => {
    const { container } = renderDialog();

    type("更新源");

    expect(rowIds(container)).toEqual(["update-source"]);
    expect(container.textContent).toContain("Updates");
    expect(container.textContent).not.toContain("Maintenance");
  });
});

describe("settings dialog — whole-row activation (design 030 §4.2)", () => {
  // Clicking a row must do what clicking its control does. `delimiter` used to
  // fall through to the "inert" branch, so its row silently did nothing while
  // the AI dropdowns next to it worked.
  it("opens the delimiter dropdown when its row is clicked", () => {
    const { container } = renderDialog();
    selectGroup(container, "data");
    const row = container.querySelector(
      '[data-settings-row="delimiter"]',
    ) as HTMLElement;
    const combo = row.querySelector('[role="combobox"]') as HTMLInputElement;

    fireEvent.click(row);

    expect(document.activeElement).toBe(combo);
    // Row activation now delegates a control click (`Select` never opens on
    // focus). The list is portaled to `document.body` (the
    // group card clips its rows, design 084 feedback), so it is not a child of
    // the row anymore.
    expect(document.querySelector('[role="listbox"]')).toBeTruthy();
    expect(row.className).toContain("cursor-pointer");
  });

  it("toggles the switch when its row is clicked", () => {
    const { container, props } = renderDialog({ noHeaders: false });
    selectGroup(container, "data");
    const row = container.querySelector(
      '[data-settings-row="no-headers"]',
    ) as HTMLElement;
    const control = row.querySelector('[role="switch"]') as HTMLElement;

    expect(control.getAttribute("aria-checked")).toBe("false");

    fireEvent.click(row);

    expect(props.onNoHeadersChange).toHaveBeenCalledWith(true);
  });

  it("paints the switch with the accent when it is on", () => {
    const { container } = renderDialog({ noHeaders: true });
    selectGroup(container, "data");
    const control = container.querySelector(
      '[data-settings-row="no-headers"] [role="switch"]',
    ) as HTMLElement;

    expect(control.getAttribute("aria-checked")).toBe("true");
    // The control must follow the accent, not stay on a neutral colour.
    expect(control.className).toContain("bg-primary");
  });

  it("toggles restore-session from its row", () => {
    const { container, props } = renderDialog({ restoreSession: true });
    const row = container.querySelector(
      '[data-settings-row="restore-session"]',
    ) as HTMLElement;

    fireEvent.click(row);

    expect(props.onRestoreSessionChange).toHaveBeenCalledWith(false);
  });
});

describe("settings dialog — new defaults", () => {
  it("reports the table export format and delimiter defaults", () => {
    const { container, props } = renderDialog();
    selectGroup(container, "data");

    const formatRow = container.querySelector(
      '[data-settings-row="export-format"]',
    ) as HTMLElement;
    fireEvent.click(within(formatRow).getByRole("radio", { name: "Excel" }));
    expect(props.onSimpleExportFormatChange).toHaveBeenCalledWith("xlsx");

    const delimiterRow = container.querySelector(
      '[data-settings-row="export-delimiter"]',
    ) as HTMLElement;
    const combo = within(delimiterRow).getByRole("combobox") as HTMLInputElement;
    expect(combo.value).toBe("Follow source file");
    fireEvent.click(combo);
    const option = screen
      .getAllByRole("option")
      .find((node) => node.textContent === "Semicolon (;)");
    fireEvent.click(option!);
    expect(props.onSimpleExportDelimiterChange).toHaveBeenCalledWith(";");
  });

  it("reports the execution history limit", () => {
    const { container, props } = renderDialog({ executionHistoryLimit: 50 });
    selectGroup(container, "run-logs");

    const row = container.querySelector(
      '[data-settings-row="execution-history-limit"]',
    ) as HTMLElement;
    const combo = within(row).getByRole("combobox") as HTMLInputElement;
    expect(combo.value).toBe("50");
    fireEvent.click(combo);
    const option = screen
      .getAllByRole("option")
      .find((node) => node.textContent === "100");
    fireEvent.click(option!);

    expect(props.onExecutionHistoryLimitChange).toHaveBeenCalledWith(100);
  });
});

describe("settings dialog — accent row (design 034)", () => {
  it("renders the accent row with its four presets, ink selected", () => {
    const { container } = renderDialog();
    const row = container.querySelector(
      '[data-settings-row="accent"]',
    ) as HTMLElement;

    const radios = Array.from(row.querySelectorAll('[role="radio"]'));
    // 040: the presets are colour chips, so the name lives in `aria-label` and
    // the colour itself in `data-swatch` — the value belongs to `index.css`,
    // next to the `[data-accent]` tokens it mirrors.
    expect(radios.map((radio) => radio.getAttribute("aria-label"))).toEqual([
      "Ink",
      "Teal",
      "Clay",
      "Graphite",
      "Rose",
      "Violet",
      "Olive",
      "Indigo",
    ]);
    expect(radios.map((radio) => radio.getAttribute("data-swatch"))).toEqual([
      "ink",
      "teal",
      "clay",
      "graphite",
      "pink",
      "purple",
      "olive",
      "indigo",
    ]);
    expect(
      row
        .querySelector('[role="radio"][aria-checked="true"]')
        ?.getAttribute("aria-label"),
    ).toBe("Ink");
  });

  it("writes the chosen accent and lands it on the document", () => {
    renderDialog();

    fireEvent.click(screen.getByRole("radio", { name: "Teal" }));

    expect(window.localStorage.getItem("easy-csv-accent")).toBe("teal");
    expect(document.documentElement.dataset.accent).toBe("teal");
  });

  it("finds the accent row by its Chinese and English aliases", () => {
    const { container } = renderDialog();

    type("墨蓝");
    expect(rowIds(container)).toEqual(["accent"]);

    type("ink");
    expect(rowIds(container)).toEqual(["accent"]);
  });

  it("writes the hue override and clears it when choosing a preset", () => {
    renderDialog();

    fireEvent.change(screen.getByRole("slider", { name: "Hue" }), {
      target: { value: "312" },
    });
    expect(window.localStorage.getItem("easy-csv-accent-hue")).toBe("312");
    expect(document.documentElement.style.getPropertyValue("--acc-h")).toBe(
      "312",
    );

    fireEvent.click(screen.getByRole("radio", { name: "Teal" }));
    expect(window.localStorage.getItem("easy-csv-accent-hue")).toBeNull();
  });

  it("toggles surface tint from its row", () => {
    const { container } = renderDialog();

    const tintSwitch = container.querySelector(
      '[data-settings-row="surface-tint"] [role="switch"]',
    ) as HTMLElement;
    fireEvent.click(tintSwitch);
    expect(document.documentElement.dataset.surfaceTint).toBe("on");
    expect(window.localStorage.getItem("easy-csv-surface-tint")).toBe("1");
  });

  it("writes the canvas tone and resets it to paper", () => {
    renderDialog();

    fireEvent.click(screen.getByRole("radio", { name: "Cool" }));
    expect(window.localStorage.getItem("easy-csv-canvas-tone")).toBe("cool");
    expect(document.documentElement.dataset.canvasTone).toBe("cool");

    fireEvent.click(screen.getByRole("button", { name: /Reset/i }));
    expect(window.localStorage.getItem("easy-csv-canvas-tone")).toBe("paper");
    expect(document.documentElement.dataset.canvasTone).toBe("paper");
  });

  it("resets appearance and accent to their defaults", () => {
    const { container } = renderDialog();

    fireEvent.click(screen.getByRole("radio", { name: "Teal" }));
    fireEvent.click(
      container.querySelector(
        '[data-settings-row="surface-tint"] [role="switch"]',
      ) as HTMLElement,
    );
    fireEvent.click(screen.getByRole("button", { name: /Reset/i }));

    expect(window.localStorage.getItem("easy-csv-accent")).toBe("ink");
    expect(window.localStorage.getItem("easy-csv-surface-tint")).toBe("0");
    expect(window.localStorage.getItem("easy-csv-accent-hue")).toBeNull();
    expect(window.localStorage.getItem("vite-ui-theme")).toBe("system");
    expect(document.documentElement.dataset.accent).toBe("ink");
    expect(document.documentElement.dataset.surfaceTint).toBe("off");
  });
});

describe("settings dialog — shortcuts (design 083)", () => {
  const keycap = (container: HTMLElement, action: string) =>
    container.querySelector(
      `[data-settings-row="shortcut-${action}"] button`,
    ) as HTMLElement;

  it("renders one keycap per action, showing the current binding", () => {
    const { container } = renderDialog();
    selectGroup(container, "shortcuts");

    // 13 actions: 12 from design 083 plus 结果抽屉 (`Alt+R`, design 084).
    expect(
      container.querySelectorAll('[data-settings-row^="shortcut-"]').length,
    ).toBe(13);
    expect(keycap(container, "toggleResults").textContent).toMatch(/\+ R$/);
    // Mod is shown as the platform's own key, never as the literal `Mod`.
    expect(keycap(container, "savePipeline").textContent).toMatch(/\+ S$/);
    expect(keycap(container, "savePipeline").textContent).not.toContain("Mod");
  });

  it("records a new combo when a keycap is clicked and keys are pressed", () => {
    const { container, props } = renderDialog();
    selectGroup(container, "shortcuts");

    fireEvent.click(keycap(container, "openFile"));
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });

    expect(props.onShortcutChange).toHaveBeenCalledWith("openFile", "Mod+K");
  });

  it("rejects a combo another action already uses", () => {
    const { container, props } = renderDialog();
    selectGroup(container, "shortcuts");

    fireEvent.click(keycap(container, "openFile"));
    fireEvent.keyDown(window, { key: "s", ctrlKey: true });

    expect(props.onShortcutChange).not.toHaveBeenCalled();
    expect(container.textContent).toMatch(/Conflicts with .*Save/);
  });

  it("rejects a bare letter, and Esc cancels recording", () => {
    const { container, props } = renderDialog();
    selectGroup(container, "shortcuts");

    fireEvent.click(keycap(container, "openFile"));
    fireEvent.keyDown(window, { key: "k" });
    expect(props.onShortcutChange).not.toHaveBeenCalled();
    expect(container.textContent).toMatch(/Needs Ctrl/);

    fireEvent.keyDown(window, { key: "Escape" });
    // Recording ended: a plain Ctrl+K is no longer captured.
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(props.onShortcutChange).not.toHaveBeenCalled();
  });

  it("offers a reset only once a binding differs from the default", () => {
    const { container, props } = renderDialog({
      shortcuts: { ...DEFAULT_SHORTCUTS, openFile: "Mod+K" },
    });
    selectGroup(container, "shortcuts");

    fireEvent.click(screen.getByRole("button", { name: /Reset all/i }));

    expect(props.onResetShortcuts).toHaveBeenCalledTimes(1);
  });
});

describe("settings dialog — directory and footer", () => {
  it("shows only the clicked category's settings and marks it active", () => {
    const { container } = renderDialog();

    fireEvent.click(
      screen.getByRole("button", { name: "Data" }),
    );

    expect(rowIds(container)).toEqual([
      "delimiter",
      "no-headers",
      "export-format",
      "export-delimiter",
    ]);
    expect(
      container.querySelector(`#${sectionElementId("data")}`),
    ).toBeTruthy();
    expect(
      container.querySelector(`#${sectionElementId("general")}`),
    ).toBeNull();
    expect(screen.queryByText("Language")).toBeNull();
    const active = navButtons(container).filter(
      (button) => button.getAttribute("aria-current") === "true",
    );
    expect(active.map((button) => button.textContent)).toEqual([
      "Data",
    ]);
  });

  it("clears the search and switches category when a directory entry is clicked", () => {
    const { container } = renderDialog();
    type("tray");
    expect(rowIds(container)).toEqual(["tray"]);

    selectGroup(container, "data");

    expect((searchbox() as HTMLInputElement).value).toBe("");
    expect(rowIds(container)).toEqual([
      "delimiter",
      "no-headers",
      "export-format",
      "export-delimiter",
    ]);
    expect(
      container.querySelector(`#${sectionElementId("data")}`),
    ).toBeTruthy();
  });

  it("resets the six values the old footer reset", () => {
    const { props } = renderDialog();

    fireEvent.click(screen.getByRole("button", { name: /Reset/i }));

    expect(props.onDelimiterModeChange).toHaveBeenCalledWith("auto");
    expect(props.onNoHeadersChange).toHaveBeenCalledWith(false);
    expect(props.onSystemNotificationChange).toHaveBeenCalledWith(true);
    expect(props.onMinimizeToTrayChange).toHaveBeenCalledWith(true);
    expect(props.onDoubleClickFitViewChange).toHaveBeenCalledWith(true);
  });

  it("has no manual save button — changes save themselves", () => {
    const { container, props } = renderDialog();
    selectGroup(container, "data");

    // Every control receives its change callback directly and the data layer
    // persists it; there is no footer action to wait for.
    expect(
      screen.queryByRole("button", { name: /Save Settings/i }),
    ).toBeNull();
    expect(screen.getByRole("button", { name: /Reset to defaults/i }))
      .toBeTruthy();

    fireEvent.click(
      container.querySelector(
        '[data-settings-row="no-headers"] [role="switch"]',
      ) as HTMLElement,
    );
    expect(props.onNoHeadersChange).toHaveBeenCalledWith(true);
  });

  it("renders nothing while closed", () => {
    const { container } = renderDialog({ isOpen: false });
    expect(container.querySelector('[role="dialog"]')).toBeNull();
  });
});
