import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { readDir, remove, writeFile } from "@tauri-apps/plugin-fs";
import {
  AlertCircle,
  CheckCircle2,
  RotateCcw,
  X,
} from "lucide-react";

import { ScrollArea } from "@/components/ui/ScrollArea";
import { Button } from "@/components/ui/Button";
import { RunTimer } from "@/components/ui/RunTimer";
import { useLanguage } from "@/i18n";
import { useToolRun } from "@/hooks/useToolRuns";
import { formatDateTime, formatElapsed } from "@/utils/format";
import {
  clearLastCatCsvResult,
  loadLastCatCsvResult,
  saveLastCatCsvResult,
  type StoredCatCsvResult,
} from "@/utils/catCsvHistory";
import type { ToastType } from "@/components/setting/Toast";

export interface CatSourceFile {
  path: string;
  name: string;
}

export interface CatScanResult {
  files: CatSourceFile[];
  warnings: string[];
}

export interface CatResult {
  output_path: string;
  file_count: number;
  elapsed_ms: number;
}

interface CatCsvDialogProps {
  isOpen: boolean;
  onClose: () => void;
  initialInputFile?: string;
  onShowToast?: (message: string, type?: ToastType) => void;
}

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

function suggestOutputPath(filePath: string): string {
  const sepIndex = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
  const dir = sepIndex > 0 ? filePath.slice(0, sepIndex) : "";
  const base = sepIndex >= 0 ? filePath.slice(sepIndex + 1) : filePath;
  const dot = base.lastIndexOf(".");
  const stem = dot > 0 ? base.slice(0, dot) : base;
  const joined = `${dir ? `${dir}/` : ""}${stem || "merged"}_cat.csv`;
  return joined;
}

const isCsvName = (name: string) => name.toLowerCase().endsWith(".csv");

/** Expand picked files / folders into a sorted CSV list (folders via readDir). */
async function scanSources(
  roots: string[],
  recursive: boolean,
): Promise<CatScanResult> {
  const files: CatSourceFile[] = [];
  const warnings: string[] = [];
  const seen = new Set<string>();

  const addFile = (path: string, name: string) => {
    const key = path.toLowerCase();
    if (seen.has(key)) return;
    seen.add(key);
    files.push({ path, name });
  };

  const scanDir = async (dir: string) => {
    let entries;
    try {
      entries = await readDir(dir);
    } catch (error) {
      warnings.push(`Cannot read directory ${dir}: ${error}`);
      return;
    }
    const sep = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
    const prefix = dir.endsWith("/") || dir.endsWith("\\") ? dir : `${dir}${sep}`;
    for (const entry of entries) {
      const name = entry.name ?? "";
      if (!name) continue;
      const fullPath = `${prefix}${name}`;
      if (entry.isDirectory) {
        if (recursive) await scanDir(fullPath);
      } else if (isCsvName(name)) {
        addFile(fullPath, name);
      }
    }
  };

  for (const raw of roots) {
    const root = raw.trim();
    if (!root) continue;
    const base = root.split(/[\\/]/).pop() || root;
    if (isCsvName(base)) {
      addFile(root, base);
      continue;
    }
    await scanDir(root);
  }

  files.sort((a, b) => a.path.toLowerCase().localeCompare(b.path.toLowerCase()));
  return { files, warnings };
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

export function CatCsvDialog({
  isOpen,
  onClose,
  initialInputFile,
  onShowToast,
}: CatCsvDialogProps) {
  const { t } = useLanguage();
  const { begin, end, running, startedAt } = useToolRun("catCsv");

  const [sources, setSources] = useState<string[]>([]);
  const [recursive, setRecursive] = useState(false);
  const [scanResult, setScanResult] = useState<CatScanResult | null>(null);
  const [scanning, setScanning] = useState(false);
  const [excluded, setExcluded] = useState<string[]>([]);
  const [outputPath, setOutputPath] = useState("");
  const [outputTouched, setOutputTouched] = useState(false);
  const [union, setUnion] = useState(true);
  const [isRunning, setIsRunning] = useState(false);
  const busy = isRunning || running;
  const [lastResult, setLastResult] = useState<StoredCatCsvResult | null>(null);
  const [isStaleResult, setIsStaleResult] = useState(false);
  const [outputExists, setOutputExists] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const isOpenRef = useRef(isOpen);
  isOpenRef.current = isOpen;

  useEffect(() => {
    if (!isOpen) return;
    const stored = loadLastCatCsvResult();
    setSources(initialInputFile ? [initialInputFile] : (stored?.sources ?? []));
    setRecursive(stored?.recursive ?? false);
    setScanResult(null);
    setExcluded(stored?.excluded ?? []);
    setOutputPath(stored?.outputPath ?? "");
    setOutputTouched(stored !== null);
    setUnion(stored?.union ?? true);
    setLastResult(stored);
    setIsStaleResult(stored !== null);
    setError(null);
  }, [isOpen, initialInputFile]);

  // Flag a stored result whose output file was moved/deleted meanwhile.
  useEffect(() => {
    if (!isOpen || !lastResult) {
      setOutputExists(null);
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const exists = await invoke<boolean>("file_exists", {
          filePath: lastResult.outputPath,
        });
        if (!cancelled) setOutputExists(exists);
      } catch {
        if (!cancelled) setOutputExists(null);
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
      if (event.key !== "Escape" || busy) return;
      onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, busy, onClose]);

  const scanKey = useMemo(
    () => JSON.stringify({ sources, recursive }),
    [sources, recursive],
  );
  const scanSeq = useRef(0);
  const scanKeyRef = useRef(scanKey);
  scanKeyRef.current = scanKey;

  useEffect(() => {
    if (!isOpen) return;
    if (sources.length === 0) {
      setScanResult(null);
      setScanning(false);
      return;
    }
    const seq = ++scanSeq.current;
    setScanning(true);
    setError(null);
    const timer = window.setTimeout(() => {
      scanSources(sources, recursive)
        .then((data) => {
          if (seq === scanSeq.current && scanKey === scanKeyRef.current) {
            setScanResult(data);
            setExcluded((prev) => prev.filter((p) => data.files.some((f) => f.path === p)));
            const first = data.files[0];
            if (first) {
              setOutputPath((current) =>
                outputTouched && current.trim() !== ""
                  ? current
                  : suggestOutputPath(first.path),
              );
            }
          }
        })
        .catch((err) => {
          if (seq === scanSeq.current) {
            setError(String(err));
            setScanResult(null);
          }
        })
        .finally(() => {
          if (seq === scanSeq.current) setScanning(false);
        });
    }, 250);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOpen, scanKey]);

  const activeFiles = useMemo(
    () => (scanResult?.files ?? []).filter((file) => !excluded.includes(file.path)),
    [scanResult, excluded],
  );

  const clearFeedback = useCallback(() => {
    setError(null);
    if (lastResult) setIsStaleResult(true);
  }, [lastResult]);

  const handleOpenPaths = useCallback(async () => {
    if (!lastResult) return;
    try {
      await invoke("reveal_paths", { paths: [lastResult.outputPath] });
    } catch (err) {
      onShowToast?.(String(err), "error");
    }
  }, [lastResult, onShowToast]);

  const handleClearRecord = useCallback(() => {
    clearLastCatCsvResult();
    setLastResult(null);
    setIsStaleResult(false);
    setOutputExists(null);
  }, []);

  const addFiles = useCallback(async () => {
    const picked = await open({
      multiple: true,
      filters: [
        { name: "CSV", extensions: ["csv"] },
        { name: "All", extensions: ["*"] },
      ],
    });
    const files = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (files.length === 0) return;
    clearFeedback();
    setSources((prev) => {
      const set = new Set(prev);
      for (const file of files) set.add(file);
      return [...set];
    });
  }, [clearFeedback]);

  const addFolder = useCallback(async () => {
    const dir = await open({ multiple: false, directory: true });
    if (!dir) return;
    clearFeedback();
    setSources((prev) => (prev.includes(dir) ? prev : [...prev, dir]));
  }, [clearFeedback]);

  const removeSource = useCallback(
    (path: string) => {
      clearFeedback();
      setSources((prev) => prev.filter((p) => p !== path));
    },
    [clearFeedback],
  );

  const toggleExclude = useCallback(
    (path: string) => {
      clearFeedback();
      setExcluded((prev) =>
        prev.includes(path) ? prev.filter((p) => p !== path) : [...prev, path],
      );
    },
    [clearFeedback],
  );

  const browseOutput = useCallback(async () => {
    const picked = await save({
      filters: [{ name: "CSV", extensions: ["csv"] }],
      defaultPath: outputPath.trim() || undefined,
    });
    if (!picked) return;
    clearFeedback();
    setOutputTouched(true);
    setOutputPath(picked);
  }, [clearFeedback, outputPath]);

  const handleRun = useCallback(async () => {
    if (busy) return;
    if (sources.length === 0) {
      setError(t.catNoSources);
      return;
    }
    if (!scanResult) {
      setError(t.catNoSources);
      return;
    }
    if (activeFiles.length === 0) {
      setError(t.catNoSources);
      return;
    }
    if (outputPath.trim() === "") {
      setError(t.catNoOutput);
      return;
    }
    clearFeedback();
    begin();
    setIsRunning(true);
    try {
      const output = outputPath.trim();
      const started = performance.now();
      const manifestPath = `${output}.paths-${Date.now()}-${Math.random()
        .toString(36)
        .slice(2, 8)}.txt`;
      const parameters = [
        { name: "rows", value: "rows", isPositional: true },
        ...(union
          ? [{ name: "union", value: "true", isPositional: false }]
          : []),
        { name: "paths", value: manifestPath, isPositional: false },
        {
          name: "source-column",
          value: "easycsv_source",
          isPositional: false,
        },
      ];
      const commands = [
        { name: "cat", parameters },
        {
          name: "map",
          parameters: [
            {
              name: "expression",
              value: "basename(easycsv_source) as easycsv_source",
              isPositional: true,
            },
            { name: "overwrite", value: "true", isPositional: false },
            { name: "output", value: output, isPositional: false },
          ],
        },
      ];
      await writeFile(
        manifestPath,
        new TextEncoder().encode(
          activeFiles.map((file) => file.path).join("\n"),
        ),
      );
      try {
        const response = await invoke<{
          success: boolean;
          error?: string;
        }>("execute_xan_pipeline", {
          commands,
          inputFile: activeFiles[0].path,
          runId: `cat-csv-${Date.now()}`,
          defaultDelimiter: ",",
        });
        if (!response.success) {
          throw new Error(response.error || "xan cat failed");
        }
      } finally {
        await remove(manifestPath).catch(() => {});
      }
      const stored: StoredCatCsvResult = {
        outputPath: output,
        fileCount: activeFiles.length,
        elapsedMs: Math.round(performance.now() - started),
        finishedAt: new Date().toISOString(),
        sources: [...sources],
        excluded: [...excluded],
        recursive,
        union,
      };
      saveLastCatCsvResult(stored);
      setLastResult(stored);
      setOutputExists(null);
      setIsStaleResult(false);
      if (!isOpenRef.current) {
        onShowToast?.(`${t.catResultDone}: ${stored.outputPath}`, "success");
      }
    } catch (err) {
      setError(String(err));
      if (!isOpenRef.current) {
        onShowToast?.(String(err), "error");
      }
    } finally {
      end();
      setIsRunning(false);
    }
  }, [
    busy,
    sources,
    excluded,
    recursive,
    scanResult,
    activeFiles,
    outputPath,
    clearFeedback,
    begin,
    end,
    union,
    t,
    onShowToast,
  ]);

  if (!isOpen) return null;

  const outputMissing = outputExists === false;
  const canOpenPaths = outputExists !== false;
  const commandPreview = `xan cat rows${union ? " -U" : ""} --paths <list> --source-column easycsv_source | xan map -O 'basename(easycsv_source) as easycsv_source' -o ${outputPath.trim() || "<output.csv>"}`;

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
        aria-label={t.catCsv}
        tabIndex={-1}
        className="relative bg-card border border-border/50 rounded-lg shadow-xl w-full max-w-3xl h-[78vh] flex flex-col overflow-hidden outline-none"
        onClick={(e) => e.stopPropagation()}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="flex items-center justify-between px-4 py-3 bg-muted/20 shrink-0">
          <div className="min-w-0">
            <h3 className="text-sm font-semibold text-foreground">{t.catCsv}</h3>
            <p className="text-[11px] text-muted-foreground mt-0.5">
              {t.catHint}
            </p>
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
            <StepSection index={1} title={t.catStepSources}>
              {scanResult ? (
                <ScrollArea
                  type="always"
                  hideHorizontalScrollbar
                  className="h-44 rounded-md border border-border/60"
                >
                  {scanResult.files.map((file) => {
                    const isExcluded = excluded.includes(file.path);
                    return (
                      <div
                        key={file.path}
                        className={`flex items-center gap-2 px-2 py-1.5 text-xs border-b border-border/40 last:border-b-0 ${
                          isExcluded ? "opacity-50" : ""
                        }`}
                      >
                        <span
                          className={`min-w-0 flex-1 truncate ${
                            isExcluded
                              ? "text-muted-foreground/50 line-through"
                              : "text-foreground/80"
                          }`}
                          title={file.path}
                        >
                          {file.path}
                        </span>
                        <button
                          type="button"
                          onClick={() => toggleExclude(file.path)}
                          aria-label={`${t.catRemoveSource}: ${file.path}`}
                          title={t.catRemoveSource}
                          className="p-0.5 shrink-0 rounded text-muted-foreground hover:bg-accent hover:text-foreground"
                        >
                          {isExcluded ? (
                            <RotateCcw className="h-3 w-3" />
                          ) : (
                            <X className="h-3 w-3" />
                          )}
                        </button>
                      </div>
                    );
                  })}
                </ScrollArea>
              ) : (
                <div className="rounded-md border border-border/60 px-2 py-1.5 min-h-9">
                  {sources.length === 0 ? (
                    <p className="px-1 py-1.5 text-[11px] text-muted-foreground">
                      {t.catNoSources}
                    </p>
                  ) : (
                    sources.map((path) => (
                      <div
                        key={path}
                        className="flex items-center gap-2 px-1 py-1.5 text-xs"
                      >
                        <span className="min-w-0 flex-1 truncate text-foreground/80" title={path}>
                          {path}
                        </span>
                        <button
                          type="button"
                          onClick={() => removeSource(path)}
                          aria-label={`${t.catRemoveSource}: ${path}`}
                          className="p-0.5 shrink-0 rounded text-muted-foreground hover:bg-accent hover:text-foreground"
                        >
                          <X className="h-3 w-3" />
                        </button>
                      </div>
                    ))
                  )}
                </div>
              )}

              <div className="flex items-center gap-2">
                <label className="flex items-center gap-1.5 text-xs text-muted-foreground">
                  <input
                    type="checkbox"
                    checked={recursive}
                    onChange={(e) => {
                      clearFeedback();
                      setRecursive(e.target.checked);
                    }}
                    className="accent-primary"
                  />
                  {t.catRecursive}
                </label>
                <Button
                  variant="secondary"
                  size="sm"
                  className="ml-auto gap-1.5"
                  onClick={() => void addFiles()}
                >
                  {t.catAddFiles}
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  className="gap-1.5"
                  onClick={() => void addFolder()}
                >
                  {t.catAddFolder}
                </Button>
              </div>

              <p
                className={`flex items-center gap-1.5 text-[11px] ${
                  scanning
                    ? "text-muted-foreground"
                    : activeFiles.length > 0
                      ? "text-success"
                      : "text-muted-foreground"
                }`}
              >
                {scanning
                  ? t.catScanning
                  : scanResult
                    ? `${activeFiles.length} ${t.catFound}`
                    : ""}
              </p>
              {scanResult?.warnings.map((warning) => (
                <p
                  key={warning}
                  className="flex items-center gap-1.5 text-[11px] text-warning"
                >
                  <AlertCircle className="h-3 w-3 shrink-0" />
                  {warning}
                </p>
              ))}
            </StepSection>

            <StepSection index={2} title={t.catStepOptions}>
              <label className="flex items-start gap-2 text-xs text-foreground">
                <input
                  type="checkbox"
                  checked={union}
                  onChange={(e) => {
                    clearFeedback();
                    setUnion(e.target.checked);
                  }}
                  className="mt-0.5 accent-primary"
                />
                <span>
                  <span className="font-medium">{t.catUnion}</span>
                  <span className="block mt-0.5 text-[11px] leading-relaxed text-muted-foreground">
                    {t.catUnionHint}
                  </span>
                </span>
              </label>
              <p className="rounded-md bg-muted/40 px-2.5 py-2 font-mono text-[11px] text-muted-foreground break-all">
                {commandPreview}
              </p>
            </StepSection>

            <StepSection index={3} title={t.catStepOutput}>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={outputPath}
                  onChange={(e) => {
                    clearFeedback();
                    setOutputTouched(true);
                    setOutputPath(e.target.value);
                  }}
                  placeholder={t.catOutputPlaceholder}
                  aria-label={t.catStepOutput}
                  className="h-8 min-w-0 flex-1 rounded-md border bg-background px-2 font-mono text-[11px]"
                />
                <Button
                  variant="secondary"
                  size="sm"
                  className="shrink-0"
                  onClick={() => void browseOutput()}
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
                      {isStaleResult ? t.catLastResult : t.catResultDone}
                    </span>
                    <span className="font-normal text-muted-foreground">
                      · {t.finishedAt}{" "}
                      {formatDateTime(new Date(lastResult.finishedAt))}
                      {formatElapsed(lastResult.elapsedMs) !== "" &&
                        ` · ${t.elapsed} ${formatElapsed(lastResult.elapsedMs)}`}
                    </span>
                  </p>
                  <div className="grid grid-cols-3 gap-2">
                    <StatCell
                      label={t.catFileCount}
                      value={String(lastResult.fileCount)}
                    />
                    <StatCell
                      label={t.catStatAlign}
                      value={lastResult.union ? "union" : "strict"}
                    />
                    <StatCell
                      label={t.catElapsed}
                      value={formatElapsed(lastResult.elapsedMs) || "—"}
                    />
                  </div>
                  {/* Plain wrapping box: one output path never needs its own
                      scrollbar. */}
                  <div className="rounded-md border border-border/50 p-2">
                    <p className="text-xs text-muted-foreground/80 break-all">
                      {lastResult.outputPath}
                    </p>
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
                  {t.catNoResult}
                </p>
              )}
            </div>
          </div>
        </ScrollArea>

        <div className="flex items-center justify-between gap-3 px-4 py-2.5 border-t border-border/50 bg-muted/20 shrink-0">
          <span className="text-[11px] text-muted-foreground">
            {activeFiles.length > 0
              ? `${activeFiles.length} ${t.catFound}${union ? " · union" : ""}`
              : t.catHint}
          </span>
          <span className="flex items-center gap-3">
            <RunTimer running={busy} startedAt={startedAt} />
            <Button
              size="sm"
              onClick={() => void handleRun()}
              disabled={busy}
              className="gap-1.5"
            >
              {busy ? t.catRunning : t.catStart}
            </Button>
          </span>
        </div>
      </div>
    </div>
  );
}