import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { useViewMode } from "@/hooks/useViewMode";

describe("useViewMode (design 089)", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("keeps the existing canvas as the default", () => {
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("advanced");
  });

  it("persists a switch to simple mode", () => {
    const { result } = renderHook(() => useViewMode());
    act(() => result.current.setViewMode("simple"));

    expect(result.current.viewMode).toBe("simple");
    expect(localStorage.getItem("easy-csv-view-mode")).toBe("simple");
  });

  it("reads a stored preference", () => {
    localStorage.setItem("easy-csv-view-mode", "simple");
    const { result } = renderHook(() => useViewMode());
    expect(result.current.viewMode).toBe("simple");
  });
});