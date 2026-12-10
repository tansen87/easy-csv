import type { PipelineStep } from "@/types/xan";
import type {
  DedupDraft,
  DropColumnsDraft,
  FilterDraft,
  GroupAggregateDraft,
  GroupAggregateKind,
  QuickDraft,
  SelectColumnsDraft,
  SortDraft,
} from "@/modules/dialogs/quick/types";

function text(value: unknown): string {
  if (value === undefined || value === null) return "";
  if (Array.isArray(value)) return value.map(text).join(",");
  return String(value);
}

function truthy(value: unknown): boolean {
  return value === true || value === "true";
}

function cleanColumn(value: unknown): string {
  return text(value).trim().replace(/^"+|"+$/g, "");
}

function columns(value: unknown): string[] {
  return text(value)
    .split(",")
    .map(cleanColumn)
    .filter(Boolean);
}

function searchDraft(step: PipelineStep): FilterDraft | null {
  const p = step.parameters || {};
  const column = cleanColumn(p.select);
  if (!column) return null;
  if (truthy(p.empty)) {
    return {
      kind: "filter",
      mode: "text",
      column,
      textOperator: "is_null",
      numberOperator: "equals",
      values: [],
      numberValue: "",
      ignoreCase: false,
    };
  }
  if (truthy(p["non-empty"])) {
    return {
      kind: "filter",
      mode: "text",
      column,
      textOperator: "is_not_null",
      numberOperator: "equals",
      values: [],
      numberValue: "",
      ignoreCase: false,
    };
  }

  const pattern = text(p.pattern);
  if (!pattern) return null;
  const extra = Array.isArray(p["add-pattern"])
    ? p["add-pattern"].map(text).filter(Boolean)
    : [];
  const invert = truthy(p["invert-match"]);
  return {
    kind: "filter",
    mode: "text",
    column,
    // A regex search has lost the original starts/ends/contains operator;
    // expose it as the regex operator rather than guessing.
    textOperator: truthy(p.regex)
      ? "regex"
      : invert
        ? "not_equals"
        : "equals",
    numberOperator: "equals",
    values: [pattern, ...extra],
    numberValue: "",
    ignoreCase: truthy(p["ignore-case"]),
  };
}

function numberFilterDraft(step: PipelineStep): FilterDraft | null {
  const expression = text(step.parameters?.expression);
  const match = expression.match(
    /col\("([^"]+)"\)\s*(==|!=|>=|<=|>|<)\s*(.+)$/,
  );
  if (!match) return null;
  const operators: Record<string, FilterDraft["numberOperator"]> = {
    "==": "equals",
    "!=": "not_equals",
    ">": "greater_than",
    ">=": "greater_or_equal",
    "<": "less_than",
    "<=": "less_or_equal",
  };
  return {
    kind: "filter",
    mode: "number",
    column: match[1],
    textOperator: "equals",
    numberOperator: operators[match[2]] ?? "equals",
    values: [],
    numberValue: match[3].trim().replace(/^"+|"+$/g, ""),
    ignoreCase: false,
  };
}

function sortDraft(step: PipelineStep): SortDraft | null {
  const p = step.parameters || {};
  const selected = columns(p.select ?? p.columns);
  if (selected.length === 0) return null;
  return {
    kind: "sort",
    columns: selected,
    order: truthy(p.reverse) ? "desc" : "asc",
    numeric: truthy(p.numeric),
  };
}

function groupDraft(step: PipelineStep): GroupAggregateDraft | null {
  const p = step.parameters || {};
  const column = columns(p.columns)[0];
  if (!column) return null;
  const expression = text(p.expression);
  const aggregateMatch = expression.match(/\b(count|sum|avg|min|max)\s*\(/i);
  const aggregate = (aggregateMatch?.[1]?.toLowerCase() ??
    "count") as GroupAggregateKind;
  const target = expression.match(/col\("([^"]+)"\)/)?.[1] ?? "";
  return { kind: "groupby", column, aggregate, target };
}

function selectDraft(step: PipelineStep): SelectColumnsDraft {
  return {
    kind: "select-columns",
    columns: columns(step.parameters?.selection),
  };
}

function dropDraft(step: PipelineStep): DropColumnsDraft {
  return {
    kind: "drop-columns",
    columns: columns(step.parameters?.selection),
  };
}

function dedupDraft(step: PipelineStep): DedupDraft {
  const p = step.parameters || {};
  return {
    kind: "dedup",
    columns: columns(p.select),
    keep: truthy(p["keep-last"])
      ? "last"
      : truthy(p["keep-duplicates"])
        ? "duplicates"
        : "first",
    external: truthy(p.external),
  };
}

/**
 * Recover a guided draft for steps written before simple mode stored one.
 * Only the shapes the friendly forms can represent are recovered; anything
 * else falls through to the advanced parameter panel.
 */
export function draftFromStep(step: PipelineStep): QuickDraft | null {
  switch (step.command.id) {
    case "search":
      return searchDraft(step);
    case "filter":
      return numberFilterDraft(step);
    case "sort":
      return sortDraft(step);
    case "groupby":
      return groupDraft(step);
    case "dedup":
      return dedupDraft(step);
    case "select":
      return selectDraft(step);
    case "drop":
      return dropDraft(step);
    default:
      return null;
  }
}