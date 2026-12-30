import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";

import { LanguageProvider } from "@/i18n";
import { ThemeProvider } from "@/components/setting/ThemeProvider";
import { DuckdbCommandDialog } from "@/modules/dialogs/command/DuckdbCommandDialog";
import type { CommandDialogState } from "@/types/dialog";
import type { XanCommand } from "@/types/xan";

function Harness({
  initial,
  onAddCommand = vi.fn(),
  onStepUpdate = vi.fn(),
}: {
  initial: CommandDialogState;
  onAddCommand?: (command: XanCommand, params?: Record<string, any>) => void;
  onStepUpdate?: (stepId: string, params: Record<string, any>) => void;
}) {
  const [dialog, setDialog] = useState<CommandDialogState | null>(initial);
  if (!dialog) return <div data-testid="closed" />;
  return (
    <DuckdbCommandDialog
      commandDialog={dialog}
      onAddCommand={onAddCommand}
      onStepUpdate={onStepUpdate}
      setCommandDialog={(next) => setDialog(next)}
      headers={["region", "amount"]}
    />
  );
}

function renderDialog(initial: CommandDialogState, props: {
  onAddCommand?: (command: XanCommand, params?: Record<string, any>) => void;
  onStepUpdate?: (stepId: string, params: Record<string, any>) => void;
} = {}) {
  return render(
    <ThemeProvider>
      <LanguageProvider>
        <Harness initial={initial} {...props} />
      </LanguageProvider>
    </ThemeProvider>,
  );
}

beforeEach(() => {
  localStorage.setItem("easy-csv-language", "zh");
  vi.clearAllMocks();
  class ResizeObserverMock {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  (globalThis as any).ResizeObserver = ResizeObserverMock;
});

describe("DuckdbCommandDialog (design 096)", () => {
  it("renders only the SQL editor and footer — no ParamSheet token/parameter chrome", () => {
    renderDialog({ type: "duckdb", params: {} });

    expect(screen.getByLabelText("SQL 查询").tagName).toBe("TEXTAREA");
    expect(screen.queryByText("SQL 查询")).toBeNull();
    expect(screen.queryByRole("button", { name: "取消" })).toBeNull();
    expect(screen.getByRole("button", { name: "添加" })).toBeDisabled();

    expect(screen.queryByText("参数")).toBeNull();
    expect(screen.queryByText("--sql")).toBeNull();
    expect(screen.queryByText("正在编辑")).toBeNull();
    expect(screen.queryByText("还能加")).toBeNull();
    expect(screen.queryByText("还差 sql")).toBeNull();
    expect(screen.queryByRole("button", { name: /移除/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /复制命令/ })).toBeNull();
  });

  it("adds a duckdb step once SQL is entered", () => {
    const onAddCommand = vi.fn();
    renderDialog({ type: "duckdb", params: {} }, { onAddCommand });

    fireEvent.change(screen.getByLabelText("SQL 查询"), {
      target: { value: "SELECT * FROM input LIMIT 10" },
    });
    const add = screen.getByRole("button", { name: "添加" });
    expect(add).toBeEnabled();
    fireEvent.click(add);

    expect(onAddCommand).toHaveBeenCalledWith(
      expect.objectContaining({ id: "duckdb", name: "duckdb" }),
      expect.objectContaining({ sql: "SELECT * FROM input LIMIT 10" }),
    );
  });

  it("updates an existing step and disables empty SQL", () => {
    const onStepUpdate = vi.fn();
    renderDialog(
      {
        type: "duckdb",
        params: { sql: "SELECT * FROM input" },
        isUpdate: true,
        stepId: "step-1",
      },
      { onStepUpdate },
    );

    fireEvent.click(screen.getByRole("button", { name: "更新" }));
    expect(onStepUpdate).toHaveBeenCalledWith(
      "step-1",
      expect.objectContaining({ sql: "SELECT * FROM input" }),
    );
  });

  });