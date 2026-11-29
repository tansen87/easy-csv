import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { Select } from "@/components/ui/Select";

const OPTIONS = [
  { label: "Comma (,)", value: "," },
  { label: "Semicolon (;)", value: ";" },
  { label: "Tab (\\t)", value: "\t" },
];

function renderSelect(onChange = vi.fn()) {
  return render(
    <Select value="," onChange={onChange} options={OPTIONS} ariaLabel="列分隔符" />,
  );
}

describe("Select", () => {
  it("opens on the first input click and closes on the second", () => {
    renderSelect();
    const input = screen.getByRole("combobox", { name: "列分隔符" });

    expect(screen.queryByRole("listbox")).toBeNull();
    fireEvent.mouseDown(input);
    fireEvent.click(input);
    expect(screen.getByRole("listbox")).toBeInTheDocument();

    fireEvent.mouseDown(input);
    fireEvent.click(input);
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("does not open on focus alone, but keyboard navigation still opens", () => {
    renderSelect();
    const input = screen.getByRole("combobox", { name: "列分隔符" });

    fireEvent.focus(input);
    expect(screen.queryByRole("listbox")).toBeNull();

    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(screen.getByRole("listbox")).toBeInTheDocument();
  });

  it("clears the search when the input click closes the list", () => {
    renderSelect();
    const input = screen.getByRole("combobox", { name: "列分隔符" });
    fireEvent.click(input);
    fireEvent.change(input, { target: { value: "Semi" } });
    expect(screen.getAllByRole("option")).toHaveLength(1);

    fireEvent.click(input);
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(input).toHaveValue("Comma (,)");
  });

  it("still selects an option and closes the list", () => {
    const onChange = vi.fn();
    renderSelect(onChange);
    fireEvent.click(screen.getByRole("combobox", { name: "列分隔符" }));

    fireEvent.click(screen.getByRole("option", { name: "Semicolon (;)" }));
    expect(onChange).toHaveBeenCalledWith(";");
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("uses the theme color for the hovered option and the chevron", () => {
    const { container } = renderSelect();
    fireEvent.click(screen.getByRole("combobox", { name: "列分隔符" }));

    const option = screen.getByRole("option", { name: "Semicolon (;)" });
    fireEvent.mouseEnter(option);
    expect(option.className).toContain("bg-brand-soft");
    expect(option.className).toContain("text-brand");

    const chevron = container.querySelector("button[aria-hidden='true']")!;
    expect(chevron.className).toContain("hover:bg-brand-soft");
    const icon = chevron.querySelector("svg")!;
    expect(icon.getAttribute("class")).toContain("group-hover:text-brand");
  });
});
