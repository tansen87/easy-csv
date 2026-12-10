import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";

import { LanguageProvider } from "@/i18n";
import { ViewModeSwitch } from "@/components/menu/ViewModeSwitch";

function renderSwitch(
  value: "simple" | "advanced",
  onChange = vi.fn(),
) {
  const utils = render(
    <LanguageProvider>
      <ViewModeSwitch value={value} onChange={onChange} />
    </LanguageProvider>,
  );
  return { ...utils, onChange };
}

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("easy-csv-language", "en");
});

describe("ViewModeSwitch (design 089)", () => {
  it("marks the active workspace and switches on click", () => {
    const { onChange } = renderSwitch("advanced");

    expect(screen.getByRole("tab", { name: "Advanced" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    expect(screen.getByRole("tab", { name: "Simple" })).toHaveAttribute(
      "aria-selected",
      "false",
    );

    fireEvent.click(screen.getByRole("tab", { name: "Simple" }));
    expect(onChange).toHaveBeenCalledWith("simple");
  });

  it("moves a single thumb with the settings language-picker motion", () => {
    const { container } = renderSwitch("advanced");
    const thumb = container.querySelector(
      "span[aria-hidden='true']",
    ) as HTMLElement;

    expect(thumb.className).toContain("transition-transform");
    expect(thumb.className).toContain("duration-200");
    expect(thumb.style.transform).toMatch(/^translateX\(\d+px\)$/);
  });
});