import { useState, useCallback, useRef, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { UpdateSource } from "@/services/update";
import type { SimpleExportFormat } from "@/types/xan";

/** Export delimiters the table workspace understands (`"auto"` = source file). */
const SIMPLE_EXPORT_DELIMITERS = new Set(["auto", ",", ";", "\t", "|", "^"]);

type ShowToast = (
  message: string,
  type?: "info" | "success" | "warning" | "error",
) => void;

/** A burst of changes to one setting inside this window becomes one write. */
export const SETTINGS_WRITE_DEBOUNCE_MS = 300;

interface PendingWrite {
  args: Record<string, unknown>;
  label: string;
  timer: ReturnType<typeof setTimeout>;
  /** Resolvers of every setter call folded into this write. */
  waiters: Array<() => void>;
}

/**
 * App settings, saved automatically on every change.
 *
 * Each setter updates React state immediately (so the UI never waits on the
 * backend) and schedules a write to the config store, debounced per setting:
 * a quick burst of changes - clicking a stepper, toggling a switch twice -
 * collapses into one write carrying the last value. Pending writes are flushed
 * when the settings dialog closes and when the page goes away, so the final
 * change is never lost. Writes for the same command are serialized, so an
 * earlier write can never land after a later one. A failed write surfaces a
 * toast and keeps the UI value.
 */
export function useAppSettings(showToastRef: React.RefObject<ShowToast>) {
  const [defaultDelimiter, setDefaultDelimiterState] = useState(",");
  const [autoDetectDelimiter, setAutoDetectDelimiterState] = useState(true);
  const [noHeaders, setNoHeadersState] = useState(false);
  const [systemNotification, setSystemNotificationState] = useState(true);
  const [minimizeToTray, setMinimizeToTrayState] = useState(true);
  const [doubleClickFitView, setDoubleClickFitViewState] = useState(true);
  const [autoCheckUpdate, setAutoCheckUpdateState] = useState(true);
  /** Single source for app updates and plugins: GitHub (default) or Gitee. */
  const [updateSource, setUpdateSourceState] = useState<UpdateSource>("github");
  /** Parallel run limit; the backend clamps to 1..=16. */
  const [maxConcurrentRuns, setMaxConcurrentRunsState] = useState(4);
  /** Log file retention in days; 0 = memory only. */
  const [logRetentionDays, setLogRetentionDaysState] = useState(7);
  /** Auto-open the log drawer when a run starts (071); default off. */
  const [autoShowLogPanel, setAutoShowLogPanelState] = useState(false);
  /** Reopen the previous session's tabs and panel layout on launch. */
  const [restoreSession, setRestoreSessionState] = useState(true);
  /** Default file type for the table workspace's "Run & export". */
  const [simpleExportFormat, setSimpleExportFormatState] =
    useState<SimpleExportFormat>("csv");
  /** `"auto"` follows the source file's detected delimiter. */
  const [simpleExportDelimiter, setSimpleExportDelimiterState] = useState("auto");
  /** Execution history retention: 20 / 50 / 100 records. */
  const [executionHistoryLimit, setExecutionHistoryLimitState] = useState(50);

  /** Tail of the in-flight write chain per backend command. */
  const writeQueues = useRef<Map<string, Promise<void>>>(new Map());
  /** Settings waiting on their debounce timer, keyed by backend command. */
  const pendingWrites = useRef<Map<string, PendingWrite>>(new Map());

  /** Send one write, queued behind any earlier write for the same command. */
  const runWrite = useCallback(
    (command: string, args: Record<string, unknown>, label: string) => {
      const previous = writeQueues.current.get(command) ?? Promise.resolve();
      const next = previous.then(async () => {
        try {
          await invoke(command, args);
        } catch (error) {
          showToastRef.current(`Failed to save ${label}: ${error}`, "error");
        }
      });
      writeQueues.current.set(command, next);
      return next;
    },
    [showToastRef],
  );

  /** Write a pending setting now instead of waiting out its debounce. */
  const flushCommand = useCallback(
    (command: string) => {
      const entry = pendingWrites.current.get(command);
      if (!entry) return;
      clearTimeout(entry.timer);
      pendingWrites.current.delete(command);
      void runWrite(command, entry.args, entry.label).then(() => {
        for (const resolve of entry.waiters) resolve();
      });
    },
    [runWrite],
  );

  /** Flush every setting still waiting on its debounce timer. */
  const flushPending = useCallback(() => {
    for (const command of [...pendingWrites.current.keys()]) {
      flushCommand(command);
    }
  }, [flushCommand]);

  /**
   * Persist one setting after a short debounce. Repeated changes to the same
   * command inside the window replace the pending value, reset the timer and
   * fold their promises into the single write. The returned promise (never
   * rejects - failures are reported by toast) settles once that write is done,
   * so callers that have follow-up work can await it.
   */
  const persist = useCallback(
    (command: string, args: Record<string, unknown>, label: string) => {
      return new Promise<void>((resolve) => {
        const queued = pendingWrites.current.get(command);
        if (queued) {
          clearTimeout(queued.timer);
          queued.args = args;
          queued.label = label;
          queued.waiters.push(resolve);
          queued.timer = setTimeout(
            () => flushCommand(command),
            SETTINGS_WRITE_DEBOUNCE_MS,
          );
          return;
        }
        pendingWrites.current.set(command, {
          args,
          label,
          waiters: [resolve],
          timer: setTimeout(
            () => flushCommand(command),
            SETTINGS_WRITE_DEBOUNCE_MS,
          ),
        });
      });
    },
    [flushCommand],
  );

  // Safety net for exits that do not go through the settings dialog: flush on
  // page hide and on unmount so the last change is not lost to the debounce.
  useEffect(() => {
    const onPageHide = () => flushPending();
    window.addEventListener("beforeunload", onPageHide);
    window.addEventListener("pagehide", onPageHide);
    return () => {
      window.removeEventListener("beforeunload", onPageHide);
      window.removeEventListener("pagehide", onPageHide);
      flushPending();
    };
  }, [flushPending]);

  const setDefaultDelimiter = useCallback(
    (value: string) => {
      setDefaultDelimiterState(value);
      return persist(
        "set_default_delimiter",
        { delimiter: value },
        "default delimiter",
      );
    },
    [persist],
  );

  const setAutoDetectDelimiter = useCallback(
    (value: boolean) => {
      setAutoDetectDelimiterState(value);
      return persist(
        "set_auto_detect_delimiter",
        { enabled: value },
        "auto-detect delimiter",
      );
    },
    [persist],
  );

  const setNoHeaders = useCallback(
    (value: boolean) => {
      setNoHeadersState(value);
      return persist("set_no_headers", { noHeaders: value }, "no headers");
    },
    [persist],
  );

  const setSystemNotification = useCallback(
    (value: boolean) => {
      setSystemNotificationState(value);
      return persist(
        "set_system_notification",
        { show: value },
        "system notification",
      );
    },
    [persist],
  );

  const setMinimizeToTray = useCallback(
    (value: boolean) => {
      setMinimizeToTrayState(value);
      return persist(
        "set_minimize_to_tray",
        { minimize: value },
        "minimize to tray",
      );
    },
    [persist],
  );

  const setDoubleClickFitView = useCallback(
    (value: boolean) => {
      setDoubleClickFitViewState(value);
      return persist(
        "set_double_click_fit_view",
        { enabled: value },
        "double-click fit view",
      );
    },
    [persist],
  );

  const setAutoCheckUpdate = useCallback(
    (value: boolean) => {
      setAutoCheckUpdateState(value);
      return persist(
        "set_auto_check_update",
        { enabled: value },
        "auto check update",
      );
    },
    [persist],
  );

  const setUpdateSource = useCallback(
    (value: UpdateSource) => {
      setUpdateSourceState(value);
      return persist(
        "set_update_source",
        { source: value },
        "update source",
      );
    },
    [persist],
  );

  const setMaxConcurrentRuns = useCallback(
    (value: number) => {
      setMaxConcurrentRunsState(value);
      return persist(
        "set_max_concurrent_runs",
        { value },
        "concurrency limit",
      );
    },
    [persist],
  );

  const setLogRetentionDays = useCallback(
    (value: number) => {
      setLogRetentionDaysState(value);
      return persist(
        "set_log_retention_days",
        { value },
        "log retention",
      );
    },
    [persist],
  );

  const setAutoShowLogPanel = useCallback(
    (value: boolean) => {
      setAutoShowLogPanelState(value);
      return persist(
        "set_auto_show_log_panel",
        { enabled: value },
        "auto-open log panel",
      );
    },
    [persist],
  );

  const setRestoreSession = useCallback(
    (value: boolean) => {
      setRestoreSessionState(value);
      return persist(
        "set_restore_session",
        { enabled: value },
        "restore session",
      );
    },
    [persist],
  );

  const setSimpleExportFormat = useCallback(
    (value: SimpleExportFormat) => {
      setSimpleExportFormatState(value);
      return persist(
        "set_simple_export_format",
        { format: value },
        "table export format",
      );
    },
    [persist],
  );

  const setSimpleExportDelimiter = useCallback(
    (value: string) => {
      setSimpleExportDelimiterState(value);
      return persist(
        "set_simple_export_delimiter",
        { delimiter: value },
        "table export delimiter",
      );
    },
    [persist],
  );

  const setExecutionHistoryLimit = useCallback(
    (value: number) => {
      setExecutionHistoryLimitState(value);
      return persist(
        "set_execution_history_limit",
        { value },
        "execution history limit",
      );
    },
    [persist],
  );

  const loadDefaultDelimiter = useCallback(async () => {
    try {
      const saved = await invoke<string | null>("get_default_delimiter");
      if (saved) setDefaultDelimiterState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load default delimiter: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadAutoDetectDelimiter = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_auto_detect_delimiter");
      if (saved !== null) setAutoDetectDelimiterState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load auto-detect delimiter setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadNoHeaders = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_no_headers");
      if (saved !== null) setNoHeadersState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load no headers setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadSystemNotification = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_system_notification");
      if (saved !== null) setSystemNotificationState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load notification setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadMinimizeToTray = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_minimize_to_tray");
      if (saved !== null) setMinimizeToTrayState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load minimize to tray setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadDoubleClickFitView = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_double_click_fit_view");
      if (saved !== null) setDoubleClickFitViewState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load double click fit view setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadAutoCheckUpdate = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_auto_check_update");
      if (saved !== null) setAutoCheckUpdateState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load update check setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadUpdateSource = useCallback(async () => {
    try {
      const saved = await invoke<string | null>("get_update_source");
      if (saved === "github" || saved === "gitee") setUpdateSourceState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load update source setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadMaxConcurrentRuns = useCallback(async () => {
    try {
      const saved = await invoke<number | null>("get_max_concurrent_runs");
      if (saved !== null) setMaxConcurrentRunsState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load concurrency limit: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadLogRetentionDays = useCallback(async () => {
    try {
      const saved = await invoke<number | null>("get_log_retention_days");
      if (saved !== null) setLogRetentionDaysState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load log retention setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadAutoShowLogPanel = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_auto_show_log_panel");
      if (saved !== null) setAutoShowLogPanelState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load auto-open log setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadRestoreSession = useCallback(async () => {
    try {
      const saved = await invoke<boolean | null>("get_restore_session");
      if (saved !== null) setRestoreSessionState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load restore session setting: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadSimpleExportFormat = useCallback(async () => {
    try {
      const saved = await invoke<string | null>("get_simple_export_format");
      if (saved === "csv" || saved === "xlsx") setSimpleExportFormatState(saved);
    } catch (error) {
      showToastRef.current(
        `Failed to load table export format: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadSimpleExportDelimiter = useCallback(async () => {
    try {
      const saved = await invoke<string | null>("get_simple_export_delimiter");
      if (typeof saved === "string" && SIMPLE_EXPORT_DELIMITERS.has(saved)) {
        setSimpleExportDelimiterState(saved);
      }
    } catch (error) {
      showToastRef.current(
        `Failed to load table export delimiter: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadExecutionHistoryLimit = useCallback(async () => {
    try {
      const saved = await invoke<number | null>("get_execution_history_limit");
      if (saved === 20 || saved === 50 || saved === 100) {
        setExecutionHistoryLimitState(saved);
      }
    } catch (error) {
      showToastRef.current(
        `Failed to load execution history limit: ${error}`,
        "error",
      );
    }
  }, [showToastRef]);

  const loadAll = useCallback(async () => {
    await Promise.all([
      loadDefaultDelimiter(),
      loadAutoDetectDelimiter(),
      loadNoHeaders(),
      loadSystemNotification(),
      loadMinimizeToTray(),
      loadDoubleClickFitView(),
      loadAutoCheckUpdate(),
      loadUpdateSource(),
      loadMaxConcurrentRuns(),
      loadLogRetentionDays(),
      loadAutoShowLogPanel(),
      loadRestoreSession(),
      loadSimpleExportFormat(),
      loadSimpleExportDelimiter(),
      loadExecutionHistoryLimit(),
    ]);
  }, [
    loadDefaultDelimiter,
    loadAutoDetectDelimiter,
    loadNoHeaders,
    loadSystemNotification,
    loadMinimizeToTray,
    loadDoubleClickFitView,
    loadAutoCheckUpdate,
    loadUpdateSource,
    loadMaxConcurrentRuns,
    loadLogRetentionDays,
    loadAutoShowLogPanel,
    loadRestoreSession,
    loadSimpleExportFormat,
    loadSimpleExportDelimiter,
    loadExecutionHistoryLimit,
  ]);

  return {
    defaultDelimiter,
    setDefaultDelimiter,
    autoDetectDelimiter,
    setAutoDetectDelimiter,
    noHeaders,
    setNoHeaders,
    systemNotification,
    setSystemNotification,
    minimizeToTray,
    setMinimizeToTray,
    doubleClickFitView,
    setDoubleClickFitView,
    autoCheckUpdate,
    setAutoCheckUpdate,
    updateSource,
    setUpdateSource,
    maxConcurrentRuns,
    setMaxConcurrentRuns,
    logRetentionDays,
    setLogRetentionDays,
    autoShowLogPanel,
    setAutoShowLogPanel,
    restoreSession,
    setRestoreSession,
    simpleExportFormat,
    setSimpleExportFormat,
    simpleExportDelimiter,
    setSimpleExportDelimiter,
    executionHistoryLimit,
    setExecutionHistoryLimit,
    loadAll,
    flushPending,
  };
}