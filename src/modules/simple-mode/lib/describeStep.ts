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
  | "search"
  | "dedup"
  | "sort"
  | "group"
  | "pivot"
  | "window"
  | "select"
  | "drop"
  | "rename"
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
  /**
   * Sort only: the direction is kept separate so the row can append the
   * localized word (升序/降序) instead of a bare arrow.
   */
  order?: "asc" | "desc";
  /** Sort only: the guided form's numeric comparison flag. */
  numeric?: boolean;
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
        verb: "search",
        detail: match
          ? `${match[1]} ${match[2]} ${match[3]
              .trim()
              .replace(/^"+|"+$/g, "")}`
          : expression,
      };
    }
    case "search": {
      const selected = columns(p.select);
      if (truthy(p.empty)) return { verb: "search", detail: `${selected} = ∅` };
      if (truthy(p["non-empty"]))
        return { verb: "search", detail: `${selected} ≠ ∅` };
      const pattern = text(p.pattern);
      const extra = Array.isArray(p["add-pattern"])
        ? p["add-pattern"].length
        : 0;
      const operator = truthy(p["invert-match"]) ? "≠" : "=";
      return {
        verb: "search",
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
      // The guided sort writes `select`; older steps used `columns`. Ignore a
      // boolean `columns` (a stale default) instead of rendering "false".
      const raw =
        p.select ??
        (typeof p.columns === "string" || Array.isArray(p.columns)
          ? p.columns
          : undefined);
      return {
        verb: "sort",
        detail: columns(raw),
        order: truthy(p.reverse) ? "desc" : "asc",
        ...(truthy(p.numeric) ? { numeric: true } : {}),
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