import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { LanguageProvider } from "@/i18n";
import type { PipelineStep } from "@/types/xan";
import { SimpleWorkspace } from "@/modules/simple-mode/SimpleWorkspace";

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
    expect(screen.getByText("金额 ↓")).toBeInTheDocument();
    expect(screen.getByText("数据预览")).toBeInTheDocument();
    expect(screen.getByText("上海")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "运行并导出" })).toBeEnabled();
    expect(screen.getByText(/已读取/)).toBeInTheDocument();
  });

  it("opens the 15-operation menu from the footer add button", () => {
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
    fireEvent.click(document.querySelector('[data-simple-op="filter"]')!);
    expect(onAddQuick).toHaveBeenCalledWith(
      expect.objectContaining({ kind: "filter", headers }),
    );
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

    fireEvent.click(screen.getByRole("button", { name: "运行并导出" }));
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("文件类型")).toBeInTheDocument();
    expect(within(dialog).getByText("分隔符")).toBeInTheDocument();
    const pathInput = within(dialog).getByRole("textbox", {
      name: "保存路径",
    });
    expect(pathInput).toHaveValue("订单明细_result.csv");

    fireEvent.click(
      within(dialog).getByRole("button", { name: "Excel (.xlsx)" }),
    );
    expect(within(dialog).queryByText("分隔符")).not.toBeInTheDocument();
    expect(pathInput).toHaveValue("订单明细_result.xlsx");

    fireEvent.click(
      within(dialog).getByRole("button", { name: "运行并导出" }),
    );

    expect(onRunAndExport).toHaveBeenCalledWith({
      stepId: "s1",
      format: "xlsx",
      delimiter: ",",
      path: "订单明细_result.xlsx",
    });
  });

  it("edits on row click and deletes from the row action", () => {
    const onEditStep = vi.fn();
    const onDeleteStep = vi.fn();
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
          onEditStep={onEditStep}
          onDeleteStep={onDeleteStep}
        />
      </LanguageProvider>,
    );

    fireEvent.click(container.querySelector('[data-simple-step="f1"]')!);
    expect(onEditStep).toHaveBeenCalledWith(steps[0], expect.anything());

    fireEvent.click(screen.getAllByLabelText("删除步骤")[0]);
    expect(onDeleteStep).toHaveBeenCalledWith("f1");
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

    expect(screen.getByText("数据预览")).toBeInTheDocument();
    expect(screen.getByText("还没有步骤")).toBeInTheDocument();
    expect(screen.getByText("上海")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "运行并导出" }),
    ).toBeDisabled();
  });
});