import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import {
  LEGACY_VIEW_MODE_KEY,
  VIEW_MODE_STORAGE_KEY,
  useViewMode,
} from "@/hooks/useViewMode";
import { ONBOARDING_SEEN_KEY } from "@/hooks/useOnboarding";

describe("useViewMode (design 097 §5.3)", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("defaults a fresh install to the table workspace", () => {
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("simple");
  });

  it("keeps an existing 089 preference as-is", () => {
    localStorage.setItem(LEGACY_VIEW_MODE_KEY, "advanced");
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("advanced");
  });

  it("prefers the v2 preference over the legacy one", () => {
    localStorage.setItem(LEGACY_VIEW_MODE_KEY, "advanced");
    localStorage.setItem(VIEW_MODE_STORAGE_KEY, "simple");
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("simple");
  });

  it("keeps returning users on the canvas when onboarding was seen", () => {
    localStorage.setItem(ONBOARDING_SEEN_KEY, "done");
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("advanced");
  });

  it("treats tool history caches as a returning-user footprint", () => {
    localStorage.setItem("easy-csv-cat-csv-last", "{}");
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("advanced");
  });

  it("persists a switch under v2 and mirrors the legacy key", () => {
    const { result } = renderHook(() => useViewMode());
    act(() => result.current.setViewMode("advanced"));

    expect(result.current.viewMode).toBe("advanced");
    expect(localStorage.getItem(VIEW_MODE_STORAGE_KEY)).toBe("advanced");
    expect(localStorage.getItem(LEGACY_VIEW_MODE_KEY)).toBe("advanced");
  });

  it("maps the retired batch mode to the table workspace", () => {
    localStorage.setItem(VIEW_MODE_STORAGE_KEY, "batch");
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("simple");
  });
});
