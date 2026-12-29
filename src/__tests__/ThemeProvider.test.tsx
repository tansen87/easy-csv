import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, act } from "@testing-library/react";

import {
  ACCENTS,
  ThemeProvider,
  useTheme,
} from "@/components/setting/ThemeProvider";

/**
 * The two-axis theme contract (design 034 §2.1): `class` is the appearance,
 * `data-accent` is the accent, and neither is stored under the other's key.
 */

function Probe() {
  const {
    theme,
    setTheme,
    accent,
    setAccent,
    resolvedTheme,
    effectiveHue,
    setAccentHue,
    surfaceTint,
    setSurfaceTint,
    canvasTone,
    setCanvasTone,
  } = useTheme();
  return (
    <div>
      <span data-testid="theme">{theme}</span>
      <span data-testid="accent">{accent}</span>
      <span data-testid="resolved">{resolvedTheme}</span>
      <span data-testid="hue">{effectiveHue}</span>
      <span data-testid="tint">{String(surfaceTint)}</span>
      <span data-testid="canvas-tone">{canvasTone}</span>
      <button onClick={() => setTheme("dark")}>dark</button>
      <button onClick={() => setAccentHue(312)}>custom-hue</button>
      <button onClick={() => setAccentHue(null)}>clear-hue</button>
      <button onClick={() => setSurfaceTint(!surfaceTint)}>toggle-tint</button>
      <button onClick={() => setCanvasTone("cool")}>canvas-cool</button>
      {ACCENTS.map((preset) => (
        <button key={preset} onClick={() => setAccent(preset)}>
          {preset}
        </button>
      ))}
    </div>
  );
}

beforeEach(() => {
  window.localStorage.clear();
  document.documentElement.className = "";
  delete document.documentElement.dataset.accent;
  delete document.documentElement.dataset.surfaceTint;
  delete document.documentElement.dataset.canvasTone;
  document.documentElement.style.removeProperty("--acc-h");
});

describe("ThemeProvider — appearance + accent (design 034)", () => {
  it("defaults to system appearance and the ink accent", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(screen.getByTestId("theme").textContent).toBe("system");
    expect(screen.getByTestId("accent").textContent).toBe("ink");
    expect(document.documentElement.dataset.accent).toBe("ink");
  });

  it("persists the accent and writes it to `data-accent`", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    act(() => {
      screen.getByText("teal").click();
    });

    expect(window.localStorage.getItem("easy-csv-accent")).toBe("teal");
    expect(document.documentElement.dataset.accent).toBe("teal");
  });

  it("accepts every registered preset, including olive and indigo", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    for (const preset of ACCENTS) {
      act(() => {
        screen.getByRole("button", { name: preset }).click();
      });
      expect(window.localStorage.getItem("easy-csv-accent")).toBe(preset);
      expect(document.documentElement.dataset.accent).toBe(preset);
    }
  });

  it("falls back to ink when the stored accent is not a preset", () => {
    window.localStorage.setItem("easy-csv-accent", "magenta");

    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(screen.getByTestId("accent").textContent).toBe("ink");
    expect(document.documentElement.dataset.accent).toBe("ink");
  });

  it("applies the light/dark class and colorScheme", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    act(() => {
      screen.getByText("dark").click();
    });

    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(document.documentElement.classList.contains("light")).toBe(false);
    expect(document.documentElement.style.colorScheme).toBe("dark");
    expect(screen.getByTestId("resolved").textContent).toBe("dark");
  });

  it("persists a custom hue, applies it inline and clears it on preset change", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    act(() => {
      screen.getByText("custom-hue").click();
    });

    expect(window.localStorage.getItem("easy-csv-accent-hue")).toBe("312");
    expect(document.documentElement.style.getPropertyValue("--acc-h")).toBe(
      "312",
    );
    expect(screen.getByTestId("hue").textContent).toBe("312");

    act(() => {
      screen.getByText("teal").click();
    });

    expect(window.localStorage.getItem("easy-csv-accent-hue")).toBeNull();
    expect(document.documentElement.style.getPropertyValue("--acc-h")).toBe("");
    expect(screen.getByTestId("hue").textContent).toBe("200");
  });

  it("toggles the surface tint on the document root and persists it", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(document.documentElement.dataset.surfaceTint).toBe("off");

    act(() => {
      screen.getByText("toggle-tint").click();
    });

    expect(window.localStorage.getItem("easy-csv-surface-tint")).toBe("1");
    expect(document.documentElement.dataset.surfaceTint).toBe("on");
    expect(screen.getByTestId("tint").textContent).toBe("true");
  });

  it("persists the canvas tone and writes it to the document root", () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );

    expect(document.documentElement.dataset.canvasTone).toBe("paper");

    act(() => {
      screen.getByText("canvas-cool").click();
    });

    expect(window.localStorage.getItem("easy-csv-canvas-tone")).toBe("cool");
    expect(document.documentElement.dataset.canvasTone).toBe("cool");
    expect(screen.getByTestId("canvas-tone").textContent).toBe("cool");
  });

  it("follows live system appearance changes while in system mode", () => {
    let onChange: ((event: MediaQueryListEvent) => void) | null = null;
    vi.spyOn(window, "matchMedia").mockReturnValue({
      matches: false,
      media: "(prefers-color-scheme: dark)",
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: (_: string, cb: (event: MediaQueryListEvent) => void) => {
        onChange = cb;
      },
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    } as unknown as MediaQueryList);

    render(
      <ThemeProvider defaultTheme="system">
        <Probe />
      </ThemeProvider>,
    );

    expect(document.documentElement.classList.contains("light")).toBe(true);

    act(() => {
      onChange?.({ matches: true } as unknown as MediaQueryListEvent);
    });

    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(screen.getByTestId("resolved").textContent).toBe("dark");
  });
});
