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

describe("ViewModeSwitch (design 089)", () => {
  it("renders Easy Csv and toggles to simple with a toast", () => {
    const { onChange, onNotify } = renderSwitch("advanced");
    const button = screen.getByRole("button", {
      name: "Easy Csv · 高级",
    });

    expect(button).toHaveTextContent("Easy Csv");
    expect(button.className).toContain("text-primary");

    fireEvent.click(button);
    expect(onChange).toHaveBeenCalledWith("simple");
    expect(onNotify).toHaveBeenCalledWith("简易");
  });

  it("toggles back to advanced from simple mode and announces it", () => {
    const { onChange, onNotify } = renderSwitch("simple");
    const button = screen.getByRole("button", {
      name: "Easy Csv · 简易",
    });
    expect(button.className).toContain("text-warning");

    fireEvent.click(button);
    expect(onChange).toHaveBeenCalledWith("advanced");
    expect(onNotify).toHaveBeenCalledWith("高级");
  });
});