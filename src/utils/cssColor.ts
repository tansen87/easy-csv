/**
 * Turn a theme colour into a plain sRGB string.
 *
 * Two places need this, for the same reason: the palette is written in `oklch`
 * and reaches the DOM through `var()` / `color-mix()`, but the consumers are
 * dumb - an `<input type="color">` only accepts `#rrggbb`, and an exported SVG
 * only survives PowerPoint if the attribute holds a literal colour.
 *
 * Canvas 2D is used as the converter instead of a hand-written parser: the
 * browser already knows every colour function the tokens might adopt, and a
 * parser here would silently go stale the first time a token uses a new one.
 */

/** Resolve any CSS colour value to a plain colour string.
 *  Invalid values leave the fallback in place, so callers always get something
 *  paintable rather than the raw function they passed in. */
export function resolveCssColor(value: string, fallback = "#000000"): string {
  if (typeof document === "undefined") return fallback;
  const ctx = document.createElement("canvas").getContext("2d");
  if (!ctx) return fallback;
  ctx.fillStyle = fallback;
  ctx.fillStyle = value;
  return String(ctx.fillStyle);
}

/** Read a custom property off the document root and resolve it. */
export function resolveThemeColor(
  varName: string,
  fallback = "#000000",
): string {
  if (typeof document === "undefined") return fallback;
  const probe = document.createElement("span");
  probe.style.display = "none";
  probe.style.color = `var(${varName})`;
  document.body.appendChild(probe);
  const resolved = getComputedStyle(probe).color;
  probe.remove();
  return resolveCssColor(resolved, fallback);
}
