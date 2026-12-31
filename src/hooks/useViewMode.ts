import { useCallback, useState } from "react";

import { ONBOARDING_SEEN_KEY } from "@/hooks/useOnboarding";

/** Which workspace a tab is shown in. The pipeline itself is shared. */
export type ViewMode = "simple" | "advanced";

/**
 * Design 097: the workspace preference got a versioned key so a fresh install
 * can default to the table workspace without changing what existing users see.
 */
export const VIEW_MODE_STORAGE_KEY = "easy-csv-view-mode-v2";
/** Key written by design 089 (the old brand-word toggle). */
export const LEGACY_VIEW_MODE_KEY = "easy-csv-view-mode";

function isViewMode(value: string | null): value is ViewMode {
  return value === "simple" || value === "advanced";
}

/**
 * Tool history caches (their `*_HISTORY_KEY` constants) all end in "-last".
 * Listed explicitly so the check does not depend on `Storage.key()`/`length`,
 * which lightweight storage mocks often omit.
 */
const LEGACY_FOOTPRINT_KEYS = [
  "easy-csv-batch-search-last",
  "easy-csv-cat-csv-last",
  "easy-csv-clean-chars-last",
  "easy-csv-convert-last",
  "easy-csv-csv-to-excel-last",
  "easy-csv-encoding-last",
  "easy-csv-excel-merge-last",
  "easy-csv-group-enum-last",
  "easy-csv-separate-last",
  "easy-csv-split-lines-last",
];

/**
 * Whether this browser profile has signs of an existing user: the onboarding
 * flag was consumed, or one of the tool history caches exists. A brand-new
 * install has none of these.
 */
function hasLegacyFootprint(): boolean {
  if (localStorage.getItem(ONBOARDING_SEEN_KEY) === "done") return true;
  return LEGACY_FOOTPRINT_KEYS.some(
    (key) => localStorage.getItem(key) !== null,
  );
}

/**
 * Resolution order (design 097 §5.3):
 * 1. v2 preference, if the user has chosen in this build;
 * 2. legacy preference from 089, kept as-is;
 * 3. no preference at all: returning users keep the pipeline canvas, a fresh
 *    install starts in the table workspace.
 */
export function resolveInitialViewMode(): ViewMode {
  try {
    const v2 = localStorage.getItem(VIEW_MODE_STORAGE_KEY);
    if (isViewMode(v2)) return v2;
    // Retired batch mode: fall back to the table workspace.
    if (v2 === "batch") return "simple";

    const legacy = localStorage.getItem(LEGACY_VIEW_MODE_KEY);
    if (isViewMode(legacy)) return legacy;

    return hasLegacyFootprint() ? "advanced" : "simple";
  } catch {
    // Storage unavailable: we cannot tell an old install from a fresh one, so
    // keep the canvas instead of surprising anyone with a different surface.
    return "advanced";
  }
}

/**
 * Persisted table/pipeline workspace preference (design 089, reworked by 097).
 *
 * Both modes render the same `PipelineTab.pipeline` — this hook only decides
 * which surface is shown.
 */
export function useViewMode() {
  const [viewMode, setViewModeState] = useState<ViewMode>(
    resolveInitialViewMode,
  );

  const setViewMode = useCallback((mode: ViewMode) => {
    setViewModeState(mode);
    try {
      localStorage.setItem(VIEW_MODE_STORAGE_KEY, mode);
      // Keep the 089 key in sync so downgrading does not flip the user back.
      localStorage.setItem(LEGACY_VIEW_MODE_KEY, mode);
    } catch {
      // The in-memory switch still applies for this session.
    }
  }, []);

  return { viewMode, setViewMode };
}
