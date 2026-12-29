import React, { createContext, useContext, useEffect, useState, useCallback, useMemo } from "react";

export type Theme = "dark" | "light" | "system";
export type Accent =
  | "ink"
  | "teal"
  | "clay"
  | "graphite"
  | "pink"
  | "purple"
  | "olive"
  | "indigo";
export type ResolvedTheme = "dark" | "light";
export type CanvasTone = "paper" | "neutral" | "cool" | "white";

/** Presets understood by the token sheet in `index.css` (design 034). */
export const ACCENTS: readonly Accent[] = [
  "ink",
  "teal",
  "clay",
  "graphite",
  "pink",
  "purple",
  "olive",
  "indigo",
];

/** Hue per preset and appearance; mirrors the `[data-accent]` blocks in index.css. */
const PRESET_HUES: Record<Accent, { light: number; dark: number }> = {
  ink: { light: 250, dark: 245 },
  teal: { light: 200, dark: 200 },
  clay: { light: 50, dark: 55 },
  graphite: { light: 80, dark: 85 },
  pink: { light: 355, dark: 352 },
  purple: { light: 305, dark: 305 },
  olive: { light: 120, dark: 120 },
  indigo: { light: 280, dark: 282 },
};

const CANVAS_TONES: readonly CanvasTone[] = [
  "paper",
  "neutral",
  "cool",
  "white",
];
const CANVAS_TONE_STORAGE_KEY = "easy-csv-canvas-tone";
const HUE_STORAGE_KEY = "easy-csv-accent-hue";
const SURFACE_TINT_STORAGE_KEY = "easy-csv-surface-tint";

interface ThemeProviderProps {
  children: React.ReactNode;
  defaultTheme?: Theme;
  defaultAccent?: Accent;
  storageKey?: string;
  accentStorageKey?: string;
}

interface ThemeProviderState {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  accent: Accent;
  setAccent: (accent: Accent) => void;
  /** Appearance after resolving `system`, so consumers don't re-read matchMedia. */
  resolvedTheme: ResolvedTheme;
  /** Custom hue override (0..360); `null` uses the preset's own hue. */
  accentHue: number | null;
  setAccentHue: (hue: number | null) => void;
  /** Effective hue currently applied, for the settings readout. */
  effectiveHue: number;
  /** Mix a little of the accent into the canvas and card surfaces. */
  surfaceTint: boolean;
  setSurfaceTint: (on: boolean) => void;
  /** Canvas background preset; cards and text stay on the shared ramp. */
  canvasTone: CanvasTone;
  setCanvasTone: (tone: CanvasTone) => void;
}

const initialState: ThemeProviderState = {
  theme: "system",
  setTheme: () => null,
  accent: "ink",
  setAccent: () => null,
  resolvedTheme: "light",
  accentHue: null,
  setAccentHue: () => null,
  effectiveHue: 250,
  surfaceTint: false,
  setSurfaceTint: () => null,
  canvasTone: "paper",
  setCanvasTone: () => null,
};

const ThemeProviderContext = createContext<ThemeProviderState>(initialState);

const isTheme = (value: unknown): value is Theme =>
  value === "dark" || value === "light" || value === "system";

const isAccent = (value: unknown): value is Accent =>
  typeof value === "string" && (ACCENTS as readonly string[]).includes(value);

const isCanvasTone = (value: unknown): value is CanvasTone =>
  typeof value === "string" && (CANVAS_TONES as readonly string[]).includes(value);

export const ThemeProvider: React.FC<ThemeProviderProps> = React.memo(
  ({
    children,
    defaultTheme = "system",
    defaultAccent = "ink",
    storageKey = "vite-ui-theme",
    accentStorageKey = "easy-csv-accent",
    ...props
  }) => {
    const [theme, setThemeState] = useState<Theme>(() => {
      try {
        const stored = localStorage.getItem(storageKey);
        return isTheme(stored) ? stored : defaultTheme;
      } catch {
        return defaultTheme;
      }
    });

    const [accent, setAccentState] = useState<Accent>(() => {
      try {
        const stored = localStorage.getItem(accentStorageKey);
        return isAccent(stored) ? stored : defaultAccent;
      } catch {
        return defaultAccent;
      }
    });

    const [accentHue, setAccentHueState] = useState<number | null>(() => {
      try {
        const raw = localStorage.getItem(HUE_STORAGE_KEY);
        if (raw == null) return null;
        const value = Number(raw);
        return Number.isFinite(value) && value >= 0 && value <= 360
          ? Math.round(value)
          : null;
      } catch {
        return null;
      }
    });

    const [surfaceTint, setSurfaceTintState] = useState<boolean>(() => {
      try {
        return localStorage.getItem(SURFACE_TINT_STORAGE_KEY) === "1";
      } catch {
        return false;
      }
    });

    const [canvasTone, setCanvasToneState] = useState<CanvasTone>(() => {
      try {
        const stored = localStorage.getItem(CANVAS_TONE_STORAGE_KEY);
        return isCanvasTone(stored) ? stored : "paper";
      } catch {
        return "paper";
      }
    });

    // `system` needs the live value: without a listener, switching the OS
    // appearance would only apply on the next reload.
    const [systemTheme, setSystemTheme] = useState<ResolvedTheme>(() => {
      if (typeof window === "undefined") return "light";
      return window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light";
    });

    useEffect(() => {
      const query = window.matchMedia("(prefers-color-scheme: dark)");
      const onChange = (event: MediaQueryListEvent) => {
        setSystemTheme(event.matches ? "dark" : "light");
      };
      query.addEventListener("change", onChange);
      return () => query.removeEventListener("change", onChange);
    }, []);

    const resolvedTheme: ResolvedTheme =
      theme === "system" ? systemTheme : theme;

    useEffect(() => {
      const root = window.document.documentElement;
      root.classList.remove("light", "dark");
      root.classList.add(resolvedTheme);
      root.style.colorScheme = resolvedTheme;
    }, [resolvedTheme]);

    useEffect(() => {
      window.document.documentElement.dataset.accent = accent;
    }, [accent]);

    // The hue override is a single inline custom property; removing it hands
    // the hue back to the preset block in index.css.
    useEffect(() => {
      const root = window.document.documentElement;
      if (accentHue == null) root.style.removeProperty("--acc-h");
      else root.style.setProperty("--acc-h", String(accentHue));
    }, [accentHue]);

    useEffect(() => {
      window.document.documentElement.dataset.surfaceTint = surfaceTint
        ? "on"
        : "off";
    }, [surfaceTint]);

    useEffect(() => {
      window.document.documentElement.dataset.canvasTone = canvasTone;
    }, [canvasTone]);

    const setTheme = useCallback(
      (newTheme: Theme) => {
        try {
          localStorage.setItem(storageKey, newTheme);
        } catch {
          // localStorage might be disabled
        }
        setThemeState(newTheme);
      },
      [storageKey]
    );

    const setAccent = useCallback(
      (newAccent: Accent) => {
        try {
          localStorage.setItem(accentStorageKey, newAccent);
          // A preset carries its own hue: drop any custom hue override.
          localStorage.removeItem(HUE_STORAGE_KEY);
        } catch {
          // localStorage might be disabled
        }
        setAccentState(newAccent);
        setAccentHueState(null);
      },
      [accentStorageKey]
    );

    const setAccentHue = useCallback((hue: number | null) => {
      const next =
        hue == null ? null : Math.min(360, Math.max(0, Math.round(hue)));
      try {
        if (next == null) localStorage.removeItem(HUE_STORAGE_KEY);
        else localStorage.setItem(HUE_STORAGE_KEY, String(next));
      } catch {
        // localStorage might be disabled
      }
      setAccentHueState(next);
    }, []);

    const setSurfaceTint = useCallback((on: boolean) => {
      try {
        localStorage.setItem(SURFACE_TINT_STORAGE_KEY, on ? "1" : "0");
      } catch {
        // localStorage might be disabled
      }
      setSurfaceTintState(on);
    }, []);

    const setCanvasTone = useCallback((tone: CanvasTone) => {
      try {
        localStorage.setItem(CANVAS_TONE_STORAGE_KEY, tone);
      } catch {
        // localStorage might be disabled
      }
      setCanvasToneState(tone);
    }, []);

    const presetHue =
      PRESET_HUES[accent][resolvedTheme === "dark" ? "dark" : "light"];
    const effectiveHue = Math.round(accentHue ?? presetHue);

    const value = useMemo(
      () => ({
        theme,
        setTheme,
        accent,
        setAccent,
        resolvedTheme,
        accentHue,
        setAccentHue,
        effectiveHue,
        surfaceTint,
        setSurfaceTint,
        canvasTone,
        setCanvasTone,
      }),
      [
        theme,
        setTheme,
        accent,
        setAccent,
        resolvedTheme,
        accentHue,
        setAccentHue,
        effectiveHue,
        surfaceTint,
        setSurfaceTint,
        canvasTone,
        setCanvasTone,
      ]
    );

    return (
      <ThemeProviderContext.Provider {...props} value={value}>
        {children}
      </ThemeProviderContext.Provider>
    );
  }
);

export const useTheme = () => {
  const context = useContext(ThemeProviderContext);

  if (context === undefined)
    throw new Error("useTheme must be used within a ThemeProvider");

  return context;
};
