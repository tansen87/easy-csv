import { Bot, Braces, History, Table2, type LucideIcon } from "lucide-react";

import type { ViewPanelId } from "@/types/viewDock";

/**
 * The right-hand dock behind the 查看 icon (design 076).
 *
 * One slot, one panel, plus a 40px tab rail. The order here is the order of the
 * rail (and the `Alt` shortcuts), and it never changes at runtime — switching
 * panels only swaps the body, so nothing moves under the pointer.
 */

export interface ViewPanelDef {
  id: ViewPanelId;
  /** i18n key holding the panel name (used by the rail). */
  labelKey: "dataProfile" | "versionHistory" | "variables" | "ai";
  icon: LucideIcon;
  /** `Alt + <key>` opens this panel. */
  key: string;
}

export const VIEW_PANELS: readonly ViewPanelDef[] = [
  {
    id: "version",
    labelKey: "versionHistory",
    icon: History,
    key: "1",
  },
  {
    id: "profile",
    labelKey: "dataProfile",
    icon: Table2,
    key: "2",
  },
  {
    id: "variables",
    labelKey: "variables",
    icon: Braces,
    key: "3",
  },
  {
    id: "ai",
    labelKey: "ai",
    icon: Bot,
    key: "4",
  },
] as const;

/** The rail is 40 wide; a 320 panel leaves 360 of window for the dock. */
export const DOCK_RAIL_WIDTH = 40;
export const DOCK_WIDTH_DEFAULT = 320;
export const DOCK_WIDTH_MIN = 280;
export const DOCK_WIDTH_MAX = 420;

export const clampDockWidth = (width: number) =>
  Math.min(DOCK_WIDTH_MAX, Math.max(DOCK_WIDTH_MIN, Math.round(width)));
