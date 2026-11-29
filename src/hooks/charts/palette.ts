/**
 * Chart series palette (design 034 §3.4, finished in design 087).
 *
 * These are CSS custom properties, not hex. `chart-1` follows the accent, so
 * the first series always belongs to the theme; the rest are a fixed set of
 * eight mutually distinguishable hues with a lighter step for dark mode.
 *
 * Why a shared module: the renderer used to resolve colours twice - this list
 * here, and a hardcoded hex list inside `processChartData` that was written
 * into every series and therefore always won. Two palettes meant the accent
 * never reached the chart and the dark steps were dead tokens.
 *
 * Anything that serialises a chart (SVG/PNG export) must resolve these with
 * `getComputedStyle` first - `XMLSerializer` does not expand `var()`.
 */
export const CHART_COLORS = [
  "var(--chart-1)",
  "var(--chart-2)",
  "var(--chart-3)",
  "var(--chart-4)",
  "var(--chart-5)",
  "var(--chart-6)",
  "var(--chart-7)",
  "var(--chart-8)",
] as const;

/** Stable per-index colour, so hiding a series never recolours the others. */
export function colorForSeries(index: number): string {
  return CHART_COLORS[index % CHART_COLORS.length];
}
