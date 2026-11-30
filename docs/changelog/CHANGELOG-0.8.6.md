# Changelog

## [0.8.6] - 2026-11-30

3 commits since v0.8.5.

### Fixed

- **Dragging the title bar can no longer be killed for the rest of the session.** tao keeps a `dragging` latch in its window state that only `WM_EXITSIZEMOVE` clears, and a maximised window never enters the system move loop — so a single `startDragging()` while maximised set the latch with nothing left to clear it, and every later drag was dropped at the IPC boundary until the process was restarted. `useWindowDrag` now asks `isMaximized()` before dragging and does nothing when the window is maximised (restoring stays on double-click), with a `pressedInBar` guard for the case where the finger lifts while that query is in flight. A latch that is already stuck cannot be cleared from JS, so an affected process still needs a restart.
- **Window drag and double-click-to-maximise are one gesture handler now**, replacing `useTitleBarDoubleClick`. Tauri's own drag script is pre-empted on purpose: it requires `mousedown.detail` to be 1 or 2 (it ignores `detail === 3` outright), and two `startDragging()` calls in a row leave the window chasing the cursor after the button comes up. `useWindowDrag` takes the press in the header's capture phase, suppresses the text selection and the focus loss that a press would otherwise cause, and only calls `startDragging()` after 3px of movement — so a click stays a click, and "click, then drag" no longer turns into a maximise. The double-click window (±450ms, ±6px) is registered on press but fires on release, because a click-then-drag and the second press of a double-click are indistinguishable until the button comes up.
- **The command field in the middle of the title bar opts out of the drag region** (`[data-command-anchor]`), and a press anywhere in its padding now puts the caret in the input — clicking its blank area used to drag the window instead.
- **Result table columns keep their natural width** (`w-max` inside the scroll area) rather than being stretched across the dock, with each cell capped at 320px so one long sentence can't push every other column out of sight.
- The 0.5px running bar on the left edge of a step card is gone; the state badge already carries that information and the bar read as a selection edge.

### Changed

- **The light-mode menu bar has a real value step** (design `087` §7.6). `--chrome` was a 6% brand tint that landed at L 0.9652 — 1.001:1 against the canvas, i.e. the same lightness, with only a 1px accent line and 90° of hue difference separating the two. It is now `color-mix(in oklab, var(--foreground) 3.5%, var(--canvas-bg))` at L 0.9375 and 1.084:1, so frame → desk → paper reads as three levels. Thickening the accent tint was measured and rejected: mixing a 250°-ish accent into an 85° warm canvas cancels chroma, which makes the bar the greiest surface on screen, and at 10–12% it also pushed `--muted-foreground` below 4.5:1. `--chrome-hover` follows at 5.5%, `--chrome-border` drops from 22% to 14% so the accent hairline stops reading as a cold line, and `--muted-foreground` goes 0.54 → 0.52 so the command field's keycaps pass on all three surfaces (canvas 4.98, white 5.51, menu bar 4.57).
- **Dark mode is lifted off the neutral near-black ramp** (design `087` §7.7). The page started at L 0.145 pure neutral, and frame, canvas, card and popover were crammed into 0.145–0.235 — four surfaces reading as the same black under pure white text. The whole `.dark` ladder is now on the same warm hue as light mode (h=85, chroma 0.002–0.006): page 0.185, canvas 0.205, card 0.235, popover 0.270, body text 0.960 instead of pure white (17.2:1 → 14.8:1), and `--muted` / `--secondary` / `--accent` at 0.30 so they don't sink into the raised page. The steps are set by contrast rather than by copying light mode's ΔL, because the same ΔL buys considerably more contrast down in the near-black range: page→desk 1.04, desk→paper 1.07, paper→popover 1.11, desk→menu bar 1.06. The menu bar uses the same declaration as light mode — one step away from the desk, toward ink.

### Docs

- Design `087` records both rounds (§7.6 and §7.7) with the measured values, the alternative that was tested and rejected, and what was deliberately left alone. `docs/QA/borderless-window.md` gains §2.12 (the tao latch) and rewrites §2.8 as the second round of the drag handler, each with a synthetic-input test table comparing window rectangles before and after.
- `docs/AI/INDEX.md` updated for `useWindowDrag`, the new `TitleBar` tests and the colour rules that changed.
