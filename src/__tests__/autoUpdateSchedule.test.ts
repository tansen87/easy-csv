import { describe, it, expect, vi, beforeEach } from "vitest";
import {
  AUTO_UPDATE_LAST_CHECK_KEY,
  hasCheckedUpdateToday,
  localDateKey,
  markUpdateChecked,
} from "@/utils/autoUpdateSchedule";

const day = (y: number, m: number, d: number, h = 12, min = 0) =>
  new Date(y, m - 1, d, h, min);

beforeEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

describe("auto update schedule — once per local calendar day", () => {
  it("formats the local date as zero-padded YYYY-MM-DD", () => {
    expect(localDateKey(day(2026, 1, 5))).toBe("2026-01-05");
    expect(localDateKey(day(2026, 12, 20))).toBe("2026-12-20");
  });

  it("uses the local calendar day, not the UTC one", () => {
    // 00:30 local on the 20th is still the 19th in UTC (UTC+8) — "today" must
    // follow what the user's clock says.
    expect(localDateKey(day(2026, 12, 20, 0, 30))).toBe("2026-12-20");
  });

  it("has not checked before any check is recorded", () => {
    expect(hasCheckedUpdateToday(day(2026, 12, 20))).toBe(false);
  });

  it("counts the same day as checked and the next day as not checked", () => {
    markUpdateChecked(day(2026, 12, 20, 9));

    expect(
      localStorage.getItem(AUTO_UPDATE_LAST_CHECK_KEY),
    ).toBe("2026-12-20");
    expect(hasCheckedUpdateToday(day(2026, 12, 20, 9, 5))).toBe(true);
    expect(hasCheckedUpdateToday(day(2026, 12, 20, 23, 59))).toBe(true);
    expect(hasCheckedUpdateToday(day(2026, 12, 21, 0, 0))).toBe(false);
  });

  it("checks again after midnight even when the last check was minutes earlier", () => {
    markUpdateChecked(day(2026, 12, 20, 23, 55));

    expect(hasCheckedUpdateToday(day(2026, 12, 20, 23, 59))).toBe(true);
    expect(hasCheckedUpdateToday(day(2026, 12, 21, 0, 1))).toBe(false);
  });

  it("treats a stale or malformed record as not checked", () => {
    localStorage.setItem(AUTO_UPDATE_LAST_CHECK_KEY, "2026-12-19");
    expect(hasCheckedUpdateToday(day(2026, 12, 20))).toBe(false);

    localStorage.setItem(AUTO_UPDATE_LAST_CHECK_KEY, "not-a-date");
    expect(hasCheckedUpdateToday(day(2026, 12, 20))).toBe(false);
  });

  it("degrades safely when storage throws", () => {
    vi.spyOn(window.localStorage, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(window.localStorage, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });

    expect(hasCheckedUpdateToday(day(2026, 12, 20))).toBe(false);
    expect(() => markUpdateChecked(day(2026, 12, 20))).not.toThrow();
  });
});