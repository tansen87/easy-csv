// Design 034 §5.3 (phase F): keep raw Tailwind palette classes out of the app.
//
// Colours must come from tokens (`success` / `warning` / `danger` / `info` /
// `brand`) or the dedicated chart / syntax palettes. Raw `green-*`, `blue-*`,
// `slate-*`… reintroduce the drift this migration removed.
//
// Design 087 adds the second half: a literal hex is the same drift in a
// different spelling. It cannot follow the accent, it cannot flip for dark
// mode, and it is invisible to the class scan - which is exactly how a second
// chart palette survived ten designs after the tokens existed.
//
// Usage: `pnpm check:theme-colors`
import { readdirSync, readFileSync } from "node:fs";
import { relative, resolve, sep } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const SRC = resolve(ROOT, "src");

/** A Tailwind palette utility, e.g. `text-green-600`, `bg-amber-500/10`. */
const RAW_COLOR =
  /(?:text|bg|border|ring|from|to|via|fill|stroke|shadow|decoration|outline|divide|placeholder|caret|accent)-(?:green|emerald|amber|yellow|orange|blue|indigo|sky|cyan|red|rose|teal|violet|purple|fuchsia|slate|gray|zinc|neutral|stone)-[0-9]+(?:\/[0-9]+)?/;

/** A colour literal, e.g. `#4f46e5`. */
const RAW_HEX = /#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{3}\b/g;

/** Pure black and white carry no hue, so they cannot drift off-palette. */
const NEUTRAL_HEX = new Set(["#fff", "#ffffff", "#000", "#000000"]);

/** Literals that are correct *because* they must not follow the theme. */
const HEX_ALLOWED: { file: string; value: string; reason: string }[] = [
  {
    file: "modules/data-preview/charts/ChartPanel.tsx",
    value: "#1f2937",
    reason: "exported SVG uses the light document palette in both appearances",
  },
  {
    file: "modules/data-preview/charts/ChartPanel.tsx",
    value: "#d8d8d8",
    reason: "exported SVG uses the light document palette in both appearances",
  },
];

function collect(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = resolve(dir, entry.name);
    if (entry.isDirectory()) {
      // Tests are allowed to name a colour: they assert on it.
      return entry.name === "__tests__" ? [] : collect(path);
    }
    if (entry.name.includes(".test.")) return [];
    return /\.(ts|tsx)$/.test(entry.name) ? [path] : [];
  });
}

const files = collect(SRC);
const failures: {
  file: string;
  line: number;
  kind: "class" | "hex";
  found: string[];
}[] = [];

for (const file of files) {
  const rel = relative(SRC, file).split(sep).join("/");
  const lines = readFileSync(file, "utf8").split("\n");

  lines.forEach((text, index) => {
    if (RAW_COLOR.test(text)) {
      failures.push({
        file: rel,
        line: index + 1,
        kind: "class",
        found: text.match(new RegExp(RAW_COLOR.source, "g")) ?? [],
      });
    }

    const hexes = (text.match(RAW_HEX) ?? []).filter(
      (hex) =>
        !NEUTRAL_HEX.has(hex.toLowerCase()) &&
        !HEX_ALLOWED.some(
          (item) => item.file === rel && item.value === hex.toLowerCase(),
        ),
    );
    if (hexes.length > 0) {
      failures.push({ file: rel, line: index + 1, kind: "hex", found: hexes });
    }
  });
}

if (failures.length > 0) {
  console.error(
    `\ncheck:theme-colors — ${failures.length} raw colour(s):\n`,
  );
  for (const failure of failures) {
    const why = failure.kind === "class" ? "palette class" : "hex literal";
    console.error(
      `  src/${failure.file}:${failure.line}  ${why}  ${failure.found.join(", ")}`,
    );
  }
  console.error(
    "\nUse success / warning / danger / info / brand tokens, the chart / " +
      "syntax / heat palettes, or `resolveCssColor` for values that must be " +
      "literal (design 034 §5.3, design 087).",
  );
  process.exit(1);
}

console.log(
  `check:theme-colors OK — no raw palette classes or hex literals in src ` +
    `(${files.length} files scanned).`,
);
