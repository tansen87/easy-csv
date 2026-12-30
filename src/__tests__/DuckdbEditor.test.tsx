import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, fireEvent, screen } from "@testing-library/react";

import { LanguageProvider } from "@/i18n";
import { DuckdbEditor } from "@/components/expression/DuckdbEditor";

function Harness({
  initial = "",
  columns = ["region", "amount", "status"],
  sourceTable,
  onChange,
}: {
  initial?: string;
  columns?: string[];
  sourceTable?: string;
  onChange?: (value: string) => void;
}) {
  const [value, setValue] = useState(initial);
  return (
    <LanguageProvider>
      <DuckdbEditor
        value={value}
        onChange={(next) => {
          setValue(next);
          onChange?.(next);
        }}
        columns={columns}
        sourceTable={sourceTable}
      />
    </LanguageProvider>
  );
}

function textarea(): HTMLTextAreaElement {
  return screen.getByLabelText("SQL Query") as HTMLTextAreaElement;
}

function lastChange(onChange: ReturnType<typeof vi.fn>): string {
  const calls = onChange.mock.calls;
  return calls[calls.length - 1]?.[0] as string;
}

beforeEach(() => {
  vi.clearAllMocks();
  class ResizeObserverMock {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  (globalThis as any).ResizeObserver = ResizeObserverMock;
});

describe("DuckdbEditor · core editing", () => {
  it("renders line numbers, status readout and highlighted SQL", () => {
    const { container } = render(
      <Harness initial={"SELECT 1+2\nFROM input"} />,
    );
    expect(screen.getByText("Ln 1, Col 1")).toBeTruthy();
    expect(container.querySelectorAll(".expr-keyword").length).toBeGreaterThan(0);
    expect(textarea().getAttribute("aria-label")).toBe("SQL Query");
    expect(screen.queryByText("DuckDB")).toBeNull();
    expect(container.textContent).not.toContain("UTF-8");
  });

  it("opens a template dropdown and inserts at the cursor with a separating newline", () => {
    const onChange = vi.fn();
    render(<Harness initial="SELECT 1;" onChange={onChange} />);
    const ta = textarea();
    ta.setSelectionRange(9, 9);

    fireEvent.click(screen.getByRole("button", { name: /Insert template/i }));
    fireEvent.click(screen.getByRole("menuitem", { name: /SELECT \*/ }));

    expect(lastChange(onChange)).toBe(
      "SELECT 1;\nSELECT * FROM input LIMIT 100;",
    );
  });

  it("opens the columns popover, filters and inserts a column", () => {
    const onChange = vi.fn();
    render(<Harness initial="" onChange={onChange} />);

    fireEvent.click(screen.getByRole("button", { name: /Columns/i }));
    fireEvent.change(screen.getByPlaceholderText("Search columns"), {
      target: { value: "reg" },
    });
    fireEvent.click(screen.getByRole("button", { name: /region/ }));

    expect(lastChange(onChange)).toBe("region");
  });

  it("disables the columns button when no columns are known", () => {
    render(<Harness initial="" columns={[]} />);
    const button = screen.getByRole("button", {
      name: /Columns/i,
    }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });

  it("auto-indents on Enter", () => {
    const onChange = vi.fn();
    render(<Harness initial="  SELECT" onChange={onChange} />);
    const ta = textarea();
    ta.setSelectionRange(8, 8);
    fireEvent.keyDown(ta, { key: "Enter" });

    expect(lastChange(onChange)).toBe("  SELECT\n  ");
  });

  it("toggles a line comment with Ctrl+/", () => {
    const onChange = vi.fn();
    render(<Harness initial="SELECT 1" onChange={onChange} />);
    const ta = textarea();
    ta.setSelectionRange(0, 0);
    fireEvent.keyDown(ta, { key: "/", ctrlKey: true });

    expect(lastChange(onChange)).toBe("-- SELECT 1");
  });

  it("auto-pairs parentheses", () => {
    const onChange = vi.fn();
    render(<Harness initial="" onChange={onChange} />);
    const ta = textarea();
    ta.setSelectionRange(0, 0);
    fireEvent.keyDown(ta, { key: "(" });

    expect(lastChange(onChange)).toBe("()");
  });

  it("opens the in-editor find bar with Ctrl+F", () => {
    render(<Harness initial="SELECT region FROM input" />);
    fireEvent.keyDown(textarea(), { key: "f", ctrlKey: true });

    expect(screen.getByPlaceholderText("Find in SQL")).toBeTruthy();
    expect(screen.getByPlaceholderText("Replace with")).toBeTruthy();
  });

  it("replaces all occurrences from the find bar", () => {
    const onChange = vi.fn();
    render(<Harness initial="region, region_id" onChange={onChange} />);
    fireEvent.keyDown(textarea(), { key: "f", ctrlKey: true });
    fireEvent.change(screen.getByPlaceholderText("Find in SQL"), {
      target: { value: "region" },
    });
    fireEvent.change(screen.getByPlaceholderText("Replace with"), {
      target: { value: "area" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Replace all" }));

    expect(lastChange(onChange)).toBe("area, area_id");
  });

  it("has no expand/collapse control", () => {
    render(<Harness initial="" />);
    expect(screen.queryByRole("button", { name: /Expand editor/i })).toBeNull();
    expect(screen.queryByRole("button", { name: /Collapse editor/i })).toBeNull();
  });
});

describe("DuckdbEditor · suggestions", () => {
  it("accepts a suggestion with Tab and inserts a function call with its caret inside", () => {
    const onChange = vi.fn();
    render(<Harness initial="" columns={[]} onChange={onChange} />);
    const ta = textarea();
    fireEvent.change(ta, {
      target: { value: "count", selectionStart: 5 },
    });

    expect(screen.getByRole("listbox")).toBeTruthy();
    fireEvent.keyDown(ta, { key: "Tab" });

    expect(lastChange(onChange)).toBe("count()");
  });

  it("accepts the selected suggestion with Enter", () => {
    const onChange = vi.fn();
    render(<Harness initial="" onChange={onChange} />);
    const ta = textarea();
    fireEvent.change(ta, {
      target: { value: "reg", selectionStart: 3 },
    });

    fireEvent.keyDown(ta, { key: "Enter" });
    expect(lastChange(onChange)).toBe("region");
  });

  it("offsets Shift+Enter as a literal newline even with suggestions open", () => {
    const onChange = vi.fn();
    render(<Harness initial="" onChange={onChange} />);
    const ta = textarea();
    fireEvent.change(ta, {
      target: { value: "reg", selectionStart: 3 },
    });

    fireEvent.keyDown(ta, { key: "Enter", shiftKey: true });
    expect(lastChange(onChange)).toBe("reg\n");
  });

  it("suggests only columns after a dot", () => {
    render(<Harness initial="SELECT input." />);
    const ta = textarea();
    fireEvent.change(ta, {
      target: { value: "SELECT input.r", selectionStart: 14 },
    });

    const options = screen.getAllByRole("option");
    expect(options.some((option) => option.textContent?.includes("region"))).toBe(
      true,
    );
    expect(
      options.some((option) => option.textContent?.includes("round(")),
    ).toBe(false);
  });

  it("suppresses suggestions inside comments and strings", () => {
    render(<Harness initial="" />);
    const ta = textarea();
    fireEvent.change(ta, {
      target: { value: "-- reg", selectionStart: 6 },
    });
    expect(screen.queryByRole("listbox")).toBeNull();

    fireEvent.change(ta, {
      target: { value: "SELECT 'reg'", selectionStart: 11 },
    });
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("waits for IME composition to end before opening suggestions", () => {
    render(<Harness initial="" />);
    const ta = textarea();
    fireEvent.compositionStart(ta);
    fireEvent.change(ta, {
      target: { value: "reg", selectionStart: 3 },
    });
    expect(screen.queryByRole("listbox")).toBeNull();

    fireEvent.compositionEnd(ta);
    expect(screen.getByRole("listbox")).toBeTruthy();
  });
});

describe("DuckdbEditor · precheck", () => {
  it("shows an unclosed string warning with its line", () => {
    render(<Harness initial={"SELECT *\nWHERE x = 'abc"} />);
    expect(screen.getByRole("status").textContent).toContain(
      "Line 2: unclosed string",
    );
  });

  it("shows an unclosed parenthesis warning", () => {
    render(<Harness initial={"SELECT (\n  1"} />);
    expect(screen.getByRole("status").textContent).toContain(
      "Line 1: unclosed parenthesis",
    );
  });
});