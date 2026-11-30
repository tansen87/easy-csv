import { useEffect, useState, type RefObject } from "react";
import {
  getCurrentWindow,
  type Window as TauriWindow,
} from "@tauri-apps/api/window";

import { usesCustomTitleBar } from "@/lib/platform";
import { useLanguage } from "@/i18n";

/**
 * Custom window chrome.
 *
 * The menu row doubles as the title bar, so the app name sits before 文件 and
 * the caption buttons sit after the settings icon. Moving the window and the
 * double-click maximise gesture are driven by {@link useWindowDrag}; the
 * `data-tauri-drag-region` attributes stay as a declaration of intent (and for
 * the tests), not as the mechanism.
 */

const strokeProps = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1,
  shapeRendering: "crispEdges",
} as const;

function IconMinimize() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" {...strokeProps}>
      <path d="M0 5.5h10" />
    </svg>
  );
}

function IconMaximize() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" {...strokeProps}>
      <rect x="0.5" y="0.5" width="9" height="9" />
    </svg>
  );
}

function IconRestore() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" {...strokeProps}>
      <path d="M2.5 2.5V0.5h7v7h-2" />
      <rect x="0.5" y="2.5" width="7" height="7" />
    </svg>
  );
}

function IconClose() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" {...strokeProps}>
      <path d="M0.5 0.5l9 9M9.5 0.5l-9 9" />
    </svg>
  );
}

/** The window API throws outside Tauri (tests, plain browser preview). */
function withWindow(action: (win: TauriWindow) => Promise<unknown>) {
  try {
    void action(getCurrentWindow()).catch((error: unknown) => {
      // A denied capability shows up here and nowhere else — the ACL rejects
      // the IPC silently otherwise, which looks like a dead button.
      console.warn("[titlebar]", error);
    });
  } catch {
    /* not running inside the Tauri webview */
  }
}

const INTERACTIVE_SELECTOR = [
  "button",
  "a",
  "input",
  "select",
  "textarea",
  "label",
  "summary",
  '[role="button"]',
  '[role="menuitem"]',
  '[role="tab"]',
  '[role="switch"]',
  '[role="checkbox"]',
  '[role="radio"]',
  '[role="option"]',
  '[contenteditable="true"]',
  '[tabindex]:not([tabindex="-1"])',
  // The command field in the middle of the bar is a control, not chrome: a
  // press there focuses the field instead of moving the window.
  "[data-command-anchor]",
].join(", ");

/** Pointer travel (CSS px) before a press becomes a window move. */
const DRAG_THRESHOLD = 3;
/** Two presses closer than this (ms / px) read as a double click. */
const DOUBLE_CLICK_MS = 450;
const DOUBLE_CLICK_SLOP = 6;

/**
 * Window move + double-click-to-maximise for the custom Windows chrome.
 *
 * Tauri's built-in `data-tauri-drag-region` script only listens for
 * `mousedown` and keys the maximise toggle off `detail === 2` — which never
 * arrives, once a press has put the window into a system drag loop. So this
 * hook owns both gestures, on the bar's capture phase:
 *
 * - press → arm; the window only starts moving after {@link DRAG_THRESHOLD}
 *   of travel, so a plain click stays a click and cannot be mistaken for a
 *   drag;
 * - a second press within {@link DOUBLE_CLICK_MS} / {@link DOUBLE_CLICK_SLOP}
 *   arms a maximise that fires on **release** unless the pointer travelled.
 *   Deciding on release is what keeps "click, then press and drag" a move:
 *   the press alone cannot tell a double click from the start of a drag.
 *
 * Only one drag implementation may exist: `stopPropagation()` on the press
 * keeps Tauri's script from starting a second `start_dragging`, which would
 * leave the window chasing the cursor after the button is up.
 *
 * `preventDefault()` on the press keeps the browser from starting a text
 * selection or pulling focus out of the page — the same thing the native
 * caption does.
 */
export function useWindowDrag(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const bar = ref.current;
    // Native chrome on macOS/Linux keeps its own title bar behaviour.
    if (!bar || !usesCustomTitleBar) return;

    let armed = false;
    /** Second press of a double click: maximise on release unless it moves. */
    let pendingToggle = false;
    /** Whether the button is still down (a drag may not start after release). */
    let pressedInBar = false;
    let pressAt = 0;
    let pressX = 0;
    let pressY = 0;

    const onDown = (event: globalThis.MouseEvent) => {
      if (event.button !== 0) return;
      const target = event.target as HTMLElement | null;
      if (!target || !bar.contains(target)) return;
      // Buttons, menu items and fields own their clicks.
      if (target.closest(INTERACTIVE_SELECTOR)) return;

      event.preventDefault();
      event.stopPropagation();
      pressedInBar = true;

      const now = performance.now();
      const doubled =
        now - pressAt < DOUBLE_CLICK_MS &&
        Math.abs(event.clientX - pressX) <= DOUBLE_CLICK_SLOP &&
        Math.abs(event.clientY - pressY) <= DOUBLE_CLICK_SLOP;

      pressAt = now;
      pressX = event.clientX;
      pressY = event.clientY;

      // The press still arms a drag in both cases: "click, then press and
      // drag" is a move, not a maximise. Only a release without travel
      // resolves the double click.
      armed = true;
      pendingToggle = doubled;
    };

    const onMove = (event: globalThis.MouseEvent) => {
      if (!armed) return;
      if (
        Math.abs(event.clientX - pressX) < DRAG_THRESHOLD &&
        Math.abs(event.clientY - pressY) < DRAG_THRESHOLD
      ) {
        return;
      }
      armed = false;
      pendingToggle = false;
      // A move is not a click: the next press must not read as a double click.
      pressAt = 0;

      let win: TauriWindow | null = null;
      try {
        win = getCurrentWindow();
      } catch {
        return;
      }
      const handle = win;
      pressedInBar = true;

      void (async () => {
        try {
          // **Never drag a maximised window.** tao's `drag_window()` sets an
          // internal latch that only `WM_EXITSIZEMOVE` clears; a maximised
          // window never enters the move loop, so one drag there would latch
          // it for the rest of the process and every later drag would be
          // silently ignored (looks like "dragging stopped working after a few
          // double clicks"). Restoring is the double click's job.
          if (await handle.isMaximized()) return;
          // The button may already be up by the time the query resolves; a
          // drag started then would follow the cursor with nothing held.
          if (!pressedInBar) return;
          await handle.startDragging();
        } catch (error) {
          console.warn("[titlebar]", error);
        }
      })();
    };

    const onUp = () => {
      pressedInBar = false;
      armed = false;
      if (!pendingToggle) return;
      pendingToggle = false;
      // A third press must not read as another double click.
      pressAt = 0;
      withWindow((win) => win.toggleMaximize());
    };

    bar.addEventListener("mousedown", onDown, true);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      bar.removeEventListener("mousedown", onDown, true);
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [ref]);
}

export function TitleBarBrand() {
  return (
    <div
      className="titlebar-brand flex flex-none items-center pr-1"
      data-tauri-drag-region="deep"
    >
      <span className="text-[12.5px] leading-4 font-medium text-foreground">
        Easy Csv
      </span>
    </div>
  );
}

export function WindowControls() {
  const { t } = useLanguage();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let win: TauriWindow | null = null;
    try {
      win = getCurrentWindow();
    } catch {
      return;
    }

    let alive = true;
    const unlisteners: Array<() => void> = [];

    const syncMaximized = () => {
      void win
        ?.isMaximized()
        .then((value) => {
          if (!alive) return;
          setMaximized(value);
          // Rounded corners only while the window is restored (index.css).
          document.documentElement.dataset.windowMaximized = String(value);
        })
        .catch(() => {});
    };

    syncMaximized();
    void win
      .onResized(syncMaximized)
      .then((unlisten) => {
        if (alive) unlisteners.push(unlisten);
        else unlisten();
      })
      .catch(() => {});

    void win
      .onFocusChanged(({ payload }) => {
        // Windows dims the whole title bar of an inactive window.
        document.body.dataset.windowActive = String(payload);
      })
      .then((unlisten) => {
        if (alive) unlisteners.push(unlisten);
        else unlisten();
      })
      .catch(() => {});

    return () => {
      alive = false;
      unlisteners.forEach((unlisten) => unlisten());
      delete document.body.dataset.windowActive;
      delete document.documentElement.dataset.windowMaximized;
    };
  }, []);

  return (
    <div className="ml-3 flex flex-none items-stretch self-stretch">
      <button
        type="button"
        aria-label={t.titlebarMinimize}
        className="titlebar-btn"
        onClick={() => withWindow((win) => win.minimize())}
      >
        <IconMinimize />
      </button>
      <button
        type="button"
        aria-label={maximized ? t.titlebarRestore : t.titlebarMaximize}
        className="titlebar-btn"
        onClick={() => withWindow((win) => win.toggleMaximize())}
      >
        {maximized ? <IconRestore /> : <IconMaximize />}
      </button>
      <button
        type="button"
        aria-label={t.titlebarClose}
        className="titlebar-btn titlebar-btn--close"
        onClick={() => withWindow((win) => win.close())}
      >
        <IconClose />
      </button>
    </div>
  );
}
