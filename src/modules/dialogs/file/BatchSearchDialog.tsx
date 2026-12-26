import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { X, CheckCircle2, AlertCircle } from "lucide-react";

import { ScrollArea } from "@/components/ui/ScrollArea";
import { Button } from "@/components/ui/Button";
import { Select } from "@/components/ui/Select";
import { RunTimer } from "@/components/ui/RunTimer";
import { useLanguage } from "@/i18n";
import { useToolRun } from "@/hooks/useToolRuns";
import {
  useBatchFilter,
  type BatchFilterSummary,
} from "@/hooks/useBatchFilter";
import { formatDateTime, formatElapsed } from "@/utils/format";
import {
  clearLastBatchSearchResult,
  loadLastBatchSearchResult,
  saveLastBatchSearchResult,
  type StoredBatchSearchResult,
} from "@/utils/batchSearchHistory";
import type { BatchFilterConfig } from "@/types/xan";
import type { BranchProgressState, RunContext } from "@/types/execution";
import type { ToastType } from "@/components/setting/Toast";

const MAX_SAMPLE_PATHS = 5;

function splitFileName(path: string): { stem: string; ext: string } {
  const base = path.split(/[\\/]/).pop() ?? "";
  const dot = base.lastIndexOf(".");
  if (dot <= 0) return { stem: base, ext: "" };
  return { stem: base.slice(0, dot), ext: base.slice(dot) };
}

/** Numbered step card — same skeleton as SplitLinesDialog. */
function StepSection({
  index,
  title,
  children,
}: {
  index: number;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="rounded-lg border border-border/50 p-3 space-y-2.5">
      <div className="flex items-center gap-2">
        <span className="w-5 h-5 rounded-full bg-primary/10 text-primary text-[11px] font-medium flex items-center justify-center">
          {index}
        </span>
        <span className="text-[13px] font-medium text-foreground">{title}</span>
      </div>
      {children}
    </section>
  );
}

/** One cell of the result summary grid (label on top, value below). */
function StatCell({ label, value }: { label: string; value: string }) {
  return (
    <div
      role="group"
      aria-label={`${label}: ${value}`}
      className="rounded-md bg-muted/60 p-2 min-w-0"
    >
      <p className="text-[11px] text-muted-foreground truncate">{label}</p>
      <p className="text-base font-medium text-foreground truncate">{value}</p>
    </div>
  );
}

interface BatchSearchDialogProps {
  isOpen: boolean;
  onClose: () => void;
  initialInputFile?: string;
  defaultDelimiter?: string;
  onShowToast?: (message: string, type?: ToastType) => void;
}

export function BatchSearchDialog({
  isOpen,
  onClose,
  initialInputFile,
  defaultDelimiter = ",",
  onShowToast,
}: BatchSearchDialogProps) {
  const { t } = useLanguage();
  const { executeBatchFilterDirect } = useBatchFilter();
  const [inputFile, setInputFile] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [column, setColumn] = useState("");
  const [filterType, setFilterType] = useState<"text" | "number">("text");
  const [textOperator, setTextOperator] = useState("equals");
  const [numberOperator, setNumberOperator] = useState("equals");
  const [valueMode, setValueMode] = useState<"manual" | "column">("manual");
  const [manualValues, setManualValues] = useState("");
  const [extractColumn, setExtractColumn] = useState("");
  const [caseInsensitive, setCaseInsensitive] = useState(false);
  const [isRunning, setIsRunning] = useState(false);
  const { begin, end, running, startedAt } = useToolRun("batchSearch");
  const busy = isRunning || running;
  const [progress, setProgress] = useState<BranchProgressState | null>(null);
  const [lastResult, setLastResult] =
    useState<StoredBatchSearchResult | null>(null);
  const [isStaleResult, setIsStaleResult] = useState(false);
  const [outputDirExists, setOutputDirExists] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const isOpenRef = useRef(isOpen);
  isOpenRef.current = isOpen;

  const clearFeedback = useCallback(() => {
    setError(null);
    setIsStaleResult(true);
  }, []);

  useEffect(() => {
    if (!isOpen) return;
    const stored = loadLastBatchSearchResult();
    setInputFile(initialInputFile || stored?.inputFile || "");
    setOutputDir(stored?.outDirInput ?? "");
    setColumn(stored?.column ?? "");
    setFilterType(stored?.filterType ?? "text");
    setTextOperator(stored?.textOperator ?? "equals");
    setNumberOperator(stored?.numberOperator ?? "equals");
    setValueMode(stored?.valueMode ?? "manual");
    setManualValues(stored?.manualValues ?? "");
    setExtractColumn(stored?.extractColumn ?? "");
    setCaseInsensitive(stored?.caseInsensitive ?? false);
    setLastResult(stored);
    setIsStaleResult(stored !== null);
    setProgress(null);
    setError(null);
  }, [isOpen, initialInputFile]);

  // Flag a stored result whose output directory was moved/deleted meanwhile.
  useEffect(() => {
    if (!isOpen || !lastResult) {
      setOutputDirExists(null);
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const exists = await invoke<boolean>("file_exists", {
          filePath: lastResult.outputDir,
        });
        if (!cancelled) setOutputDirExists(exists);
      } catch {
        if (!cancelled) setOutputDirExists(null);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [isOpen, lastResult]);

  useEffect(() => {
    if (!isOpen) return;
    dialogRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, onClose]);

  const browseInput = useCallback(async () => {
    const file = await open({
      multiple: false,
      filters: [
        { name: "CSV", extensions: ["csv", "tsv", "txt"] },
        { name: "All", extensions: ["*"] },
      ],
    });
    if (file) {
      clearFeedback();
      setInputFile(file);
    }
  }, [clearFeedback]);

  const browseOutputDir = useCallback(async () => {
    const dir = await open({ multiple: false, directory: true });
    if (dir) {
      clearFeedback();
      setOutputDir(dir);
    }
  }, [clearFeedback]);

  const handleOpenPaths = useCallback(async () => {
    if (!lastResult) return;
    try {
      await invoke("reveal_paths", { paths: [lastResult.outputDir] });
    } catch (err) {
      onShowToast?.(String(err), "error");
    }
  }, [lastResult, onShowToast]);

  const handleClearRecord = useCallback(() => {
    clearLastBatchSearchResult();
    setLastResult(null);
    setIsStaleResult(false);
    setOutputDirExists(null);
  }, []);

  const exampleName = useMemo(() => {
    const path = inputFile.trim();
    const { stem } = splitFileName(path || "data.csv");
    return `${stem || "data"}_<value>.csv`;
  }, [inputFile]);

  const handleRun = useCallback(async () => {
    if (busy) return;
    const file = inputFile.trim();
    if (!file) {
      setError(t.batchSearchSelectFile);
      return;
    }
    const columnName = column.trim();
    if (!columnName) {
      setError(t.batchSearchNoColumn);
      return;
    }
    if (valueMode === "manual") {
      const values = manualValues
        .split("\n")
        .map((value) => value.trim())
        .filter(Boolean);
      if (values.length === 0) {
        setError(t.batchSearchNoValues);
        return;
      }
    }
    clearFeedback();
    begin();
    setIsRunning(true);
    setProgress(null);
    const started = performance.now();
    try {
      const config: BatchFilterConfig = {
        column: columnName,
        filterType,
        textOperator: filterType === "text" ? (textOperator as any) : undefined,
        numberOperator:
          filterType === "number" ? (numberOperator as any) : undefined,
        valueMode,
        manualValues,
        extractColumn: extractColumn.trim(),
        caseInsensitive,
        outputDir: outputDir.trim(),
      };
      const ctx: RunContext = {
        runId: `tool-batch-search-${Date.now()}-${Math.random()
          .toString(36)
          .slice(2, 8)}`,
        tabId: "tool-batch-search",
        inputFile: file,
        delimiter: defaultDelimiter || ",",
        isCancelled: () => false,
        onProgress: (value) => setProgress(value),
        onBranchState: () => {},
        onStepState: () => {},
        log: () => {},
      };
      const summary: BatchFilterSummary = await executeBatchFilterDirect(
        ctx,
        config,
        file,
      );
      if (summary.valueCount === 0) {
        setError(t.batchSearchNoValues);
        return;
      }
      const elapsedMs = Math.round(performance.now() - started);
      if (summary.outputPaths.length === 0) {
        setError(
          summary.failed > 0
            ? `${t.batchSearchAllFailed} · ${t.batchSearchResultFailed} ${summary.failed}`
            : t.batchSearchNoValues,
        );
        return;
      }
      const stored: StoredBatchSearchResult = {
        inputFile: file,
        outDirInput: outputDir.trim(),
        outputDir: summary.outputDir,
        baseName: summary.baseName,
        samplePaths: summary.outputPaths.slice(0, MAX_SAMPLE_PATHS),
        fileCount: summary.outputPaths.length,
        valueCount: summary.valueCount,
        failed: summary.failed,
        elapsedMs,
        finishedAt: new Date().toISOString(),
        column: columnName,
        filterType,
        textOperator,
        numberOperator,
        valueMode,
        manualValues,
        extractColumn: extractColumn.trim(),
        caseInsensitive,
      };
      saveLastBatchSearchResult(stored);
      setLastResult(stored);
      setOutputDirExists(null);
      setIsStaleResult(false);
      if (!isOpenRef.current) {
        onShowToast?.(`${t.batchSearchComplete}: ${stored.outputDir}`, "success");
      }
    } catch (err) {
      setError(String(err));
      if (!isOpenRef.current) {
        onShowToast?.(String(err), "error");
      }
    } finally {
      end();
      setIsRunning(false);
      setProgress(null);
    }
  }, [
    busy,
    inputFile,
    column,
    filterType,
    textOperator,
    numberOperator,
    valueMode,
    manualValues,
    extractColumn,
    caseInsensitive,
    outputDir,
    defaultDelimiter,
    executeBatchFilterDirect,
    clearFeedback,
    begin,
    end,
    t,
    onShowToast,
  ]);

  if (!isOpen) return null;

  const outputMissing = outputDirExists === false;
  const canOpenPaths = outputDirExists !== false;
  const operatorOptions =
    filterType === "number"
      ? [
          { label: "==", value: "equals" },
          { label: "!=", value: "not_equals" },
          { label: ">", value: "greater_than" },
          { label: ">=", value: "greater_or_equal" },
          { label: "<", value: "less_than" },
          { label: "<=", value: "less_or_equal" },
        ]
      : [
          { label: t.opEquals, value: "equals" },
          { label: t.opNotEquals, value: "not_equals" },
          { label: t.opStartsWith, value: "starts_with" },
          { label: t.opNotStartsWith, value: "not_starts_with" },
          { label: t.opEndsWith, value: "ends_with" },
          { label: t.opNotEndsWith, value: "not_ends_with" },
          { label: t.opContains, value: "contains" },
          { label: t.opNotContains, value: "not_contains" },
          { label: t.opRegex, value: "regex" },
          { label: t.opIsNull, value: "is_null" },
          { label: t.opIsNotNull, value: "is_not_null" },
        ];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      <div
        className="absolute inset-0 bg-black/20"
        onClick={() => {
          if (!busy) onClose();
        }}
        onContextMenu={(e) => e.preventDefault()}
      />
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={t.batchFilter}
        tabIndex={-1}
        className="relative bg-card border border-border/50 rounded-lg shadow-xl w-full max-w-4xl h-[85vh] flex flex-col overflow-hidden outline-none"
        onClick={(e) => e.stopPropagation()}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="flex items-center justify-between px-4 py-3 bg-muted/20 shrink-0">
          <div className="flex items-center gap-2">
            <h3 className="text-sm font-semibold text-foreground">
              {t.batchFilter}
            </h3>
          </div>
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
            {/* Output example */}
            <div className="rounded-md bg-muted/40 p-2.5 space-y-1 text-[11px] text-muted-foreground">
              <p className="font-medium text-foreground">
                {t.batchSearchExampleTitle}
              </p>
              <p>{t.batchSearchHint}</p>
              <p className="font-mono text-foreground/80 break-all">
                {exampleName}
              </p>
              <p>{t.batchSearchExampleNote}</p>
            </div>

            <StepSection index={1} title={t.batchSearchStepFile}>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={inputFile}
                  onChange={(e) => {
                    clearFeedback();
                    setInputFile(e.target.value);
                  }}
                  placeholder={t.inputFile}
                  className="flex-1 min-w-0 h-8 px-2 text-xs border rounded-md bg-background"
                />
                <Button
                  variant="secondary"
                  size="sm"
                  className="shrink-0"
                  onClick={() => void browseInput()}
                >
                  {t.open}
                </Button>
              </div>
            </StepSection>

            <StepSection index={2} title={t.batchSearchStepFilter}>
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    {t.filterColumn}
                  </label>
                  <input
                    type="text"
                    value={column}
                    onChange={(e) => {
                      clearFeedback();
                      setColumn(e.target.value);
                    }}
                    placeholder={t.filterColumnToFilterOn}
                    className="w-full h-8 px-2 text-xs border rounded-md bg-background"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    {t.filterType}
                  </label>
                  <Select
                    value={filterType}
                    onChange={(value) => {
                      clearFeedback();
                      setFilterType(value as "text" | "number");
                    }}
                    options={[
                      { label: t.text, value: "text" },
                      { label: t.number, value: "number" },
                    ]}
                    placeholder={t.selectType}
                    ariaLabel={t.filterType}
                  />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    {t.filterOperator}
                  </label>
                  <Select
                    value={filterType === "number" ? numberOperator : textOperator}
                    onChange={(value) => {
                      clearFeedback();
                      if (filterType === "number") setNumberOperator(value);
                      else setTextOperator(value);
                    }}
                    options={operatorOptions}
                    placeholder={t.selectOperator}
                    ariaLabel={t.filterOperator}
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    {t.valueSource}
                  </label>
                  <Select
                    value={valueMode}
                    onChange={(value) => {
                      clearFeedback();
                      setValueMode(value as "manual" | "column");
                    }}
                    options={[
                      { label: t.manualInput, value: "manual" },
                      { label: t.fromColumn, value: "column" },
                    ]}
                    placeholder={t.selectSource}
                    ariaLabel={t.valueSource}
                  />
                </div>
              </div>
              {valueMode === "manual" ? (
                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    {t.valuesOnePerLine}
                  </label>
                  <textarea
                    value={manualValues}
                    onChange={(e) => {
                      clearFeedback();
                      setManualValues(e.target.value);
                    }}
                    placeholder={"value1\nvalue2\nvalue3"}
                    className="w-full h-24 resize-none rounded-md border bg-background px-2 py-1.5 font-mono text-xs focus:outline-none focus:ring-2 focus:ring-ring"
                  />
                </div>
              ) : (
                <div className="space-y-1">
                  <label className="text-xs font-medium text-muted-foreground">
                    {t.extractColumn}
                  </label>
                  <input
                    type="text"
                    value={extractColumn}
                    onChange={(e) => {
                      clearFeedback();
                      setExtractColumn(e.target.value);
                    }}
                    placeholder={t.extractColumnPlaceholder}
                    className="w-full h-8 px-2 text-xs border rounded-md bg-background"
                  />
                </div>
              )}
              <label className="flex items-center gap-1.5 text-xs text-muted-foreground">
                <input
                  type="checkbox"
                  checked={caseInsensitive}
                  onChange={(e) => {
                    clearFeedback();
                    setCaseInsensitive(e.target.checked);
                  }}
                  className="accent-primary"
                />
                {t.ignoreCase}
              </label>
            </StepSection>

            <StepSection index={3} title={t.batchSearchStepOutput}>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={outputDir}
                  onChange={(e) => {
                    clearFeedback();
                    setOutputDir(e.target.value);
                  }}
                  placeholder={t.outputPathLeaveEmpty}
                  className="flex-1 min-w-0 h-8 px-2 text-xs border rounded-md bg-background"
                />
                <Button
                  variant="secondary"
                  size="sm"
                  className="shrink-0"
                  onClick={() => void browseOutputDir()}
                >
                  {t.open}
                </Button>
              </div>
            </StepSection>

            {error && (
              <p className="flex items-center gap-1.5 text-xs text-danger">
                <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                {error}
              </p>
            )}

            {/* Result card */}
            <div className="rounded-lg border border-border/50 p-3">
              {lastResult ? (
                <div className="space-y-3">
                  <p className="flex flex-wrap items-center gap-2 text-xs font-medium text-success">
                    <span className="flex items-center gap-2">
                      <CheckCircle2 className="h-4 w-4" />
                      {isStaleResult
                        ? t.batchSearchLastResult
                        : t.batchSearchComplete}
                    </span>
                    <span className="font-normal text-muted-foreground">
                      · {t.finishedAt}{" "}
                      {formatDateTime(new Date(lastResult.finishedAt))}
                      {formatElapsed(lastResult.elapsedMs) !== "" &&
                        ` · ${t.elapsed} ${formatElapsed(lastResult.elapsedMs)}`}
                    </span>
                  </p>
                  <div className="grid grid-cols-4 gap-2">
                    <StatCell
                      label={t.batchSearchResultFileCount}
                      value={String(lastResult.fileCount)}
                    />
                    <StatCell
                      label={t.batchSearchResultValueCount}
                      value={String(lastResult.valueCount)}
                    />
                    <StatCell
                      label={t.batchSearchResultFailed}
                      value={String(lastResult.failed)}
                    />
                    <StatCell
                      label={t.elapsed}
                      value={formatElapsed(lastResult.elapsedMs) || "—"}
                    />
                  </div>
                  <div className="rounded-md border border-border/50 p-2 space-y-1">
                    <p className="text-xs text-muted-foreground/80 break-all">
                      {lastResult.outputDir}
                    </p>
                    {lastResult.samplePaths.map((path) => (
                      <p
                        key={path}
                        className="text-xs text-muted-foreground/60 break-all"
                      >
                        {path}
                      </p>
                    ))}
                    {lastResult.fileCount > lastResult.samplePaths.length && (
                      <p className="text-xs text-muted-foreground/50">
                        +{lastResult.fileCount - lastResult.samplePaths.length}
                      </p>
                    )}
                  </div>
                  {outputMissing && (
                    <p className="flex items-center gap-2 text-xs text-warning">
                      <AlertCircle className="h-3.5 w-3.5" />
                      {t.lastResultNoOutput}
                    </p>
                  )}
                  <div className="flex items-center justify-end gap-2">
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => void handleOpenPaths()}
                      disabled={!canOpenPaths}
                      title={canOpenPaths ? undefined : t.lastResultNoOutput}
                    >
                      {t.openPath}
                    </Button>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={handleClearRecord}
                    >
                      {t.clearRecord}
                    </Button>
                  </div>
                </div>
              ) : (
                <p className="text-xs text-muted-foreground leading-relaxed">
                  {t.batchSearchNoResult}
                </p>
              )}
            </div>
          </div>
        </ScrollArea>

        <div className="flex items-center justify-between gap-3 px-4 py-2.5 border-t border-border/50 bg-muted/20 shrink-0">
          <span className="min-w-0 truncate text-[11px] text-muted-foreground">
            {progress
              ? `${progress.current}/${progress.total} ${progress.name}`
              : column.trim()
                ? `${t.filterColumn} ${column.trim()}`
                : t.batchSearchHint}
          </span>
          <span className="flex shrink-0 items-center gap-3">
            <RunTimer running={busy} startedAt={startedAt} />
            <Button size="sm" onClick={() => void handleRun()} disabled={busy}>
              {busy ? t.batchSearchRunning : t.batchSearchStart}
            </Button>
          </span>
        </div>
      </div>
    </div>
  );
}