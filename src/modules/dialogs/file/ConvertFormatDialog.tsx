import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertCircle,
  CheckCircle2,
  MinusCircle,
  RefreshCw,
  Trash2,
  X,
} from "lucide-react";

import { ScrollArea } from "@/components/ui/ScrollArea";
import { Button } from "@/components/ui/Button";
import { RunTimer } from "@/components/ui/RunTimer";
import { useLanguage } from "@/i18n";
import { useToolRun } from "@/hooks/useToolRuns";
import { cn } from "@/lib/utils";
import { formatDateTime, formatElapsed } from "@/utils/format";
import {
  TARGET_FORMATS,
  formatLabel,
  isTargetFormat,
  type TargetFormat,
} from "@/utils/convertFormats";
import {
  clearLastConvertResult,
  loadLastConvertResult,
  saveLastConvertResult,
  type StoredConvertResult,
} from "@/utils/convertHistory";
import type { ToastType } from "@/components/setting/Toast";

/** Mirrors the payloads in `src-tauri/src/convert.rs`. */
export interface ConvertSourceFile {
  path: string;
  name: string;
  format: string | null;
  supported: boolean;
}

export interface ConvertScanResult {
  files: ConvertSourceFile[];
  warnings: string[];
}

export interface ConvertFileResult {
  path: string;
  name: string;
  status: "done" | "failed" | "skipped";
  output_path: string | null;
  error: string | null;
  elapsed_ms: number;
}

export interface ConvertSummary {
  results: ConvertFileResult[];
  success: number;
  failed: number;
  skipped: number;
  cancelled: boolean;
  total: number;
  elapsed_ms: number;
}

export interface ConvertProgressEvent {
  run_id: string;
  index: number;
  total: number;
  path: string;
  name: string;
  status: "started" | "done" | "failed" | "skipped";
  output_path: string | null;
  error: string | null;
  elapsed_ms: number | null;
}

type FileStatus =
  | "pending"
  | "running"
  | "done"
  | "failed"
  | "skipped"
  | "cancelled";

interface ConvertFormatDialogProps {
  isOpen: boolean;
  onClose: () => void;
  initialInputFile?: string;
  onShowToast?: (message: string, type?: ToastType) => void;
}

/** Extensions offered in the file picker (xan's from/to formats). */
const SOURCE_EXTENSIONS = [
  "csv",
  "xlsx",
  "xls",
  "xlsb",
  "ods",
  "json",
  "jsonl",
  "ndjson",
  "toml",
  "txt",
  "npy",
  "tar",
  "md",
  "markdown",
];

function fileNameOf(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function parentDirOf(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index > 0 ? path.slice(0, index) : path;
}

function StepSection({
  index,
  title,
  extra,
  children,
}: {
  index: number;
  title: string;
  extra?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="rounded-lg border border-border/50 p-3 space-y-2.5">
      <div className="flex items-center gap-2">
        <span className="w-5 h-5 rounded-full bg-primary/10 text-primary text-[11px] font-medium flex items-center justify-center">
          {index}
        </span>
        <span className="text-[13px] font-medium text-foreground">{title}</span>
        {extra}
      </div>
      {children}
    </section>
  );
}

function StatusIcon({ status }: { status: FileStatus }) {
  if (status === "running") {
    return (
      <RefreshCw className="h-3.5 w-3.5 shrink-0 animate-spin text-primary" />
    );
  }
  if (status === "done") {
    return <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-success" />;
  }
  if (status === "failed") {
    return <AlertCircle className="h-3.5 w-3.5 shrink-0 text-danger" />;
  }
  return <MinusCircle className="h-3.5 w-3.5 shrink-0 text-muted-foreground/70" />;
}

/**
 * Unified file format conversion (design 093): pick files / folders, pick a
 * target format, press one button. Underneath every file goes through
 * `xan from` / `xan to` in the backend `convert.rs` module.
 */
export function ConvertFormatDialog({
  isOpen,
  onClose,
  initialInputFile,
  onShowToast,
}: ConvertFormatDialogProps) {
  const { t } = useLanguage();
  const { begin, end, running, startedAt } = useToolRun("convertFormat");

  const [roots, setRoots] = useState<string[]>([]);
  const [excluded, setExcluded] = useState<Set<string>>(new Set());
  const [files, setFiles] = useState<ConvertSourceFile[]>([]);
  const [scanWarnings, setScanWarnings] = useState<string[]>([]);
  const [scanning, setScanning] = useState(false);
  const [scanError, setScanError] = useState<string | null>(null);
  const [recursive, setRecursive] = useState(false);

  const [targetFormat, setTargetFormat] = useState<TargetFormat>("csv");
  const targetChosenRef = useRef(false);
  const [outDirMode, setOutDirMode] = useState<"same" | "custom">("same");
  const [outDirInput, setOutDirInput] = useState("");

  const [isRunning, setIsRunning] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [runPaths, setRunPaths] = useState<string[]>([]);
  const [statuses, setStatuses] = useState<Record<string, FileStatus>>({});
  const [resultsByPath, setResultsByPath] = useState<
    Record<string, ConvertFileResult>
  >({});
  const [progress, setProgress] = useState<{
    index: number;
    total: number;
    name: string;
  } | null>(null);
  const [summary, setSummary] = useState<ConvertSummary | null>(null);
  const [lastResult, setLastResult] = useState<StoredConvertResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const dialogRef = useRef<HTMLDivElement>(null);
  const isOpenRef = useRef(isOpen);
  isOpenRef.current = isOpen;
  const isRunningRef = useRef(isRunning);
  isRunningRef.current = isRunning;
  const runIdRef = useRef("");
  const wasOpenRef = useRef(false);

  const busy = isRunning || running;

  const describeError = useCallback(
    (cause: unknown) => {
      const message = String(cause);
      if (message.includes("xan is not installed")) return t.convertXanMissing;
      return message;
    },
    [t],
  );

  // --- open / reset ----------------------------------------------------------

  useEffect(() => {
    if (!isOpen) {
      wasOpenRef.current = false;
      return;
    }
    if (wasOpenRef.current) return;
    wasOpenRef.current = true;
    if (isRunningRef.current) return; // keep the live run intact on re-open

    const stored = loadLastConvertResult();
    setLastResult(stored);
    setSummary(null);
    setRunPaths([]);
    setStatuses({});
    setResultsByPath({});
    setProgress(null);
    setError(null);
    setScanError(null);
    setScanWarnings([]);
    setExcluded(new Set());
    setRoots(initialInputFile ? [initialInputFile] : []);
    setOutDirMode(stored?.outDirInput ? "custom" : "same");
    setOutDirInput(stored?.outDirInput ?? "");
    if (stored && isTargetFormat(stored.targetFormat)) {
      setTargetFormat(stored.targetFormat);
      targetChosenRef.current = true;
    } else {
      targetChosenRef.current = false;
    }
  }, [isOpen, initialInputFile]);

  // --- scan roots ------------------------------------------------------------

  useEffect(() => {
    if (!isOpen) return;
    if (roots.length === 0) {
      setFiles([]);
      setScanWarnings([]);
      setScanning(false);
      setScanError(null);
      return;
    }
    let cancelled = false;
    setScanning(true);
    setScanError(null);
    const timer = window.setTimeout(async () => {
      try {
        const result = await invoke<ConvertScanResult>("scan_convert_sources", {
          roots,
          recursive,
        });
        if (cancelled) return;
        setFiles(result.files ?? []);
        setScanWarnings(result.warnings ?? []);
      } catch (cause) {
        if (!cancelled) setScanError(describeError(cause));
      } finally {
        if (!cancelled) setScanning(false);
      }
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [isOpen, roots, recursive, describeError]);

  const visibleFiles = useMemo(
    () => files.filter((file) => !excluded.has(file.path)),
    [files, excluded],
  );
  const convertible = useMemo(
    () => visibleFiles.filter((file) => file.supported),
    [visibleFiles],
  );
  const unsupportedCount = visibleFiles.length - convertible.length;

  // Sensible default target until the user picks one: CSV sources → Excel,
  // anything else → CSV.
  useEffect(() => {
    if (!isOpen || targetChosenRef.current) return;
    if (convertible.length === 0) return;
    const allCsv = convertible.every((file) => file.format === "csv");
    setTargetFormat(allCsv ? "xlsx" : "csv");
  }, [isOpen, convertible]);

  // --- progress events -------------------------------------------------------

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void listen<ConvertProgressEvent>("convert-progress", (event) => {
      const payload = event.payload;
      if (!payload || payload.run_id !== runIdRef.current) return;
      setProgress({
        index: payload.index,
        total: payload.total,
        name: payload.name,
      });
      if (payload.status === "started") {
        setStatuses((prev) => ({ ...prev, [payload.path]: "running" }));
        return;
      }
      const status = payload.status;
      setStatuses((prev) => ({ ...prev, [payload.path]: status }));
      setResultsByPath((prev) => ({
        ...prev,
        [payload.path]: {
          path: payload.path,
          name: payload.name,
          status,
          output_path: payload.output_path,
          error: payload.error,
          elapsed_ms: payload.elapsed_ms ?? 0,
        },
      }));
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {
        // No event bridge (unit tests) — the summary still fills the results.
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  // --- file / folder pickers -------------------------------------------------

  const addRoots = useCallback((paths: string[]) => {
    if (paths.length === 0) return;
    setError(null);
    setRoots((prev) => {
      const next = [...prev];
      for (const path of paths) {
        if (!next.includes(path)) next.push(path);
      }
      return next;
    });
    setExcluded((prev) => {
      if (prev.size === 0) return prev;
      const next = new Set(prev);
      for (const path of paths) next.delete(path);
      return next;
    });
  }, []);

  const browseFiles = useCallback(async () => {
    const picked = await open({
      multiple: true,
      filters: [
        { name: "Data", extensions: SOURCE_EXTENSIONS },
        { name: "All", extensions: ["*"] },
      ],
    });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    addRoots(paths);
  }, [addRoots]);

  const browseFolder = useCallback(async () => {
    const dir = await open({ multiple: false, directory: true });
    if (dir) addRoots([dir]);
  }, [addRoots]);

  const browseOutputDir = useCallback(async () => {
    const dir = await open({ multiple: false, directory: true });
    if (dir) setOutDirInput(dir);
  }, []);

  const removeFile = useCallback((path: string) => {
    setError(null);
    setExcluded((prev) => {
      const next = new Set(prev);
      next.add(path);
      return next;
    });
  }, []);

  // --- run / cancel ----------------------------------------------------------

  const handleStart = useCallback(async () => {
    if (busy) return;
    const paths = convertible.map((file) => file.path);
    if (paths.length === 0) {
      setError(visibleFiles.length === 0 ? t.convertNoFiles : t.convertNoConvertible);
      return;
    }
    if (outDirMode === "custom" && outDirInput.trim() === "") {
      setError(t.convertNoOutputDir);
      return;
    }
    setError(null);
    setSummary(null);
    setResultsByPath({});
    setRunPaths(paths);
    const initial: Record<string, FileStatus> = {};
    for (const path of paths) initial[path] = "pending";
    setStatuses(initial);
    setProgress({ index: 0, total: paths.length, name: "" });

    const runId = `convert-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    runIdRef.current = runId;
    const outDir = outDirMode === "custom" ? outDirInput.trim() : "";
    begin();
    setIsRunning(true);
    setCancelling(false);

    try {
      const result = await invoke<ConvertSummary>("convert_files", {
        request: {
          files: paths,
          sourceFormat: null,
          targetFormat,
          outDir: outDir === "" ? null : outDir,
          delimiter: null,
          toOptions: {},
        },
        runId,
      });

      const nextResults: Record<string, ConvertFileResult> = {};
      const nextStatuses: Record<string, FileStatus> = {};
      for (const item of result.results ?? []) {
        nextResults[item.path] = item;
        nextStatuses[item.path] = item.status;
      }
      for (const path of paths) {
        if (!(path in nextStatuses)) nextStatuses[path] = "cancelled";
      }
      setStatuses((prev) => ({ ...prev, ...nextStatuses }));
      setResultsByPath(nextResults);
      setSummary(result);

      const stored: StoredConvertResult = {
        targetFormat,
        outDirInput: outDir,
        success: result.success,
        failed: result.failed,
        skipped: result.skipped,
        cancelled: result.cancelled,
        total: result.total,
        elapsedMs: result.elapsed_ms,
        finishedAt: new Date().toISOString(),
        outputPaths: (result.results ?? [])
          .map((item) => item.output_path)
          .filter((path): path is string => typeof path === "string"),
      };
      saveLastConvertResult(stored);
      setLastResult(stored);
      if (!isOpenRef.current) {
        onShowToast?.(
          `${t.convertComplete}: ${t.convertSuccessCount} ${result.success} · ${t.convertFailedCount} ${result.failed}`,
          result.failed > 0 ? "warning" : "success",
        );
      }
    } catch (cause) {
      const message = describeError(cause);
      setError(message);
      if (!isOpenRef.current) onShowToast?.(message, "error");
    } finally {
      end();
      setIsRunning(false);
      setCancelling(false);
    }
  }, [
    busy,
    convertible,
    visibleFiles.length,
    outDirMode,
    outDirInput,
    targetFormat,
    begin,
    end,
    t,
    describeError,
    onShowToast,
  ]);

  const handleCancel = useCallback(async () => {
    if (!isRunning || cancelling) return;
    setCancelling(true);
    try {
      await invoke("cancel_convert", { runId: runIdRef.current });
    } catch (cause) {
      setError(String(cause));
      setCancelling(false);
    }
  }, [isRunning, cancelling]);

  const handleOpenOutputDir = useCallback(async () => {
    const fromSummary = (summary?.results ?? [])
      .map((item) => item.output_path)
      .filter((path): path is string => typeof path === "string");
    const outputs = fromSummary.length > 0 ? fromSummary : lastResult?.outputPaths ?? [];
    if (outputs.length === 0) return;
    const dir = parentDirOf(outputs[0]);
    try {
      await invoke("reveal_paths", { paths: [dir] });
    } catch (cause) {
      onShowToast?.(String(cause), "error");
    }
  }, [summary, lastResult, onShowToast]);

  const handleClearRecord = useCallback(() => {
    clearLastConvertResult();
    setLastResult(null);
    setSummary(null);
    setRunPaths([]);
    setStatuses({});
    setResultsByPath({});
    setProgress(null);
  }, []);

  // --- derived display -------------------------------------------------------

  const sourceSummary = useMemo(() => {
    const counts = new Map<string, number>();
    for (const file of convertible) {
      const format = file.format ?? "?";
      counts.set(format, (counts.get(format) ?? 0) + 1);
    }
    return [...counts.entries()]
      .map(([format, count]) => `${formatLabel(format, t)} × ${count}`)
      .join(" · ");
  }, [convertible, t]);

  const targetOption = useMemo(
    () => TARGET_FORMATS.find((option) => option.id === targetFormat)!,
    [targetFormat],
  );

  const showRunList = runPaths.length > 0;
  const showResultCard =
    busy ||
    summary !== null ||
    showRunList ||
    lastResult !== null;

  const progressLabel = progress
    ? t.convertProgress
        .replace("{current}", String(Math.max(progress.index, 1)))
        .replace("{total}", String(Math.max(progress.total, 1)))
        .replace("{name}", progress.name)
    : t.convertRunning;

  const cardCounts = summary
    ? {
        success: summary.success,
        failed: summary.failed,
        skipped: summary.skipped,
        elapsedMs: summary.elapsed_ms,
        cancelled: summary.cancelled,
      }
    : lastResult
      ? {
          success: lastResult.success,
          failed: lastResult.failed,
          skipped: lastResult.skipped,
          elapsedMs: lastResult.elapsedMs,
          cancelled: lastResult.cancelled,
        }
      : null;

  const handleKeyDown = useCallback(
    (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    },
    [onClose],
  );

  useEffect(() => {
    if (!isOpen) return;
    dialogRef.current?.focus();
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, handleKeyDown]);

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      <div
        className="absolute inset-0 bg-black/20"
        onClick={onClose}
        onContextMenu={(e) => e.preventDefault()}
      />
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={t.convertFormat}
        tabIndex={-1}
        className="relative bg-card border border-border/50 rounded-lg shadow-xl w-full max-w-3xl h-[85vh] max-h-[720px] flex flex-col overflow-hidden outline-none"
        onClick={(e) => e.stopPropagation()}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="flex items-center justify-between px-4 py-3 bg-muted/20 shrink-0">
          <h3 className="text-sm font-semibold text-foreground">
            {t.convertFormat}
          </h3>
          <button
            onClick={onClose}
            aria-label={t.close}
            className="p-1 hover:bg-accent rounded transition-colors text-muted-foreground hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <ScrollArea
          type="always"
          hideHorizontalScrollbar
          blockContent
          className="flex-1 min-h-0"
        >
          <div className="p-4 space-y-3">
            {/* 1 · files */}
            <StepSection
              index={1}
              title={t.convertStepFiles}
              extra={
                <span className="ml-auto flex items-center gap-2">
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => void browseFiles()}
                    disabled={busy}
                  >
                    {t.convertAddFiles}
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => void browseFolder()}
                    disabled={busy}
                  >
                    {t.convertAddFolder}
                  </Button>
                  <label className="flex items-center gap-1.5 whitespace-nowrap pl-1 text-xs text-muted-foreground">
                    <input
                      type="checkbox"
                      checked={recursive}
                      disabled={busy}
                      onChange={(e) => setRecursive(e.target.checked)}
                      className="accent-primary"
                    />
                    {t.convertRecursive}
                  </label>
                </span>
              }
            >
              <div className="rounded-md border border-border/50 bg-background/50 min-h-[104px] max-h-[200px] overflow-y-auto">
                {visibleFiles.length === 0 ? (
                  <p className="px-3 py-8 text-center text-xs text-muted-foreground">
                    {scanning ? t.convertScanning : t.convertDropHint}
                  </p>
                ) : (
                  <ul className="divide-y divide-border/40">
                    {visibleFiles.map((file) => (
                      <li
                        key={file.path}
                        className="flex items-center gap-2 px-3 py-1.5 text-xs"
                      >
                        <span
                          className="min-w-0 flex-1 truncate text-foreground"
                          title={file.path}
                        >
                          {file.name}
                        </span>
                        <span
                          className={cn(
                            "shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium",
                            file.supported
                              ? "bg-muted text-muted-foreground"
                              : "bg-danger-soft text-danger",
                          )}
                        >
                          {file.supported && file.format
                            ? formatLabel(file.format, t)
                            : t.convertUnsupported}
                        </span>
                        <button
                          type="button"
                          aria-label={`${t.convertRemove}: ${file.name}`}
                          disabled={busy}
                          onClick={() => removeFile(file.path)}
                          className="shrink-0 flex h-5 w-5 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:opacity-40"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              <p className="text-[11px] text-muted-foreground flex flex-wrap gap-x-3 gap-y-1">
                <span>
                  {t.convertReadyCount.replace(
                    "{count}",
                    String(convertible.length),
                  )}
                </span>
                {sourceSummary && <span>{sourceSummary}</span>}
                {unsupportedCount > 0 && (
                  <span className="text-danger">
                    {t.convertUnsupportedCount.replace(
                      "{count}",
                      String(unsupportedCount),
                    )}
                  </span>
                )}
                {scanning && <span>{t.convertScanning}</span>}
              </p>
              {scanError && (
                <p className="text-[11px] text-danger break-all">{scanError}</p>
              )}
              {scanWarnings.length > 0 && (
                <p className="text-[11px] text-warning break-all">
                  {scanWarnings[0]}
                </p>
              )}
            </StepSection>

            {/* 2 · target format */}
            <StepSection index={2} title={t.convertStepTarget}>
              <div
                role="radiogroup"
                aria-label={t.convertStepTarget}
                className="grid grid-cols-5 gap-2"
              >
                {TARGET_FORMATS.map((option) => {
                  const active = option.id === targetFormat;
                  return (
                    <button
                      key={option.id}
                      type="button"
                      role="radio"
                      aria-checked={active}
                      disabled={busy}
                      onClick={() => {
                        targetChosenRef.current = true;
                        setError(null);
                        setTargetFormat(option.id);
                      }}
                      className={cn(
                        "flex flex-col items-start justify-center rounded-lg border px-2.5 py-1.5 text-left transition-colors",
                        active
                          ? "border-primary bg-primary/10"
                          : "border-border/60 bg-background/40 hover:bg-foreground/5",
                        busy && "opacity-60",
                      )}
                    >
                      <span
                        className={cn(
                          "text-xs font-medium leading-4",
                          active ? "text-primary" : "text-foreground",
                        )}
                      >
                        {t[option.labelKey]}
                      </span>
                      <span className="font-mono text-[10px] text-muted-foreground leading-4">
                        {option.ext}
                      </span>
                    </button>
                  );
                })}
              </div>
              <p className="text-[11px] text-muted-foreground">
                {t.convertFirstSheetHint}
              </p>
            </StepSection>

            {/* 3 · output */}
            <StepSection index={3} title={t.convertStepOutput}>
              <div
                role="radiogroup"
                aria-label={t.convertStepOutput}
                className="flex items-center gap-4"
              >
                <button
                  type="button"
                  role="radio"
                  aria-checked={outDirMode === "same"}
                  disabled={busy}
                  onClick={() => setOutDirMode("same")}
                  className={cn(
                    "flex items-center gap-1.5 text-xs",
                    outDirMode === "same"
                      ? "text-foreground font-medium"
                      : "text-muted-foreground",
                  )}
                >
                  <span
                    className={cn(
                      "inline-block h-3 w-3 rounded-full border",
                      outDirMode === "same"
                        ? "border-primary bg-primary shadow-[inset_0_0_0_2px_var(--card)]"
                        : "border-muted-foreground/60",
                    )}
                  />
                  {t.convertOutSameDir}
                </button>
                <button
                  type="button"
                  role="radio"
                  aria-checked={outDirMode === "custom"}
                  disabled={busy}
                  onClick={() => setOutDirMode("custom")}
                  className={cn(
                    "flex items-center gap-1.5 text-xs",
                    outDirMode === "custom"
                      ? "text-foreground font-medium"
                      : "text-muted-foreground",
                  )}
                >
                  <span
                    className={cn(
                      "inline-block h-3 w-3 rounded-full border",
                      outDirMode === "custom"
                        ? "border-primary bg-primary shadow-[inset_0_0_0_2px_var(--card)]"
                        : "border-muted-foreground/60",
                    )}
                  />
                  {t.convertOutCustomDir}
                </button>
              </div>
              {outDirMode === "custom" && (
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    value={outDirInput}
                    disabled={busy}
                    onChange={(e) => {
                      setError(null);
                      setOutDirInput(e.target.value);
                    }}
                    placeholder={t.convertOutDirPlaceholder}
                    className="flex-1 min-w-0 h-8 px-2 text-xs border rounded-md bg-background"
                  />
                  <Button
                    variant="secondary"
                    size="sm"
                    className="shrink-0"
                    disabled={busy}
                    onClick={() => void browseOutputDir()}
                  >
                    {t.open}
                  </Button>
                </div>
              )}
              <p className="text-[11px] text-muted-foreground">
                {t.convertOutOverwriteHint}
              </p>
            </StepSection>

            {/* progress / result */}
            {showResultCard && (
              <div className="rounded-lg border border-border/50 p-3 space-y-2.5">
                {busy ? (
                  <p className="flex items-center gap-2 text-xs font-medium text-foreground">
                    <RefreshCw className="h-3.5 w-3.5 animate-spin text-primary" />
                    {progressLabel}
                  </p>
                ) : cardCounts ? (
                  <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs">
                    <span className="flex items-center gap-1.5 font-medium text-foreground">
                      {cardCounts.failed > 0 || cardCounts.cancelled ? (
                        <AlertCircle
                          className={cn(
                            "h-4 w-4",
                            cardCounts.cancelled && cardCounts.failed === 0
                              ? "text-muted-foreground"
                              : "text-warning",
                          )}
                        />
                      ) : (
                        <CheckCircle2 className="h-4 w-4 text-success" />
                      )}
                      {cardCounts.cancelled
                        ? t.convertCancelled
                        : summary
                          ? t.convertComplete
                          : t.convertLastResult}
                    </span>
                    <span className="text-muted-foreground">
                      · {t.convertSuccessCount} {cardCounts.success} ·{" "}
                      {t.convertFailedCount} {cardCounts.failed} ·{" "}
                      {t.convertSkippedCount} {cardCounts.skipped}
                    </span>
                    {!summary && lastResult && (
                      <span className="text-muted-foreground">
                        · {t.finishedAt}{" "}
                        {formatDateTime(new Date(lastResult.finishedAt))}
                      </span>
                    )}
                    {formatElapsed(cardCounts.elapsedMs) !== "" && (
                      <span className="text-muted-foreground">
                        · {t.elapsed} {formatElapsed(cardCounts.elapsedMs)}
                      </span>
                    )}
                  </div>
                ) : null}

                {showRunList && (
                  <ul className="max-h-40 overflow-y-auto rounded-md border border-border/40 divide-y divide-border/40">
                    {runPaths.map((path) => {
                      const item = resultsByPath[path];
                      const status: FileStatus =
                        statuses[path] ?? item?.status ?? "pending";
                      const name = item?.name ?? fileNameOf(path);
                      return (
                        <li
                          key={path}
                          className="flex items-start gap-2 px-2.5 py-1.5 text-[11.5px]"
                        >
                          <span className="mt-0.5">
                            <StatusIcon status={status} />
                          </span>
                          <span
                            className="min-w-0 flex-1 truncate text-foreground"
                            title={path}
                          >
                            {name}
                          </span>
                          <span
                            className={cn(
                              "min-w-0 max-w-[55%] truncate text-right",
                              status === "failed"
                                ? "text-danger"
                                : "text-muted-foreground",
                            )}
                            title={
                              status === "failed"
                                ? item?.error ?? undefined
                                : item?.output_path ?? undefined
                            }
                          >
                            {status === "failed"
                              ? item?.error ?? ""
                              : status === "skipped"
                                ? t.convertSkippedSame
                                : status === "done" && item?.output_path
                                  ? `→ ${fileNameOf(item.output_path)}`
                                  : status === "cancelled"
                                    ? t.convertCancelled
                                    : ""}
                          </span>
                        </li>
                      );
                    })}
                  </ul>
                )}

                {!busy && (lastResult || summary) && (
                  <div className="flex items-center justify-end gap-2">
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => void handleOpenOutputDir()}
                      disabled={
                        !(summary?.results ?? []).some((r) => r.output_path) &&
                        (lastResult?.outputPaths.length ?? 0) === 0
                      }
                    >
                      {t.convertOpenOutputDir}
                    </Button>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={handleClearRecord}
                    >
                      {t.clearRecord}
                    </Button>
                  </div>
                )}
              </div>
            )}
          </div>
        </ScrollArea>

        {error && (
          <div className="px-4 py-2 bg-danger-soft text-danger text-xs flex items-center gap-2 shrink-0">
            <AlertCircle className="h-3.5 w-3.5 shrink-0" />
            <span className="break-all">{error}</span>
          </div>
        )}

        <div className="flex items-center justify-between gap-3 px-4 py-2.5 border-t border-border/50 bg-muted/20 shrink-0">
          <span className="min-w-0 truncate text-[11px] text-muted-foreground">
            {busy
              ? progressLabel
              : convertible.length > 0
                ? t.convertFooterReady
                    .replace("{count}", String(convertible.length))
                    .replace("{format}", t[targetOption.labelKey])
                : t.convertReadyHint}
          </span>
          <span className="flex flex-none items-center gap-3">
            <RunTimer running={busy} startedAt={startedAt} />
            {busy ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => void handleCancel()}
                disabled={cancelling}
              >
                {cancelling ? t.convertCancelling : t.cancel}
              </Button>
            ) : (
              <Button size="sm" onClick={() => void handleStart()}>
                {t.convertStart}
              </Button>
            )}
          </span>
        </div>
      </div>
    </div>
  );
}