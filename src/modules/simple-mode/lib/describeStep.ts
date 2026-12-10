import type { PipelineStep } from "@/types/xan";

/**
 * Human labels for the simple-mode step list (design 089).
 *
 * The same pipeline can be built on the canvas with any xan command, so this
 * describer is deliberately conservative: it understands the guided commands
 * the simple picker produces and falls back to the step alias / command name
 * for everything else. Details are data, not sentences, so the same string
 * works in both UI languages (`金额 > 1000`, `城市, 金额`).
 */
export type SimpleVerb =
  | "filter"
  | "dedup"
  | "slice"
  | "sort"
  | "group"
  | "pivot"
  | "window"
  | "select"
  | "drop"
  | "rename"
  | "map"
  | "replace"
  | "text"
  | "date"
  | "number"
  | "pad"
  | "fill"
  | "output"
  | "other";

export interface SimpleStepDescription {
  verb: SimpleVerb;
  detail: string;
  /** The step covers every column (dedup/select with no explicit list). */
  all?: boolean;
  /** Dedup: which row of each identity survives (first is the default). */
  keep?: "last" | "duplicates";
}

function text(value: unknown): string {
  if (value === undefined || value === null) return "";
  if (Array.isArray(value)) return value.map(text).join(", ");
  return String(value);
}

function truthy(value: unknown): boolean {
  return value === true || value === "true";
}

/** `"金额","城市"` / `金额, 城市` → `金额, 城市`. */
function columns(value: unknown): string {
  return text(value)
    .split(",")
    .map((part) => part.trim().replace(/^"+|"+$/g, ""))
    .filter(Boolean)
    .join(", ");
}

function firstColumn(expression: string): string {
  const quoted = expression.match(/col\("([^"]+)"\)/);
  if (quoted) return quoted[1];
  const bare = expression.match(/col\(([^)]+)\)/);
  return bare ? bare[1].trim() : "";
}

function allColumns(expression: string): string {
  const found: string[] = [];
  const re = /col\("([^"]+)"\)/g;
  let match: RegExpExecArray | null;
  while ((match = re.exec(expression))) {
    if (!found.includes(match[1])) found.push(match[1]);
  }
  return found.join(", ");
}

function shortExpression(expression: string): string {
  if (!expression) return "";
  const parts = expression
    .split(/\),\s*(?=[a-z_]+\()/i)
    .map((part) => part.trim());
  const first = parts[0] || expression;
  const alias = first.match(/as\s+"([^"]+)"/);
  if (alias) return alias[1];
  const clean = first.replace(/col\("([^"]+)"\)/g, "$1").replace(/\s+/g, " ");
  return clean.length > 44 ? `${clean.slice(0, 43)}…` : clean;
}

function detectMapVerb(expression: string): SimpleVerb {
  if (/\breplace\s*\(/.test(expression)) return "replace";
  if (/strftime\s*\(|datetime\s*\(/.test(expression)) return "date";
  if (/\b[lr]?pad\s*\(/.test(expression)) return "pad";
  if (/\.(len|lower|upper|trim|ltrim|rtrim)\s*\(\s*\)/.test(expression))
    return "text";
  if (/\b(abs|neg|floor|ceil|trunc|float|to_fixed|round)\s*\(/.test(expression))
    return "number";
  return "map";
}

function fromMap(step: PipelineStep): SimpleStepDescription {
  const expression = text(step.parameters.expression);
  const verb = detectMapVerb(expression);
  const column = firstColumn(expression);
  const all = allColumns(expression);
  if (verb === "replace") {
    return { verb, detail: column || all };
  }
  if (verb === "date") return { verb, detail: column };
  if (verb === "pad") return { verb, detail: column };
  if (verb === "text" || verb === "number") {
    return { verb, detail: all || column };
  }
  return { verb, detail: shortExpression(expression) };
}

export function describeSimpleStep(
  step: PipelineStep,
): SimpleStepDescription {
  const p = step.parameters || {};
  const id = step.command.id;
  const alias = step.alias || "";

  switch (id) {
    case "filter": {
      const expression = text(p.expression);
      const match = expression.match(
        /col\("([^"]+)"\)\s*(==|!=|>=|<=|>|<)\s*(.+)$/,
      );
      return {
        verb: "filter",
        detail: match
          ? `${match[1]} ${match[2]} ${match[3]
              .trim()
              .replace(/^"+|"+$/g, "")}`
          : expression,
      };
    }
    case "search": {
      const selected = columns(p.select);
      if (truthy(p.empty)) return { verb: "filter", detail: `${selected} = ∅` };
      if (truthy(p["non-empty"]))
        return { verb: "filter", detail: `${selected} ≠ ∅` };
      const pattern = text(p.pattern);
      const extra = Array.isArray(p["add-pattern"])
        ? p["add-pattern"].length
        : 0;
      const operator = truthy(p["invert-match"]) ? "≠" : "=";
      return {
        verb: "filter",
        detail: `${selected} ${operator} ${pattern}${
          extra > 0 ? ` +${extra}` : ""
        }`,
      };
    }
    case "dedup": {
      const selected = columns(p.select);
      const keep = truthy(p["keep-duplicates"])
        ? ("duplicates" as const)
        : truthy(p["keep-last"])
          ? ("last" as const)
          : undefined;
      return {
        verb: "dedup",
        detail: selected,
        ...(selected ? {} : { all: true }),
        ...(keep ? { keep } : {}),
      };
    }
    case "select": {
      const selected = columns(p.selection);
      return selected
        ? { verb: "select", detail: selected }
        : { verb: "select", detail: "", all: true };
    }
    case "drop": {
      const selected = columns(p.selection);
      return { verb: "drop", detail: selected };
    }
    case "sort": {
      const selected = columns(p.columns);
      return {
        verb: "sort",
        detail: `${selected} ${truthy(p.reverse) ? "↓" : "↑"}`,
      };
    }
    case "groupby": {
      const selected = columns(p.columns);
      const expression = shortExpression(text(p.expression));
      return {
        verb: "group",
        detail: [selected, expression].filter(Boolean).join(" · "),
      };
    }
    case "agg": {
      return { verb: "group", detail: shortExpression(text(p.expression)) };
    }
    case "pivot": {
      const rows = columns(p.groupby);
      const cols = columns(p.columns);
      return {
        verb: "pivot",
        detail: [rows, cols].filter(Boolean).join(" · "),
      };
    }
    case "window": {
      const group = columns(p.groupby);
      const expression = shortExpression(text(p.expression));
      return {
        verb: "window",
        detail: group || expression,
      };
    }
    case "rename": {
      const draft = step.simpleDraft as
        | { headers?: unknown; names?: unknown }
        | undefined;
      const draftHeaders = Array.isArray(draft?.headers)
        ? draft.headers.map(String)
        : [];
      const draftNames = Array.isArray(draft?.names)
        ? draft.names.map(String)
        : [];
      const pairs = draftHeaders
        .map((header, index) =>
          draftNames[index] && draftNames[index] !== header
            ? `${header} → ${draftNames[index]}`
            : "",
        )
        .filter(Boolean);
      if (pairs.length > 0) {
        return { verb: "rename", detail: pairs.join(", ") };
      }
      const tail = alias.split(" · ").slice(1).join(" · ");
      return { verb: "rename", detail: tail };
    }
    case "map":
    case "transform":
      return fromMap(step);
    case "slice": {
      if (p.last !== undefined && p.last !== "")
        return { verb: "slice", detail: `last ${text(p.last)}` };
      if (p.len !== undefined && p.len !== "")
        return {
          verb: "slice",
          detail: `${text(p.start) || "0"}..+${text(p.len)}`,
        };
      if (p.index !== undefined && p.index !== "")
        return { verb: "slice", detail: `#${text(p.index)}` };
      return {
        verb: "slice",
        detail: [text(p.start), text(p.end)].filter(Boolean).join(".."),
      };
    }
    case "head":
      return { verb: "slice", detail: `first ${text(p.limit)}` };
    case "tail":
      return { verb: "slice", detail: `last ${text(p.limit)}` };
    case "top":
      return {
        verb: "slice",
        detail: `${text(p.column)} ${truthy(p.reverse) ? "↑" : "↓"} ${text(
          p.limit,
        )}`,
      };
    case "fill": {
      const selected = columns(p.select);
      const value = text(p.value);
      return {
        verb: "fill",
        detail: value ? `${selected} = ${value}` : selected,
      };
    }
    case "output":
      return { verb: "output", detail: text(p.path) };
    case "duckdb": {
      const sql = text(p.sql).replace(/\s+/g, " ").trim();
      return {
        verb: "other",
        detail: sql.length > 44 ? `${sql.slice(0, 43)}…` : sql,
      };
    }
    default: {
      const tail = alias.split(" · ").slice(1).join(" · ");
      return { verb: "other", detail: tail || alias || step.command.name };
    }
  }
}