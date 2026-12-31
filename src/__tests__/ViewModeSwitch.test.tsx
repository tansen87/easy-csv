import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";

import { LanguageProvider } from "@/i18n";
import { ViewModeSwitch } from "@/components/menu/ViewModeSwitch";

function renderSwitch(
  value: "simple" | "advanced",
  onChange = vi.fn(),
  onNotify = vi.fn(),
) {
  const utils = render(
    <LanguageProvider>
      <ViewModeSwitch value={value} onChange={onChange} onNotify={onNotify} />
    </LanguageProvider>,
  );
  return { ...utils, onChange, onNotify };
}

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("easy-csv-language", "zh");
});

describe("ViewModeSwitch (brand word, two modes)", () => {
  it("renders Easy Csv and toggles to table mode with a toast", () => {
    const { onChange, onNotify } = renderSwitch("advanced");
    const button = screen.getByRole("button", { name: "Easy Csv · 流程" });

    expect(button).toHaveTextContent("Easy Csv");
    expect(button.className).toContain("text-primary");

    fireEvent.click(button);
    expect(onChange).toHaveBeenCalledWith("simple");
    expect(onNotify).toHaveBeenCalledWith("表格");
  });

  it("toggles back to flow mode from table mode and announces it", () => {
    const { onChange, onNotify } = renderSwitch("simple");
    const button = screen.getByRole("button", { name: "Easy Csv · 表格" });
    expect(button.className).toContain("text-warning");

    fireEvent.click(button);
    expect(onChange).toHaveBeenCalledWith("advanced");
    expect(onNotify).toHaveBeenCalledWith("流程");
  });
});
