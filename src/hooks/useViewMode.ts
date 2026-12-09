import { useCallback, useState } from "react";

/** Which workspace a tab is shown in. The pipeline itself is shared. */
export type ViewMode = "simple" | "advanced";

const STORAGE_KEY = "easy-csv-view-mode";

function readMode(): ViewMode {
  try {
    return localStorage.getItem(STORAGE_KEY) === "simple" ? "simple" : "advanced";
  } catch {
    // Private mode / disabled storage: keep the existing canvas.
    return "advanced";
  }
}

/**
 * Persisted simple/advanced preference.
 *
 * The default stays `advanced` so an existing install never loses the canvas
 * it was using; once the user picks a mode it is remembered. Both modes render
 * the same `PipelineTab.pipeline` — this hook only decides which surface is
 * shown.
 */
export function useViewMode() {
  const [viewMode, setViewModeState] = useState<ViewMode>(readMode);

  const setViewMode = useCallback((mode: ViewMode) => {
    setViewModeState(mode);
    try {
      localStorage.setItem(STORAGE_KEY, mode);
    } catch {
      // The in-memory switch still applies for this session.
    }
  }, []);

  return { viewMode, setViewMode };
}