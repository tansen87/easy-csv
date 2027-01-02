import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import {
  SETTINGS_WRITE_DEBOUNCE_MS,
  useAppSettings,
} from "@/hooks/useAppSettings";

const mockInvoke = vi.mocked(invoke);

function setup() {
  const showToast = vi.fn();
  const showToastRef = { current: showToast };
  const view = renderHook(() => useAppSettings(showToastRef));
  return { ...view, showToast };
}

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

beforeEach(() => {
  vi.clearAllMocks();
  vi.useFakeTimers();
  mockInvoke.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

type SetterCase = {
  name: string;
  setter: keyof ReturnType<typeof useAppSettings>;
  valueKey: keyof ReturnType<typeof useAppSettings>;
  value: unknown;
  command: string;
  args: Record<string, unknown>;
};

const CASES: SetterCase[] = [
  {
    name: "default delimiter",
    setter: "setDefaultDelimiter",
    valueKey: "defaultDelimiter",
    value: ";",
    command: "set_default_delimiter",
    args: { delimiter: ";" },
  },
  {
    name: "auto-detect delimiter",
    setter: "setAutoDetectDelimiter",
    valueKey: "autoDetectDelimiter",
    value: false,
    command: "set_auto_detect_delimiter",
    args: { enabled: false },
  },
  {
    name: "no headers",
    setter: "setNoHeaders",
    valueKey: "noHeaders",
    value: true,
    command: "set_no_headers",
    args: { noHeaders: true },
  },
  {
    name: "system notification",
    setter: "setSystemNotification",
    valueKey: "systemNotification",
    value: false,
    command: "set_system_notification",
    args: { show: false },
  },
  {
    name: "minimize to tray",
    setter: "setMinimizeToTray",
    valueKey: "minimizeToTray",
    value: false,
    command: "set_minimize_to_tray",
    args: { minimize: false },
  },
  {
    name: "double-click fit view",
    setter: "setDoubleClickFitView",
    valueKey: "doubleClickFitView",
    value: false,
    command: "set_double_click_fit_view",
    args: { enabled: false },
  },
  {
    name: "auto check update",
    setter: "setAutoCheckUpdate",
    valueKey: "autoCheckUpdate",
    value: false,
    command: "set_auto_check_update",
    args: { enabled: false },
  },
  {
    name: "update source",
    setter: "setUpdateSource",
    valueKey: "updateSource",
    value: "gitee",
    command: "set_update_source",
    args: { source: "gitee" },
  },
  {
    name: "concurrency limit",
    setter: "setMaxConcurrentRuns",
    valueKey: "maxConcurrentRuns",
    value: 12,
    command: "set_max_concurrent_runs",
    args: { value: 12 },
  },
  {
    name: "log retention",
    setter: "setLogRetentionDays",
    valueKey: "logRetentionDays",
    value: 30,
    command: "set_log_retention_days",
    args: { value: 30 },
  },
  {
    name: "auto-open log panel",
    setter: "setAutoShowLogPanel",
    valueKey: "autoShowLogPanel",
    value: true,
    command: "set_auto_show_log_panel",
    args: { enabled: true },
  },
  {
    name: "restore session",
    setter: "setRestoreSession",
    valueKey: "restoreSession",
    value: false,
    command: "set_restore_session",
    args: { enabled: false },
  },
  {
    name: "table export format",
    setter: "setSimpleExportFormat",
    valueKey: "simpleExportFormat",
    value: "xlsx",
    command: "set_simple_export_format",
    args: { format: "xlsx" },
  },
  {
    name: "table export delimiter",
    setter: "setSimpleExportDelimiter",
    valueKey: "simpleExportDelimiter",
    value: ";",
    command: "set_simple_export_delimiter",
    args: { delimiter: ";" },
  },
  {
    name: "execution history limit",
    setter: "setExecutionHistoryLimit",
    valueKey: "executionHistoryLimit",
    value: 20,
    command: "set_execution_history_limit",
    args: { value: 20 },
  },
];

describe("useAppSettings — debounced auto-save", () => {
  it.each(CASES)(
    "updates $name at once, then persists it after the debounce",
    async ({ setter, valueKey, value, command, args }) => {
      const { result } = setup();

      let write!: Promise<void>;
      act(() => {
        write = (
          result.current[setter] as (v: unknown) => Promise<void>
        )(value);
      });

      // State is optimistic; nothing has hit the backend yet.
      expect(result.current[valueKey]).toEqual(value);
      expect(mockInvoke).not.toHaveBeenCalled();

      await act(async () => {
        await vi.advanceTimersByTimeAsync(SETTINGS_WRITE_DEBOUNCE_MS);
        await write;
      });

      expect(mockInvoke).toHaveBeenCalledTimes(1);
      expect(mockInvoke).toHaveBeenCalledWith(command, args);
    },
  );

  it("coalesces rapid changes to one setting into a single write with the last value", async () => {
    const { result } = setup();

    let first!: Promise<void>;
    act(() => {
      first = result.current.setMaxConcurrentRuns(5);
    });
    await advance(SETTINGS_WRITE_DEBOUNCE_MS - 100);
    expect(mockInvoke).not.toHaveBeenCalled();

    // Two more changes inside the window: the timer restarts and all three
    // callers share one write.
    let second!: Promise<void>;
    let third!: Promise<void>;
    act(() => {
      second = result.current.setMaxConcurrentRuns(8);
      third = result.current.setMaxConcurrentRuns(12);
    });
    expect(result.current.maxConcurrentRuns).toBe(12);

    await advance(SETTINGS_WRITE_DEBOUNCE_MS - 1);
    expect(mockInvoke).not.toHaveBeenCalled();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
      await Promise.all([first, second, third]);
    });

    const writes = mockInvoke.mock.calls.filter(
      ([cmd]) => cmd === "set_max_concurrent_runs",
    );
    expect(writes).toHaveLength(1);
    expect(writes[0][1]).toEqual({ value: 12 });
  });

  it("keeps different settings on their own timers", async () => {
    const { result } = setup();

    await act(async () => {
      void result.current.setNoHeaders(true);
      void result.current.setMinimizeToTray(false);
      await vi.advanceTimersByTimeAsync(SETTINGS_WRITE_DEBOUNCE_MS);
    });

    expect(mockInvoke).toHaveBeenCalledWith("set_no_headers", {
      noHeaders: true,
    });
    expect(mockInvoke).toHaveBeenCalledWith("set_minimize_to_tray", {
      minimize: false,
    });
  });

  it("flushPending writes a queued change immediately and cancels its timer", async () => {
    const { result } = setup();

    let write!: Promise<void>;
    act(() => {
      write = result.current.setNoHeaders(true);
    });
    expect(mockInvoke).not.toHaveBeenCalled();

    await act(async () => {
      result.current.flushPending();
      await write;
    });

    expect(mockInvoke).toHaveBeenCalledWith("set_no_headers", {
      noHeaders: true,
    });

    await advance(SETTINGS_WRITE_DEBOUNCE_MS * 2);
    expect(
      mockInvoke.mock.calls.filter(([cmd]) => cmd === "set_no_headers"),
    ).toHaveLength(1);
  });

  it("keeps the new value and reports a toast when a write fails", async () => {
    mockInvoke.mockRejectedValueOnce("disk full");
    const { result, showToast } = setup();

    await act(async () => {
      const write = result.current.setNoHeaders(true);
      await vi.advanceTimersByTimeAsync(SETTINGS_WRITE_DEBOUNCE_MS);
      await write;
    });

    expect(result.current.noHeaders).toBe(true);
    expect(showToast).toHaveBeenCalledWith(
      expect.stringContaining("Failed to save no headers"),
      "error",
    );
  });

  it("serializes writes so an earlier write cannot land after a later one", async () => {
    const resolvers: Array<() => void> = [];
    const writes: unknown[] = [];
    mockInvoke.mockImplementation((cmd: string, args?: unknown) => {
      if (cmd === "set_max_concurrent_runs") {
        writes.push(args);
        return new Promise<void>((resolve) => {
          resolvers.push(resolve);
        });
      }
      return Promise.resolve();
    });
    const { result } = setup();

    let first!: Promise<void>;
    act(() => {
      first = result.current.setMaxConcurrentRuns(8);
    });
    await advance(SETTINGS_WRITE_DEBOUNCE_MS);
    expect(writes).toEqual([{ value: 8 }]);

    let second!: Promise<void>;
    act(() => {
      second = result.current.setMaxConcurrentRuns(12);
    });
    await advance(SETTINGS_WRITE_DEBOUNCE_MS);
    // The second write is queued behind the still-running first one.
    expect(writes).toHaveLength(1);

    await act(async () => {
      resolvers[0]();
      await first;
      await Promise.resolve();
    });
    expect(writes).toEqual([{ value: 8 }, { value: 12 }]);

    await act(async () => {
      resolvers[1]();
      await second;
    });
    expect(result.current.maxConcurrentRuns).toBe(12);
  });

  it("loadAll only reads — loading never schedules a write", async () => {
    mockInvoke.mockImplementation(async (cmd: string) => {
      switch (cmd) {
        case "get_default_delimiter":
          return ";";
        case "get_auto_detect_delimiter":
          return false;
        case "get_max_concurrent_runs":
          return 8;
        case "get_log_retention_days":
          return 14;
        case "get_restore_session":
          return false;
        case "get_simple_export_format":
          return "xlsx";
        case "get_simple_export_delimiter":
          return ";";
        case "get_execution_history_limit":
          return 100;
        default:
          return null;
      }
    });
    const { result } = setup();

    await act(async () => {
      await result.current.loadAll();
    });
    await advance(SETTINGS_WRITE_DEBOUNCE_MS * 2);

    expect(result.current.defaultDelimiter).toBe(";");
    expect(result.current.autoDetectDelimiter).toBe(false);
    expect(result.current.maxConcurrentRuns).toBe(8);
    expect(result.current.logRetentionDays).toBe(14);
    expect(result.current.restoreSession).toBe(false);
    expect(result.current.simpleExportFormat).toBe("xlsx");
    expect(result.current.simpleExportDelimiter).toBe(";");
    expect(result.current.executionHistoryLimit).toBe(100);
    const setCalls = mockInvoke.mock.calls.filter(([cmd]) =>
      String(cmd).startsWith("set_"),
    );
    expect(setCalls).toHaveLength(0);
  });
});