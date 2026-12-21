import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { LanguageProvider } from "@/i18n";
import {
  ConvertFormatDialog,
  type ConvertFileResult,
  type ConvertScanResult,
  type ConvertSourceFile,
  type ConvertSummary,
} from "@/modules/dialogs/file/ConvertFormatDialog";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { enDialog } from "@/i18n/translations/en/dialog";
import {
  CONVERT_HISTORY_KEY,
  loadLastConvertResult,
} from "@/utils/convertHistory";

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const mockInvoke = vi.mocked(invoke);
const mockOpen = vi.mocked(open);
const mockListen = vi.mocked(listen);

const t = (key: keyof typeof enDialog) => enDialog[key] as string;

function file(
  path: string,
  name: string,
  format: string | null,
  supported: boolean,
): ConvertSourceFile {
  return { path, name, format, supported };
}

/** Backend stub: scan returns `files`, convert marks every file as done. */
function mockBackend(
  options: {
    files?: ConvertSourceFile[];
    convertError?: string;
    scanError?: string;
  } = {},
) {
  const files = options.files ?? [];
  mockInvoke.mockImplementation((async (cmd: string, args?: any) => {
    switch (cmd) {
      case "scan_convert_sources": {
        if (options.scanError) throw new Error(options.scanError);
        const result: ConvertScanResult = { files, warnings: [] };
        return result;
      }
      case "convert_files": {
        if (options.convertError) throw options.convertError;
        const request = args.request;
        const paths: string[] = request.files;
        const results: ConvertFileResult[] = paths.map((path) => {
          const name = path.split(/[\\/]/).pop() ?? path;
          const ext = request.targetFormat === "latex" ? "tex" : request.targetFormat;
          const output = path.replace(/\.[^./\\]+$/, `.${ext}`);
          return {
            path,
            name,
            status: "done",
            output_path: output,
            error: null,
            elapsed_ms: 12,
          };
        });
        return {
          results,
          success: results.length,
          failed: 0,
          skipped: 0,
          cancelled: false,
          total: paths.length,
          elapsed_ms: 25,
        } satisfies ConvertSummary;
      }
      case "cancel_convert":
      case "reveal_paths":
        return undefined;
      default:
        return undefined;
    }
  }) as unknown as typeof invoke);
}

function renderDialog(
  props: Partial<React.ComponentProps<typeof ConvertFormatDialog>> = {},
) {
  return render(
    <LanguageProvider>
      <ConvertFormatDialog isOpen onClose={vi.fn()} {...props} />
    </LanguageProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  window.localStorage.clear();
  mockOpen.mockResolvedValue(null);
  mockBackend();
});

describe("ConvertFormatDialog (design 093)", () => {
  it("converts the initial CSV to Excel by default and records the last result", async () => {
    mockBackend({
      files: [file("/tmp/data.csv", "data.csv", "csv", true)],
    });
    renderDialog({ initialInputFile: "/tmp/data.csv" });

    expect(await screen.findByText("data.csv")).toBeInTheDocument();
    // Smart default: CSV source → Excel target. The default is applied by an
    // effect after the scan lands, so wait for it instead of asserting on the
    // very first render with files (matters on slower CI runners).
    await waitFor(() => {
      expect(screen.getByRole("radio", { name: /Excel/ })).toHaveAttribute(
        "aria-checked",
        "true",
      );
      expect(
        screen.getByText("Convert 1 file(s) → Excel"),
      ).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("convert_files", {
        request: {
          files: ["/tmp/data.csv"],
          sourceFormat: null,
          targetFormat: "xlsx",
          outDir: null,
          delimiter: null,
          toOptions: {},
        },
        runId: expect.any(String),
      });
    });

    expect(await screen.findByText("Conversion complete")).toBeInTheDocument();
    expect(
      screen.getByText(/Succeeded 1 · Failed 0 · Skipped 0/),
    ).toBeInTheDocument();
    expect(screen.getByText("→ data.xlsx")).toBeInTheDocument();
    expect(loadLastConvertResult()).toMatchObject({
      targetFormat: "xlsx",
      success: 1,
      outDirInput: "",
      outputPaths: ["/tmp/data.xlsx"],
    });
  });

  it("defaults non-CSV sources to CSV and honours a target chip click", async () => {
    mockBackend({
      files: [file("/tmp/report.xlsx", "report.xlsx", "xlsx", true)],
    });
    renderDialog({ initialInputFile: "/tmp/report.xlsx" });

    expect(await screen.findByText("report.xlsx")).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByRole("radio", { name: /^CSV/ })).toHaveAttribute(
        "aria-checked",
        "true",
      );
    });

    fireEvent.click(screen.getByRole("radio", { name: /JSON Lines/ }));
    expect(
      screen.getByRole("radio", { name: /JSON Lines/ }),
    ).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Convert 1 file(s) → JSON Lines")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith(
        "convert_files",
        expect.objectContaining({
          request: expect.objectContaining({ targetFormat: "jsonl" }),
        }),
      );
    });
  });

  it("marks unsupported files, excludes them and lets the user remove rows", async () => {
    mockBackend({
      files: [
        file("/tmp/a.xlsx", "a.xlsx", "xlsx", true),
        file("/tmp/pic.png", "pic.png", null, false),
        file("/tmp/b.csv", "b.csv", "csv", true),
      ],
    });
    renderDialog({ initialInputFile: "/tmp" });

    expect(await screen.findByText("a.xlsx")).toBeInTheDocument();
    expect(screen.getByText("Unsupported")).toBeInTheDocument();
    expect(screen.getByText("2 convertible file(s) selected")).toBeInTheDocument();
    expect(screen.getByText("1 unsupported")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Remove: b.csv" }));
    await waitFor(() => expect(screen.queryByText("b.csv")).toBeNull());
    expect(screen.getByText("1 convertible file(s) selected")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith(
        "convert_files",
        expect.objectContaining({
          request: expect.objectContaining({
            files: ["/tmp/a.xlsx"],
            targetFormat: "csv",
          }),
        }),
      );
    });
  });

  it("refuses to start when only unsupported files are selected", async () => {
    mockBackend({
      files: [file("/tmp/pic.png", "pic.png", null, false)],
    });
    renderDialog({ initialInputFile: "/tmp/pic.png" });

    expect(await screen.findByText("pic.png")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));

    expect(
      await screen.findByText("None of the selected files can be converted"),
    ).toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "convert_files",
      expect.anything(),
    );
  });

  it("adds files through the picker and rescans when subfolders are enabled", async () => {
    mockBackend({
      files: [file("/tmp/a.xlsx", "a.xlsx", "xlsx", true)],
    });
    mockOpen.mockResolvedValueOnce(["/tmp/a.xlsx"]);
    renderDialog();

    fireEvent.click(screen.getByRole("button", { name: "Add files" }));
    expect(await screen.findByText("a.xlsx")).toBeInTheDocument();
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("scan_convert_sources", {
        roots: ["/tmp/a.xlsx"],
        recursive: false,
      });
    });

    mockInvoke.mockClear();
    fireEvent.click(screen.getByRole("checkbox"));
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("scan_convert_sources", {
        roots: ["/tmp/a.xlsx"],
        recursive: true,
      });
    });
  });

  it("passes a chosen output folder to the backend", async () => {
    mockBackend({
      files: [file("/tmp/a.xlsx", "a.xlsx", "xlsx", true)],
    });
    renderDialog({ initialInputFile: "/tmp/a.xlsx" });
    expect(await screen.findByText("a.xlsx")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("radio", { name: "Choose a folder" }));
    fireEvent.change(screen.getByPlaceholderText("Output folder"), {
      target: { value: "/tmp/out" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith(
        "convert_files",
        expect.objectContaining({
          request: expect.objectContaining({ outDir: "/tmp/out" }),
        }),
      );
    });
  });

  it("cancels a running batch through cancel_convert", async () => {
    const files = [
      file("/tmp/a.xlsx", "a.xlsx", "xlsx", true),
      file("/tmp/b.xlsx", "b.xlsx", "xlsx", true),
    ];
    let resolveRun!: (value: ConvertSummary) => void;
    mockInvoke.mockImplementation((async (cmd: string) => {
      if (cmd === "scan_convert_sources") {
        return { files, warnings: [] } satisfies ConvertScanResult;
      }
      if (cmd === "convert_files") {
        return new Promise<ConvertSummary>((resolve) => {
          resolveRun = resolve;
        });
      }
      return undefined;
    }) as unknown as typeof invoke);
    renderDialog({ initialInputFile: "/tmp" });
    expect(await screen.findByText("a.xlsx")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));
    const cancelButton = await screen.findByRole("button", { name: "Cancel" });
    fireEvent.click(cancelButton);

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("cancel_convert", {
        runId: expect.any(String),
      });
    });
    const convertCall = mockInvoke.mock.calls.find(
      ([cmd]) => cmd === "convert_files",
    )![1] as { runId: string };
    expect(mockInvoke).toHaveBeenCalledWith("cancel_convert", {
      runId: convertCall.runId,
    });
    expect(
      await screen.findByRole("button", { name: "Cancelling..." }),
    ).toBeDisabled();

    await act(async () => {
      resolveRun({
        results: [],
        success: 0,
        failed: 0,
        skipped: 0,
        cancelled: true,
        total: 2,
        elapsed_ms: 30,
      });
    });

    expect(
      await screen.findByRole("button", { name: "Start conversion" }),
    ).toBeInTheDocument();
    expect(screen.getAllByText("Cancelled").length).toBeGreaterThan(1);
  });

  it("shows backend conversion errors in the banner", async () => {
    mockBackend({
      files: [file("/tmp/a.xlsx", "a.xlsx", "xlsx", true)],
      convertError: "xan is not installed. Open the plugins tab to install it, then try again.",
    });
    renderDialog({ initialInputFile: "/tmp/a.xlsx" });
    expect(await screen.findByText("a.xlsx")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start conversion" }));

    expect(
      await screen.findByText(t("convertXanMissing")),
    ).toBeInTheDocument();
  });

  it("shows the stored last conversion and can clear it", async () => {
    window.localStorage.setItem(
      CONVERT_HISTORY_KEY,
      JSON.stringify({
        targetFormat: "json",
        outDirInput: "",
        success: 3,
        failed: 1,
        skipped: 0,
        cancelled: false,
        total: 4,
        elapsedMs: 800,
        finishedAt: "2026-12-20T08:00:00.000Z",
        outputPaths: ["/data/a.json"],
      }),
    );
    renderDialog();

    expect(await screen.findByText("Last conversion")).toBeInTheDocument();
    expect(screen.getByText(/Succeeded 3 · Failed 1 · Skipped 0/)).toBeInTheDocument();
    expect(
      screen.getByRole("radio", { name: /^JSON\s*\.json$/ }),
    ).toHaveAttribute("aria-checked", "true");

    fireEvent.click(screen.getByRole("button", { name: "Clear record" }));
    expect(window.localStorage.getItem(CONVERT_HISTORY_KEY)).toBeNull();
    expect(screen.queryByText("Last conversion")).toBeNull();
  });

  it("subscribes to convert-progress events on mount", () => {
    renderDialog();
    expect(mockListen).toHaveBeenCalledWith(
      "convert-progress",
      expect.any(Function),
    );
  });
});