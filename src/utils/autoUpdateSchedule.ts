/**
 * Daily throttle for the silent startup update check (design 092).
 *
 * The startup check used to run on every launch. It now runs at most once per
 * local calendar day: the first launch of the day checks, later launches that
 * day skip, and the next day's first launch checks again. Manual "Check for
 * updates" is never throttled and counts as that day's check (so a manual check
 * followed by a relaunch does not immediately check again).
 */
export const AUTO_UPDATE_LAST_CHECK_KEY = "easy-csv-auto-update-last-check";

/** Local calendar day as `YYYY-MM-DD` (not UTC — "today" means the user's today). */
export function localDateKey(now: Date = new Date()): string {
  const year = now.getFullYear();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

/** Whether an update check has already run today (local time). */
export function hasCheckedUpdateToday(now: Date = new Date()): boolean {
  try {
    return (
      localStorage.getItem(AUTO_UPDATE_LAST_CHECK_KEY) === localDateKey(now)
    );
  } catch {
    // Storage unavailable: fall back to checking on this launch.
    return false;
  }
}

/** Record that an update check ran today. Storage failures are not fatal. */
export function markUpdateChecked(now: Date = new Date()): void {
  try {
    localStorage.setItem(AUTO_UPDATE_LAST_CHECK_KEY, localDateKey(now));
  } catch {
    // Without storage the throttle degrades to once per launch.
  }
}