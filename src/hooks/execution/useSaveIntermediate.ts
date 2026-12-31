import { useCallback, useRef } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { readFile, remove, writeFile } from "@tauri-apps/plugin-fs";
import { invoke } from "@tauri-apps/api/core";
import type { PipelineTab } from "@/types/xan";
import { buildPrefixToStep } from "@/hooks/execution/buildPrefixToStep";
import { serializeStepParams } from "@/hooks/execution/serializeStepParams";
import { resolveStepPlaceholders } from "@/utils/params";
import { rememberStepExport } from "@/utils/stepExportMemory";

export type SaveIntermediateFormat = "csv" | "xlsx";

export interface SaveIntermediateOptions {
  format?: SaveIntermediateFormat;
  delimiter?: string;
  path?: string;
  /**
   * Called with the failing step ids when the run fails, so the simple
   * workspace can show `01 · message` in its action bar. When the backend
   * cannot attribute the error to a step, the request's last step is used.
   */
  onStepErrors?: (errors: Record<string, string>) => void;
  /**
   * Override the pipeline input for this run (design 097): the table editor
   * saves its edited grid to a working copy and runs steps against that file
   * without touching the tab's source path.
   */
  inputFile?: string;
}

interface UseSaveIntermediateProps {
  getCurrentTab: () => PipelineTab | undefined;
  resolveRunDelimiter: () => string;
  showToast: (
    message: string,
    type?: "info" | "success" | "warning" | "error",
  ) => void;
}

function extensionPath(path: string, extension: string): string {
  const trimmed = path.trim();
  if (trimmed.toLowerCase().endsWith(`.${extension}`)) return trimmed;
  if (/\.(csv|xlsx)$/i.test(trimmed)) {
    return trimmed.replace(/\.(csv|xlsx)$/i, `.${extension}`);
  }
  return `${trimmed}.${extension}`;
}

/** Unique CSV beside the chosen xlsx; the converter writes a sibling xlsx. */
function tempCsvFor(targetPath: string): string {
  const dot = targetPath.lastIndexOf(".");
  const base = dot > 0 ? targetPath.slice(0, dot) : targetPath;
  return `${base}.easycsv-${Date.now()}-${Math.random()
    .toString(36)
    .slice(2, 7)}.csv`;
}

/**
 * Save the intermediate result of a step (input → target step, inclusive)
 * as a full CSV file. Runs the prefix sub-chain WITHOUT the output-size cap
 * so large results are written completely, then prompts for a save path.
 */
export function useSaveIntermediate({
  getCurrentTab,
  resolveRunDelimiter,
  showToast,
}: UseSaveIntermediateProps) {
  const activeRunIdRef = useRef<string | null>(null);

  const cancelSaveIntermediate = useCallback(async () => {
    const runId = activeRunIdRef.current;
    if (!runId) return;
    try {
      await invoke("cancel_pipeline", { runId });
    } catch {
      // Cancellation is best-effort; the run will finish or fail on its own.
    }
  }, []);

  const handleSaveIntermediateAsInput = useCallback(
    async (
      stepId: string,
      options?: SaveIntermediateOptions,
    ): Promise<string | null> => {
      const currentTab = getCurrentTab();
      if (!currentTab) return null;
      const currentPipeline = currentTab.pipeline;
      if (currentPipeline.length === 0) {
        showToast("No pipeline to save", "warning");
        return null;
      }
      const inputFile = options?.inputFile || currentTab.inputFile || "";
      if (!inputFile) {
        showToast("Open an input file first", "warning");
        return null;
      }

      const target = currentPipeline.find((s) => s.id === stepId);
      if (!target) {
        showToast("Step not found", "error");
        return null;
      }

      const edges = currentTab.edges || [];
      const prefix = buildPrefixToStep(currentPipeline, edges, stepId);
      const executablePrefix = prefix.filter((s) => s.command.id !== "output");
      if (executablePrefix.length === 0) {
        showToast("No executable steps up to this step", "warning");
        return null;
      }

      // Resolve {{var}} placeholders with declared defaults.
      const values: Record<string, string> = {};
      for (const v of currentTab.variables || []) {
        values[v.name] = v.defaultValue ?? "";
      }
      const resolvedSteps = resolveStepPlaceholders(executablePrefix, values);

      const commands: {
        name: string;
        id: string;
        parameters: { name: string; value: string; isPositional?: boolean }[];
      }[] = resolvedSteps.map((step) => {
        let params = serializeStepParams(step);
        if (step.command.name === "run") {
          const mode = step.parameters.mode || "pipeline";
          params = params.filter((param) => {
            if (mode === "script" && param.name === "pipeline") return false;
            if (mode === "pipeline" && param.name === "file") return false;
            return true;
          });
        }
        return {
          name: step.command.name,
          id: step.id,
          parameters: params,
        };
      });

      const format = options?.format ?? "csv";
      const delimiter = options?.delimiter ?? resolveRunDelimiter() ?? ",";
      // Re-format the final table once so the file uses the delimiter the user
      // picked. Existing advanced saves omit options and keep their previous
      // byte-for-byte behaviour.
      if (options) {
        commands.push({
          name: "fmt",
          id: "simple-export-fmt",
          parameters:
            delimiter === "\t"
              ? [{ name: "tabs", value: "true", isPositional: false }]
              : [
                  {
                    name: "out-delimiter",
                    value: delimiter,
                    isPositional: false,
                  },
                ],
        });
      }

      const runId = `save-intermediate-${Date.now()}-${Math.random()
        .toString(36)
        .slice(2, 7)}`;
      activeRunIdRef.current = runId;
      try {
        // No maxOutputBytes: the intermediate must be written in full.
        const result = await invoke<any>("execute_xan_pipeline", {
          commands,
          inputFile,
          runId,
          defaultDelimiter: resolveRunDelimiter(),
        });
        if (result.cancelled) {
          // The user pressed cancel: leave the workspace quiet, no error toast.
          return null;
        }
        if (!result.success) {
          const stepErrors = result.step_errors as
            | Record<string, string>
            | undefined;
          const attributed =
            stepErrors &&
            executablePrefix.some((step) => stepErrors[step.id]);
          options?.onStepErrors?.(
            attributed
              ? stepErrors
              : { [target.id]: result.error || "execution error" },
          );
          showToast(`Failed: ${result.error || "execution error"}`, "error");
          return null;
        }
        const output = (result.output as string) || "";
        if (!output.trim()) {
          showToast("No output produced by these steps", "warning");
          return null;
        }

        const stepName = target.alias || target.command.name;
        const extension = format === "xlsx" ? "xlsx" : "csv";
        let targetPath: string;
        const typedPath = options?.path?.trim();
        if (typedPath) {
          // Simple mode: write the path the user typed, no system save dialog.
          targetPath = extensionPath(typedPath, extension);
        } else {
          const filePath = await save({
            filters:
              format === "xlsx"
                ? [{ name: "Excel", extensions: ["xlsx"] }]
                : [{ name: "CSV", extensions: ["csv"] }],
            defaultPath: `${currentTab.name}_${stepName}.${extension}`,
          });
          if (!filePath) return null;
          targetPath = extensionPath(filePath, extension);
        }
        const encoder = new TextEncoder();
        if (format === "csv") {
          await writeFile(targetPath, encoder.encode(output));
          // Feeds "run from the next step": that step's default input
          // becomes this file (design 078).
          rememberStepExport(currentTab.id, stepId, targetPath);
        } else {
          const tempCsv = tempCsvFor(targetPath);
          const tempXlsx = tempCsv.replace(/\.csv$/i, ".xlsx");
          let generatedXlsx = tempXlsx;
          try {
            await writeFile(tempCsv, encoder.encode(output));
            const converted = await invoke<{ output_path: string }>(
              "csv_to_xlsx",
              {
                path: tempCsv,
                multi: false,
                skiprows: 0,
                quoting: true,
                flexible: false,
                delimiter,
                outDir: null,
              },
            );
            generatedXlsx = converted.output_path || tempXlsx;
            const bytes = await readFile(generatedXlsx);
            await writeFile(targetPath, bytes);
          } finally {
            try {
              await remove(tempCsv);
            } catch {
              // Temp cleanup is best-effort.
            }
            try {
              await remove(generatedXlsx);
            } catch {
              // Temp cleanup is best-effort.
            }
          }
        }
        showToast(`Exported to: ${targetPath}`, "success");
        return targetPath;
      } catch (error) {
        showToast(`Failed to export: ${error}`, "error");
        return null;
      } finally {
        if (activeRunIdRef.current === runId) activeRunIdRef.current = null;
      }
    },
    [getCurrentTab, showToast, resolveRunDelimiter],
  );

  return { handleSaveIntermediateAsInput, cancelSaveIntermediate };
}
