import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { LanguageProvider } from "@/i18n";
import type { PipelineStep, PipelineTab } from "@/types/xan";
import { SimpleWorkspace } from "@/modules/simple-mode/SimpleWorkspace";
import { buildExportPath } from "@/modules/simple-mode/lib/simpleExport";

function makeStep(
  id: string,
  commandId: string,
  parameters: Record<string, unknown>,
): PipelineStep {
  return {
    id,
    command: { id: commandId, name: commandId } as any,
    parameters,
  };
}

const steps: PipelineStep[] = [
  makeStep("f1", "filter", { expression: 'col("金额") > 1000' }),
  makeStep("s1", "sort", { columns: '"金额"', reverse: true }),
];

const headers = ["城市", "订单数", "金额合计"];
const rows = [
  ["上海", "384", "1284300"],
  ["北京", "356", "1196750"],
];

describe("SimpleWorkspace (design 089)", () => {
  beforeEach(() => {
    localStorage.setItem("easy-csv-language", "zh");
  });

  it("renders the file header, plain-language steps and the input preview", () => {
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(screen.getByText("订单明细.csv")).toBeInTheDocument();
    expect(screen.getByText("金额 > 1000")).toBeInTheDocument();
    expect(screen.getByText("金额 · 降序")).toBeInTheDocument();
    expect(screen.queryByText("数据预览")).toBeNull();
    expect(screen.queryByText(/预览 16 行/)).toBeNull();
    expect(screen.getByText("上海")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "运行 / 导出" })).toBeEnabled();
    expect(screen.queryByText(/已读取/)).toBeNull();
  });

  it("shows the failing step and message in the action bar", () => {
    const failed: PipelineStep[] = [
      {
        ...makeStep("f1", "filter", { expression: 'col("金额") > 1000' }),
        error: "boom\nline two",
      },
      makeStep("s1", "sort", { columns: '"金额"', reverse: true }),
    ];

    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={failed}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(screen.getByText("01 · boom line two")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "运行 / 导出" })).toBeEnabled();
  });

  it("opens the operation menu from the footer add button", () => {
    const onAddQuick = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={onAddQuick}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: /添加步骤/ }));

    expect(document.querySelectorAll("[data-simple-op]").length).toBe(15);
    fireEvent.click(document.querySelector('[data-simple-op="search"]')!);
    expect(onAddQuick).toHaveBeenCalledWith(
      expect.objectContaining({ kind: "filter", headers }),
    );
  });

  it("opens the fill form from the add-step menu", () => {
    const onAddQuick = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={onAddQuick}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: /添加步骤/ }));
    fireEvent.click(document.querySelector('[data-simple-op="fill"]')!);

    expect(onAddQuick).toHaveBeenCalledWith(
      expect.objectContaining({ kind: "fill", headers }),
    );
  });

  it("opens the full parameter form for DuckDB", () => {
    const onOpenCommand = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={onOpenCommand}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: /添加步骤/ }));
    fireEvent.click(document.querySelector('[data-simple-op="duckdb"]')!);

    expect(onOpenCommand).toHaveBeenCalledWith({
      type: "duckdb",
      params: {},
    });
  });

  it("filters the add-step menu from the title search", () => {
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: /添加步骤/ }));

    const search = screen.getByPlaceholderText("搜索操作");
    fireEvent.change(search, { target: { value: "排序" } });

    expect(document.querySelectorAll("[data-simple-op]").length).toBe(1);
    expect(screen.getByText("命中 1")).toBeTruthy();

    fireEvent.change(search, { target: { value: "zzz" } });

    expect(document.querySelectorAll("[data-simple-op]").length).toBe(0);
    expect(screen.getByText("没有匹配的操作")).toBeTruthy();
  });

  it("opens the export dialog and reports the chosen format", () => {
    const onRunAndExport = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={onRunAndExport}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "运行 / 导出" }));
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("文件类型")).toBeInTheDocument();
    expect(within(dialog).getByText("分隔符")).toBeInTheDocument();
    // The target path is generated beside the source file, never typed.
    expect(
      within(dialog).getByText(/^订单明细_easycsv_\d{14}\.csv$/),
    ).toBeInTheDocument();
    expect(within(dialog).queryByRole("textbox")).not.toBeInTheDocument();

    fireEvent.click(
      within(dialog).getByRole("button", { name: "Excel" }),
    );
    expect(within(dialog).queryByText("分隔符")).not.toBeInTheDocument();
    expect(
      within(dialog).getByText(/^订单明细_easycsv_\d{14}\.xlsx$/),
    ).toBeInTheDocument();

    fireEvent.click(
      within(dialog).getByRole("button", { name: "运行并导出" }),
    );

    expect(onRunAndExport).toHaveBeenCalledWith(
      expect.objectContaining({ stepId: "s1", format: "xlsx", delimiter: "," }),
    );
    expect(onRunAndExport.mock.calls[0][0].path).toMatch(
      /^订单明细_easycsv_\d{14}\.xlsx$/,
    );
  });

  it("opens the export dialog with the configured defaults", () => {
    const onRunAndExport = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={onRunAndExport}
          exportDelimiter=","
          exportFormat="xlsx"
          exportDelimiterPreference=";"
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "运行 / 导出" }));
    const dialog = screen.getByRole("dialog");
    expect(
      within(dialog).getByText(/^订单明细_easycsv_\d{14}\.xlsx$/),
    ).toBeInTheDocument();
    expect(
      within(dialog).getByRole("button", { name: "Excel" }),
    ).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(
      within(dialog).getByRole("button", { name: "运行并导出" }),
    );
    expect(onRunAndExport).toHaveBeenCalledWith(
      expect.objectContaining({
        stepId: "s1",
        format: "xlsx",
        delimiter: ";",
      }),
    );
  });

  it("uses a concrete delimiter preference for CSV exports", () => {
    const onRunAndExport = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={onRunAndExport}
          exportDelimiter=","
          exportFormat="csv"
          exportDelimiterPreference=";"
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "运行 / 导出" }));
    const dialog = screen.getByRole("dialog");
    expect(
      (within(dialog).getByRole("combobox") as HTMLInputElement).value,
    ).toBe("分号 (;)");
    fireEvent.click(
      within(dialog).getByRole("button", { name: "运行并导出" }),
    );
    expect(onRunAndExport).toHaveBeenCalledWith(
      expect.objectContaining({ format: "csv", delimiter: ";" }),
    );
  });

  it("shows the exported path after a successful run", async () => {
    const onRunAndExport = vi.fn().mockResolvedValue("C:\\out.csv");
    const onOpenExportFolder = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={onRunAndExport}
          onOpenExportFolder={onOpenExportFolder}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(
      screen.queryByRole("button", { name: "打开导出文件夹" }),
    ).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "运行 / 导出" }));
    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", {
        name: "运行并导出",
      }),
    );

    expect(await screen.findByText("导出到 C:\\out.csv")).toBeInTheDocument();
    const openFolder = screen.getByRole("button", { name: "打开导出文件夹" });
    expect(openFolder).toBeEnabled();
    fireEvent.click(openFolder);
    expect(onOpenExportFolder).toHaveBeenCalledWith("C:\\out.csv");
  });

  it("shows the step count and a live timer while running", () => {
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(screen.getByText(/运行中 · 2 步/)).toBeInTheDocument();
    expect(screen.getByRole("timer")).toBeInTheDocument();
  });

  it("offers a cancel action while running", () => {
    const onCancel = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting
          onCancel={onCancel}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "取消运行" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("shows the numeric sort flag in the step row", () => {
    const numeric = [
      makeStep("s1", "sort", { select: "金额", numeric: true }),
    ];
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={numeric}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(screen.getByText("金额 · 升序 · 数字")).toBeInTheDocument();
  });

  it("edits from the row action and deletes from the row action", () => {
    const onEditStep = vi.fn();
    const onDeleteStep = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={onEditStep}
          onDeleteStep={onDeleteStep}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "编辑步骤 1" }));
    expect(onEditStep).toHaveBeenCalledWith(steps[0], expect.anything());

    fireEvent.click(screen.getAllByLabelText("删除步骤")[0]);
    expect(onDeleteStep).toHaveBeenCalledWith("f1");
  });

  it("inserts a step after the chosen row from the hover insert button", () => {
    const onAddQuick = vi.fn();
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={onAddQuick}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    fireEvent.click(screen.getAllByLabelText("在此步骤后添加")[0]);
    expect(document.querySelectorAll("[data-simple-op]").length).toBe(15);
    fireEvent.click(document.querySelector('[data-simple-op="search"]')!);

    expect(onAddQuick).toHaveBeenCalledWith(
      expect.objectContaining({
        kind: "filter",
        headers,
        insertAfterStepId: "f1",
      }),
    );
  });

  it("reorders by keyboard and drag handle on a straight chain", () => {
    const onReorderStep = vi.fn();
    const { container } = render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
          onReorderStep={onReorderStep}
        />
      </LanguageProvider>,
    );

    const firstRow = container.querySelector(
      '[data-simple-step="f1"]',
    ) as HTMLElement;
    fireEvent.keyDown(firstRow, { key: "ArrowDown", altKey: true });
    expect(onReorderStep).toHaveBeenCalledWith(0, 1);

    onReorderStep.mockClear();
    expect(screen.getAllByLabelText("拖动调整步骤顺序")).toHaveLength(2);
    const stepRows = container.querySelectorAll("[data-simple-step]");
    const first = stepRows[0] as HTMLElement;
    fireEvent.pointerDown(first, {
      button: 0,
      pointerId: 1,
      clientX: 10,
      clientY: 10,
    });
    fireEvent.pointerMove(first, {
      pointerId: 1,
      clientX: 10,
      clientY: 30,
    });
    fireEvent.pointerUp(first, {
      pointerId: 1,
      clientX: 10,
      clientY: 30,
    });
    expect(onReorderStep).toHaveBeenCalledWith(0, 1);
  });

  it("locks reorder and insert when the graph is branched", () => {
    const tab = {
      id: "t1",
      name: "订单",
      pipeline: steps,
      edges: [
        { id: "e-table-node-f1", source: "table-node", target: "f1" },
        { id: "e-f1-s1", source: "f1", target: "s1" },
        { id: "e-f1-other", source: "f1", target: "other" },
      ],
      inputFile: "C:\\订单明细.csv",
      variables: [],
    } as unknown as PipelineTab;

    render(
      <LanguageProvider>
        <SimpleWorkspace
          tab={tab}
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
          onReorderStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(screen.queryByLabelText("拖动调整步骤顺序")).toBeNull();
    expect(screen.queryByLabelText("在此步骤后添加")).toBeNull();
  });

  it("suppresses the browser context menu inside the workspace", () => {
    const { container } = render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={steps}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(fireEvent.contextMenu(container.firstChild as Element)).toBe(false);
  });

  it("shows the input preview on an empty pipeline", () => {
    render(
      <LanguageProvider>
        <SimpleWorkspace
          steps={[]}
          headers={headers}
          rows={rows}
          inputFileName="订单明细.csv"
          isExecuting={false}
          onRunAndExport={vi.fn()}
          onAddQuick={vi.fn()}
          onOpenCommand={vi.fn()}
          onEditStep={vi.fn()}
          onDeleteStep={vi.fn()}
        />
      </LanguageProvider>,
    );

    expect(screen.queryByText("数据预览")).toBeNull();
    expect(screen.getByText("还没有步骤")).toBeInTheDocument();
    expect(screen.getByText("透视")).toBeInTheDocument();
    expect(screen.queryByText("分组汇总")).toBeNull();
    expect(screen.getByText("上海")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "运行 / 导出" }),
    ).toBeDisabled();
  });
});

describe("buildExportPath", () => {
  const now = new Date(2026, 11, 9, 9, 31, 23);

  it("keeps the source folder and appends _easycsv_ plus the export time", () => {
    expect(buildExportPath("C:\\data\\test.csv", "test.csv", "csv", now)).toBe(
      "C:\\data\\test_easycsv_20261209093123.csv",
    );
    expect(buildExportPath("/data/test.csv", "test.csv", "csv", now)).toBe(
      "/data/test_easycsv_20261209093123.csv",
    );
  });

  it("uses the extension of the chosen format", () => {
    expect(
      buildExportPath("/data/test.csv", "test.csv", "xlsx", now),
    ).toBe("/data/test_easycsv_20261209093123.xlsx");
  });

  it("falls back to the current folder when the source has no path", () => {
    expect(buildExportPath(undefined, "test.csv", "csv", now)).toBe(
      "test_easycsv_20261209093123.csv",
    );
  });
});