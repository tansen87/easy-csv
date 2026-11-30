import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { useRef } from "react";
import { act, render, screen, fireEvent } from "@testing-library/react";

import { LanguageProvider } from "@/i18n";

/**
 * Custom title bar (design 043).
 *
 * The bar itself is the menu row; these tests only cover the pieces that talk
 * to the window: the brand's drag region and the three caption buttons.
 */

const { win } = vi.hoisted(() => ({
  win: {
    minimize: vi.fn(async () => {}),
    toggleMaximize: vi.fn(async () => {}),
    startDragging: vi.fn(async () => {}),
    close: vi.fn(async () => {}),
    isMaximized: vi.fn(async () => false),
    onResized: vi.fn(async (_cb: () => void) => () => {}),
    onFocusChanged: vi.fn(async (_cb: (event: { payload: boolean }) => void) => () => {}),
  },
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => win,
}));

import { TitleBarBrand, WindowControls } from "@/components/titlebar/TitleBar";

function renderControls() {
  return render(
    <LanguageProvider>
      <WindowControls />
    </LanguageProvider>,
  );
}

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("easy-csv-language", "zh");
  win.minimize.mockClear();
  win.toggleMaximize.mockClear();
  win.startDragging.mockClear();
  win.close.mockClear();
  win.isMaximized.mockReset();
  win.isMaximized.mockResolvedValue(false);
  win.onResized.mockClear();
  win.onResized.mockImplementation(async () => () => {});
  win.onFocusChanged.mockClear();
  win.onFocusChanged.mockImplementation(async () => () => {});
});

afterEach(() => {
  localStorage.clear();
  delete document.body.dataset.windowActive;
});

describe("custom title bar (design 043)", () => {
  it("exposes the app name as a deep drag region", () => {
    render(
      <LanguageProvider>
        <TitleBarBrand />
      </LanguageProvider>,
    );

    const brand = screen.getByText("Easy Csv").parentElement;
    expect(brand).toHaveAttribute("data-tauri-drag-region", "deep");
  });

  it("wires the three caption buttons to the window API", () => {
    renderControls();

    fireEvent.click(screen.getByRole("button", { name: "最小化" }));
    expect(win.minimize).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "最大化" }));
    expect(win.toggleMaximize).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "关闭" }));
    expect(win.close).toHaveBeenCalledTimes(1);
  });

  it("swaps maximize for restore once the window reports it is maximized", async () => {
    let onResized: (() => void) | undefined;
    win.onResized.mockImplementation(async (cb: () => void) => {
      onResized = cb;
      return () => {};
    });
    win.isMaximized.mockResolvedValueOnce(false).mockResolvedValue(true);

    renderControls();
    expect(await screen.findByRole("button", { name: "最大化" })).toBeInTheDocument();

    await act(async () => {
      onResized?.();
    });

    expect(await screen.findByRole("button", { name: "还原" })).toBeInTheDocument();
  });

  it("dims the bar while the window is inactive", async () => {
    let onFocusChanged: ((event: { payload: boolean }) => void) | undefined;
    win.onFocusChanged.mockImplementation(
      async (cb: (event: { payload: boolean }) => void) => {
        onFocusChanged = cb;
        return () => {};
      },
    );

    const { unmount } = renderControls();

    await act(async () => {
      onFocusChanged?.({ payload: false });
    });
    expect(document.body.dataset.windowActive).toBe("false");

    unmount();
    expect(document.body.dataset.windowActive).toBeUndefined();
  });
});

/**
 * The bar's two window gestures. `usesCustomTitleBar` is decided from the user
 * agent at module load, so each case re-imports the module with a Windows UA —
 * in jsdom the default UA is not Windows and the hook would no-op.
 */
describe("window drag gestures (design 043)", () => {
  async function renderBar() {
    vi.resetModules();
    Object.defineProperty(window.navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/140.0",
    });
    const { useWindowDrag } = await import("@/components/titlebar/TitleBar");

    function Bar() {
      const ref = useRef<HTMLElement | null>(null);
      useWindowDrag(ref);
      return (
        <header ref={ref} data-testid="bar">
          <span data-testid="blank">blank</span>
          <button type="button">文件</button>
        </header>
      );
    }

    return render(<Bar />);
  }

  afterEach(() => {
    // Drop the instance-level override so the next case sees the real UA.
    delete (window.navigator as unknown as { userAgent?: string }).userAgent;
  });

  it("moves the window once the press turns into a drag", async () => {
    const { getByTestId } = await renderBar();
    const blank = getByTestId("blank");

    fireEvent.mouseDown(blank, { button: 0, clientX: 100, clientY: 12 });
    // A press alone is still a click — nothing may move yet.
    expect(win.startDragging).not.toHaveBeenCalled();

    await act(async () => {
      fireEvent.mouseMove(window, { clientX: 120, clientY: 12 });
    });
    expect(win.startDragging).toHaveBeenCalledTimes(1);

    fireEvent.mouseUp(window);
  });

  it("never asks the OS to drag a maximised window", async () => {
    // tao's drag_window() latches an internal flag that only WM_EXITSIZEMOVE
    // clears; a maximised window never enters the move loop, so one drag there
    // would silently kill every later drag until a restart.
    win.isMaximized.mockResolvedValue(true);
    const { getByTestId } = await renderBar();

    fireEvent.mouseDown(getByTestId("blank"), {
      button: 0,
      clientX: 100,
      clientY: 12,
    });
    await act(async () => {
      fireEvent.mouseMove(window, { clientX: 220, clientY: 12 });
    });
    fireEvent.mouseUp(window);

    expect(win.isMaximized).toHaveBeenCalled();
    expect(win.startDragging).not.toHaveBeenCalled();
  });

  it("maximises on the release of a second press", async () => {
    const { getByTestId } = await renderBar();
    const blank = getByTestId("blank");

    fireEvent.mouseDown(blank, { button: 0, clientX: 100, clientY: 12 });
    fireEvent.mouseUp(window);
    fireEvent.mouseDown(blank, { button: 0, clientX: 100, clientY: 12 });
    // The press alone must not toggle: it could still become a drag.
    expect(win.toggleMaximize).not.toHaveBeenCalled();
    fireEvent.mouseUp(window);

    expect(win.toggleMaximize).toHaveBeenCalledTimes(1);
    expect(win.startDragging).not.toHaveBeenCalled();
  });

  it("moves instead of maximising when a click is followed by a drag", async () => {
    const { getByTestId } = await renderBar();
    const blank = getByTestId("blank");

    // Click, then press again at the same spot and drag: the old
    // timestamp-only rule read this as a double click and maximised instead.
    fireEvent.mouseDown(blank, { button: 0, clientX: 100, clientY: 12 });
    fireEvent.mouseUp(window);
    fireEvent.mouseDown(blank, { button: 0, clientX: 100, clientY: 12 });
    await act(async () => {
      fireEvent.mouseMove(window, { clientX: 220, clientY: 12 });
    });
    fireEvent.mouseUp(window);

    expect(win.startDragging).toHaveBeenCalledTimes(1);
    expect(win.toggleMaximize).not.toHaveBeenCalled();
  });

  it("leaves buttons and menu items alone", async () => {
    const { getByRole } = await renderBar();

    fireEvent.mouseDown(getByRole("button", { name: "文件" }), {
      button: 0,
      clientX: 200,
      clientY: 12,
    });
    fireEvent.mouseMove(window, { clientX: 260, clientY: 12 });
    fireEvent.mouseUp(window);

    expect(win.startDragging).not.toHaveBeenCalled();
    expect(win.toggleMaximize).not.toHaveBeenCalled();
  });
});
