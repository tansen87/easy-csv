import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { readFile, remove, writeFile } from "@tauri-apps/plugin-fs";
import { save } from "@tauri-apps/plugin-dialog";

import { useSaveIntermediate } from "@/hooks/execution/useSaveIntermediate";
import type { PipelineTab, XanCommand } from "@/types/xan";

const command = {
  id: "sort",
  name: "sort",
  description: "",
  parameters: [
    {
      name: "select",
      type: "string",
      description: "",
      required: false,
      isPositional: false,
    },
  ],
} as XanCommand;

const tab = {
  id: "t1",
  name: "orders",
  pipeline: [{ id: "s1", command, parameters: { select: "name" } }],
  edges: [],
  inputFile: "C:\\in.csv",
  variables: [],
} as unknown as PipelineTab;

function setup() {
  const showToast = vi.fn();
  const { result } = renderHook(() =>
    useSaveIntermediate({
      getCurrentTab: () => tab,
      resolveRunDelimiter: () => ",",
      showToast,
    }),
  );
  return { result, showToast };
}

describe("useSaveIntermediate export options", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(save).mockResolvedValue("C:\\out.csv");
    vi.mocked(readFile).mockResolvedValue(new Uint8Array([1, 2, 3]));
    vi.mocked(invoke).mockImplementation((async (name: string) => {
      if (name === "execute_xan_pipeline") {
        return { success: true, output: "name;age\ntom;20\n" };
      }
      if (name === "csv_to_xlsx") {
        return { output_path: "C:\\out.easycsv.xlsx" };
      }
      return null;
    }) as never);
  });

  it("runs a CSV export with the chosen delimiter", async () => {
    const { result, showToast } = setup();

    let returned: string | null = null;
    await act(async () => {
      returned = await result.current.handleSaveIntermediateAsInput("s1", {
        format: "csv",
        delimiter: ";",
        path: "C:\\out.csv",
      });
    });
    expect(returned).toBe("C:\\out.csv");

    const executeCall = vi
      .mocked(invoke)
      .mock.calls.find(([name]) => name === "execute_xan_pipeline");
    const args = executeCall?.[1] as {
      commands: { name: string; parameters: { name: string; value: string }[] }[];
    };
    const fmt = args.commands.find((item) => item.name === "fmt");
    expect(fmt?.parameters).toEqual([
      { name: "out-delimiter", value: ";", isPositional: false },
    ]);
    expect(vi.mocked(writeFile).mock.calls[0][0]).toBe("C:\\out.csv");
    expect(save).not.toHaveBeenCalled();
    expect(showToast).toHaveBeenCalledWith(
      expect.stringContaining("C:\\out.csv"),
      "success",
    );
  });

  it("reports the failing step ids from a failed run", async () => {
    vi.mocked(invoke).mockImplementation((async (name: string) => {
      if (name === "execute_xan_pipeline") {
        return {
          success: false,
          error: "boom",
          step_errors: { s1: "bad value" },
        };
      }
      return null;
    }) as never);
    const onStepErrors = vi.fn();
    const { result } = setup();

    await act(async () => {
      await result.current.handleSaveIntermediateAsInput("s1", {
        path: "C:\\out.csv",
        onStepErrors,
      });
    });

    expect(onStepErrors).toHaveBeenCalledWith({ s1: "bad value" });
  });

  it("attributes an unattributed failure to the requested step", async () => {
    vi.mocked(invoke).mockImplementation((async (name: string) => {
      if (name === "execute_xan_pipeline") {
        return { success: false, error: "boom", step_errors: {} };
      }
      return null;
    }) as never);
    const onStepErrors = vi.fn();
    const { result } = setup();

    await act(async () => {
      await result.current.handleSaveIntermediateAsInput("s1", {
        path: "C:\\out.csv",
        onStepErrors,
      });
    });

    expect(onStepErrors).toHaveBeenCalledWith({ s1: "boom" });
  });

  it("converts a temporary CSV when xlsx is chosen", async () => {
    vi.mocked(save).mockResolvedValue("C:\\out.xlsx");
    const { result } = setup();

    await act(async () => {
      await result.current.handleSaveIntermediateAsInput("s1", {
        format: "xlsx",
        delimiter: "\t",
        path: "C:\\out.xlsx",
      });
    });

    const convertCall = vi
      .mocked(invoke)
      .mock.calls.find(([name]) => name === "csv_to_xlsx");
    expect(convertCall?.[1]).toMatchObject({
      delimiter: "\t",
      quoting: true,
    });
    expect(save).not.toHaveBeenCalled();
    const tempCsv = (convertCall?.[1] as { path: string }).path;
    expect(tempCsv).toMatch(/\.easycsv-.*\.csv$/);
    expect(vi.mocked(writeFile)).toHaveBeenCalledWith(
      "C:\\out.xlsx",
      new Uint8Array([1, 2, 3]),
    );
    expect(vi.mocked(remove)).toHaveBeenCalledWith(tempCsv);
    expect(vi.mocked(remove)).toHaveBeenCalledWith("C:\\out.easycsv.xlsx");
  });

  it("stops quietly when the run is cancelled", async () => {
    vi.mocked(invoke).mockImplementation((async (name: string) => {
      if (name === "execute_xan_pipeline") {
        return { success: false, cancelled: true, error: "" };
      }
      return null;
    }) as never);
    const onStepErrors = vi.fn();
    const { result, showToast } = setup();

    let returned: string | null = "sentinel";
    await act(async () => {
      returned = await result.current.handleSaveIntermediateAsInput("s1", {
        path: "C:\\out.csv",
        onStepErrors,
      });
    });

    expect(returned).toBeNull();
    expect(onStepErrors).not.toHaveBeenCalled();
    expect(showToast).not.toHaveBeenCalled();
    expect(writeFile).not.toHaveBeenCalled();
  });

  it("cancels the in-flight export by its run id", async () => {
    let resolveRun: ((value: unknown) => void) | null = null;
    vi.mocked(invoke).mockImplementation(((name: string) => {
      if (name === "execute_xan_pipeline") {
        return new Promise((resolve) => {
          resolveRun = resolve;
        });
      }
      return Promise.resolve(null);
    }) as never);
    const { result } = setup();

    let pending: Promise<string | null> | null = null;
    await act(async () => {
      pending = result.current.handleSaveIntermediateAsInput("s1", {
        path: "C:\\out.csv",
      });
      await Promise.resolve();
    });
    const runCall = vi
      .mocked(invoke)
      .mock.calls.find(([name]) => name === "execute_xan_pipeline");
    const runId = (runCall?.[1] as { runId: string }).runId;

    await act(async () => {
      await result.current.cancelSaveIntermediate();
    });
    expect(invoke).toHaveBeenCalledWith("cancel_pipeline", { runId });

    await act(async () => {
      resolveRun?.({ success: false, cancelled: true, error: "" });
      await pending;
    });
  });
});