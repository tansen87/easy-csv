import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { LanguageProvider } from "@/i18n";
import { FlowPanel } from "@/modules/pipeline/FlowPanel";
import { LineageFullscreen } from "@/modules/pipeline/panels/LineageFullscreen";

const DOTS_KEY = "easy-csv-canvas-dots";

function renderPanel() {
  return render(
    <LanguageProvider>
      <FlowPanel
        steps={[]}
        headers={[]}
        rows={[]}
        columnWidths={{}}
        onStepsChange={vi.fn()}
        onStepClick={vi.fn()}
        onStepAliasUpdate={vi.fn()}
        onStepRemove={vi.fn()}
        onQuickAction={vi.fn()}
        onTableRename={vi.fn()}
        onSave={vi.fn()}
      />
    </LanguageProvider>,
  );
}

function openCanvasMenu(container: HTMLElement) {
  const button = container.querySelector<HTMLButtonElement>(
    'button[aria-haspopup="menu"]',
  );
  expect(button).not.toBeNull();
  fireEvent.click(button!);
  return screen.getByRole("menuitemcheckbox", { name: "画布点阵" });
}

beforeEach(() => {
  window.localStorage.clear();
  window.localStorage.setItem("easy-csv-language", "zh");
});

describe("canvas background — dot grid (design 033 §13.7)", () => {
  it("renders the 22px dot grid by default", () => {
    const { container } = renderPanel();
    expect(container.firstElementChild!.classList.contains("bg-canvas-bg")).toBe(
      true,
    );
    const background = container.querySelector(".react-flow__background");
    expect(background).not.toBeNull();
    expect(background!.classList.contains("canvas-dot-grid")).toBe(true);
    // React Flow's `size` is a diameter: size 2 → radius 1px, visible in WebView2.
    expect(background!.querySelector("circle")?.getAttribute("r")).toBe("1");
    expect(window.localStorage.getItem(DOTS_KEY)).toBeNull();
  });

  it("turns the dot grid off from the canvas menu and persists it", () => {
    const { container, unmount } = renderPanel();
    const toggle = openCanvasMenu(container);
    expect(toggle).toHaveAttribute("aria-checked", "true");

    fireEvent.click(toggle);
    expect(
      screen.getByRole("menuitemcheckbox", { name: "画布点阵" }),
    ).toHaveAttribute("aria-checked", "false");
    expect(container.querySelector(".react-flow__background")).toBeNull();
    expect(window.localStorage.getItem(DOTS_KEY)).toBe("0");

    unmount();
    const again = renderPanel();
    expect(
      again.container.querySelector(".react-flow__background"),
    ).toBeNull();
  });

  it("turns the dot grid back on from a stored off state", () => {
    window.localStorage.setItem(DOTS_KEY, "0");
    const { container } = renderPanel();
    expect(container.querySelector(".react-flow__background")).toBeNull();

    const toggle = openCanvasMenu(container);
    expect(toggle).toHaveAttribute("aria-checked", "false");
    fireEvent.click(toggle);

    expect(
      screen.getByRole("menuitemcheckbox", { name: "画布点阵" }),
    ).toHaveAttribute("aria-checked", "true");
    expect(container.querySelector(".react-flow__background")).not.toBeNull();
    expect(window.localStorage.getItem(DOTS_KEY)).toBe("1");
  });

  it("uses the same desk background in the lineage fullscreen view", () => {
    const { container } = render(
      <LanguageProvider>
        <LineageFullscreen
          lineageData={[]}
          tracedColumn={null}
          onTrace={vi.fn()}
          onClose={vi.fn()}
          onSave={vi.fn()}
        />
      </LanguageProvider>,
    );
    expect(container.querySelectorAll(".bg-canvas-bg")).toHaveLength(3);
  });
});
