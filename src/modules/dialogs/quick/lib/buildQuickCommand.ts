/**
 * Pure translation from a guided quick-action draft to xan command parameters.
 *
 * This is the single place where the v0.5.0 dialogs' "friendly fields -> xan
 * arguments" rules live. It mirrors their Apply handlers exactly, so the
 * restored dialogs produce the same pipeline steps as they used to.
 */
import type { NumberTransformKind, TextTransformKind } from "@/types/dialog";
import type {
  FilterDraft,
  NumberFilterOperator,
  QuickAliasLabels,
  QuickBuildResult,
  QuickDraft,
  TextFilterOperator,
} from "@/modules/dialogs/quick/types";
import { buildWindowExpression } from "@/modules/dialogs/quick/lib/windowFunctions";

const TEXT_TRANSFORMS: Record<TextTransformKind, (col: string) => string> = {
  len: (col) => `col("${col}").len() as "${col}"`,
  lower: (col) => `col("${col}").lower() as "${col}"`,
  upper: (col) => `col("${col}").upper() as "${col}"`,
  trim: (col) => `col("${col}").trim() as "${col}"`,
  ltrim: (col) => `col("${col}").ltrim() as "${col}"`,
  rtrim: (col) => `col("${col}").rtrim() as "${col}"`,
  strip: (col) => `replace(col("${col}"), /[\\r\\t\\n]/, "") as "${col}"`,
};

const NUMBER_TRANSFORMS: Record<NumberTransformKind, (col: string) => string> =
  {
    abs: (col) => `abs(col("${col}")) as "${col}"`,
    neg: (col) => `neg(col("${col}")) as "${col}"`,
    floor: (col) => `floor(col("${col}")) as "${col}"`,
    ceil: (col) => `ceil(col("${col}")) as "${col}"`,
    int: (col) => `trunc(col("${col}")) as "${col}"`,
    float: (col) => `float(col("${col}")) as "${col}"`,
    round: (col) => `to_fixed(round(col("${col}"), 0.01), 2) as "${col}"`,
  };

const NUMBER_SYMBOLS: Record<NumberFilterOperator, string> = {
  equals: "==",
  not_equals: "!=",
  greater_than: ">",
  greater_or_equal: ">=",
  less_than: "<",
  less_or_equal: "<=",
};

function escapeRegex(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function textPattern(operator: TextFilterOperator, value: string): string {
  const escaped = escapeRegex(value);
  switch (operator) {
    case "starts_with":
    case "not_starts_with":
      return `^${escaped}`;
    case "ends_with":
    case "not_ends_with":
      return `${escaped}$`;
    case "contains":
    case "not_contains":
      return escaped;
    case "regex":
      return value;
    default:
      return escaped;
  }
}

function escapeLeadingDash(operator: TextFilterOperator, value: string) {
  const isContains = operator === "contains" || operator === "not_contains";
  return isContains && value.startsWith("-") ? `\\${value}` : value;
}

function buildFilter(
  draft: FilterDraft,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (!draft.column) return null;
  const alias = labels.filterOperator[draft.textOperator] ?? draft.textOperator;

  if (draft.mode === "number") {
    if (!draft.numberValue.trim()) return null;
    const symbol = NUMBER_SYMBOLS[draft.numberOperator];
    return {
      type: "filter",
      params: {
        expression: `col("${draft.column}") ${symbol} ${draft.numberValue.trim()}`,
        parallel: false,
        threads: undefined,
      },
      alias: labels.filterOperator[draft.numberOperator] ?? symbol,
    };
  }

  if (draft.textOperator === "is_null") {
    return { type: "search", params: { select: draft.column, empty: true }, alias };
  }
  if (draft.textOperator === "is_not_null") {
    return {
      type: "search",
      params: { select: draft.column, "non-empty": true },
      alias,
    };
  }

  const values = draft.values.map((v) => v.trim()).filter(Boolean);
  if (values.length === 0) return null;

  if (draft.textOperator === "equals" || draft.textOperator === "not_equals") {
    return {
      type: "search",
      params: {
        select: draft.column,
        exact: true,
        pattern: values[0],
        "add-pattern": values.slice(1),
        "ignore-case": draft.ignoreCase,
        "invert-match": draft.textOperator === "not_equals",
      },
      alias,
    };
  }

  return {
    type: "search",
    params: {
      select: draft.column,
      pattern: escapeLeadingDash(
        draft.textOperator,
        textPattern(draft.textOperator, values[0]),
      ),
      "add-pattern": values
        .slice(1)
        .map((v) =>
          escapeLeadingDash(draft.textOperator, textPattern(draft.textOperator, v)),
        ),
      regex: true,
      "ignore-case": draft.ignoreCase,
      "invert-match":
        draft.textOperator === "not_starts_with" ||
        draft.textOperator === "not_ends_with" ||
        draft.textOperator === "not_contains",
    },
    alias,
  };
}

function buildReplace(
  draft: Extract<QuickDraft, { kind: "replace" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (!draft.column) return null;
  const pairs = draft.pairs.filter((p) => p.pattern.trim());
  if (pairs.length === 0) return null;

  const expression =
    pairs.reduce((acc, pair) => {
      const patternExpr = pair.regex
        ? `/${pair.pattern}/${pair.ignoreCase ? "i" : ""}`
        : `"${pair.pattern}"`;
      return `replace(${acc}, ${patternExpr}, "${pair.replace}")`;
    }, `col("${draft.column}")`) + ` as "${draft.column}"`;

  return {
    type: "map",
    params: { expression, overwrite: true, output: "" },
    alias: labels.replace,
  };
}

function buildDate(
  draft: Extract<QuickDraft, { kind: "date" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  const columns = draft.columns.filter(
    (item) => item.column && item.inputFormat && item.outputFormat,
  );
  if (columns.length === 0) return null;
  // Named after each source column so `--overwrite` replaces it in place.
  // These are not new columns: the output keeps the original headers.
  const expression = columns
    .map(
      (item) =>
        `strftime(datetime(col("${item.column}"), "${item.inputFormat}"), "${item.outputFormat}") as "${item.column}"`,
    )
    .join(", ");
  return {
    type: "map",
    params: { expression, output: "", overwrite: true },
    alias: labels.date,
  };
}

function buildTextTransform(
  draft: Extract<QuickDraft, { kind: "text-transform" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (draft.columns.length === 0) return null;
  return {
    type: "map",
    params: {
      expression: draft.columns
        .map((col) => TEXT_TRANSFORMS[draft.transform](col))
        .join(", "),
      overwrite: true,
      output: "",
    },
    alias: labels.textTransform,
  };
}

function buildNumberTransform(
  draft: Extract<QuickDraft, { kind: "number-transform" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (draft.columns.length === 0) return null;
  return {
    type: "map",
    params: {
      expression: draft.columns
        .map((col) => NUMBER_TRANSFORMS[draft.transform](col))
        .join(", "),
      overwrite: true,
      output: "",
    },
    alias: labels.numberTransform,
  };
}

function buildSlice(
  draft: Extract<QuickDraft, { kind: "slice" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (!draft.column) return null;
  const ref = `col("${draft.column}")`;
  let expression: string;

  switch (draft.sliceType) {
    case "left":
      expression = `${ref}[:${draft.leftLength}]`;
      break;
    case "right":
      expression = `${ref}[-${draft.rightLength}:]`;
      break;
    case "slice":
      expression = `${ref}[${draft.sliceStart}:${draft.sliceEnd}]`;
      break;
    case "split": {
      if (draft.separator === "custom" && !draft.customSeparator) return null;
      const actualSeparator =
        draft.separator === "custom" ? draft.customSeparator : draft.separator;
      const indices = draft.indices.filter((i) => i.trim() !== "");
      const splitExpr = `split(${ref}, "${actualSeparator}")`;

      if (indices.length === 0) {
        expression = splitExpr;
      } else if (indices.length === 1) {
        expression = `${splitExpr}[${indices[0]}]`;
      } else {
        const join = draft.joinWith || "";
        expression = indices
          .map((i) => `${splitExpr}[${i}]`)
          .join(` ++ "${join}" ++ `);
      }
      break;
    }
  }

  const outputName = draft.outputColumn.trim();
  return {
    type: "map",
    params: {
      expression: outputName ? `${expression} as "${outputName}"` : expression,
      output: "",
      overwrite: outputName === draft.column,
    },
    alias: labels.slice[draft.sliceType],
  };
}

function buildPad(
  draft: Extract<QuickDraft, { kind: "pad" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  const width = parseInt(draft.width, 10);
  if (!draft.column || !width || width <= 0) return null;
  const char = draft.char.trim();
  const expression = char
    ? `${draft.padType}(col("${draft.column}"), ${width}, "${char}") as "${draft.column}"`
    : `${draft.padType}(col("${draft.column}"), ${width}) as "${draft.column}"`;
  return {
    type: "map",
    params: { expression, overwrite: true, output: "" },
    alias: labels.pad[draft.padType],
  };
}

function buildPivot(
  draft: Extract<QuickDraft, { kind: "pivot" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (draft.values.length === 0) return null;

  const columnsExpr = draft.values
    .map((vc) => {
      const col = `"${vc.column}"`;
      if (vc.aggregation === "count") {
        return `count(col(${col})) as ${col}`;
      }
      return `${vc.aggregation}(col(${col})) as ${col}`;
    })
    .join(",");

  if (draft.columns.length === 0 && draft.groupBy.length === 0) {
    return {
      type: "agg",
      params: { expression: columnsExpr, output: "" },
      alias: labels.pivotAgg,
    };
  }

  const groupByExpr = draft.groupBy.map((col) => `"${col}"`).join(",");

  if (draft.columns.length === 0) {
    return {
      type: "groupby",
      params: { columns: groupByExpr, expression: columnsExpr, output: "" },
      alias: labels.pivotGroupby,
    };
  }

  return {
    type: "pivot",
    params: {
      columns: draft.columns.map((col) => `"${col}"`).join(","),
      expr: columnsExpr,
      groupby: groupByExpr || undefined,
      "column-sep": draft.columnSep || "_",
      output: "",
    },
    alias: labels.pivot,
  };
}

function buildWindow(
  draft: Extract<QuickDraft, { kind: "window" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  const entries = draft.entries.filter((e) => e.column.trim());
  if (entries.length === 0) return null;

  return {
    type: "window",
    params: {
      expression: entries
        .map((e) =>
          buildWindowExpression(e.column, e.func, e.alias, e.windowSize),
        )
        .join(", "),
      groupby: draft.groupBy.trim() || undefined,
      output: "",
    },
    alias: labels.window,
  };
}

function buildFill(
  draft: Extract<QuickDraft, { kind: "fill" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (!draft.column) return null;
  const params: Record<string, any> = {
    select: draft.column,
    output: "",
  };
  if (draft.mode === "value") {
    if (!draft.value) return null;
    params.value = draft.value;
  }
  return {
    type: "fill",
    params,
    alias: `${labels.fill} · ${draft.column}`,
  };
}

function buildGroupAggregate(
  draft: Extract<QuickDraft, { kind: "groupby" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (!draft.column) return null;
  if (draft.aggregate !== "count" && !draft.target) return null;
  const expression =
    draft.aggregate === "count"
      ? `count() as "count"`
      : `${draft.aggregate}(col("${draft.target}")) as "${draft.target}"`;
  return {
    type: "groupby",
    params: {
      columns: `"${draft.column}"`,
      expression,
      output: "",
    },
    alias: `${labels.groupAggregate} · ${draft.column}`,
  };
}

function buildTopRows(
  draft: Extract<QuickDraft, { kind: "top" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (!draft.column) return null;
  const limit = parseInt(draft.limit, 10);
  if (!Number.isFinite(limit) || limit <= 0) return null;
  return {
    type: "top",
    params: {
      column: draft.column,
      limit,
      reverse: draft.reverse,
      output: "",
    },
    alias: `${labels.topRows} · ${draft.column}`,
  };
}

function buildRenameColumn(
  draft: Extract<QuickDraft, { kind: "rename-column" }>,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  if (draft.headers.length === 0) return null;
  const names = draft.headers.map((_, index) =>
    (draft.names[index] ?? "").trim(),
  );
  // A comma would split the positional header list into two names.
  if (names.some((name) => !name || name.includes(","))) return null;
  if (new Set(names).size !== names.length) return null;
  if (names.every((name, index) => name === draft.headers[index])) return null;
  return {
    type: "rename",
    params: { columns: names.join(",") },
    alias: labels.renameColumn,
  };
}

/**
 * `xan dedup` guided mode: columns form the identity, `keep` picks which row of
 * each identity survives. `--external` is only compatible with keep-first, so
 * it is dropped for the other two modes even if the draft still carries it.
 */
function buildDedup(
  draft: Extract<QuickDraft, { kind: "dedup" }>,
  labels: QuickAliasLabels,
): QuickBuildResult {
  const params: Record<string, any> = {
    select: draft.columns.join(","),
  };
  if (draft.keep === "last") params["keep-last"] = true;
  if (draft.keep === "duplicates") params["keep-duplicates"] = true;
  if (draft.keep === "first" && draft.external) params.external = true;
  return { type: "dedup", params, alias: labels.dedup };
}

/**
 * Keep or drop the picked columns (`xan select` / `xan drop`). A selection is
 * required: an empty list would mean "no selection", which both commands reject.
 */
function buildColumnSelection(
  columns: string[],
  type: "select" | "drop",
  alias: string,
): QuickBuildResult | null {
  if (columns.length === 0) return null;
  return {
    type,
    params: { selection: columns.join(",") },
    alias,
  };
}

export function buildQuickCommand(
  draft: QuickDraft,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  return buildQuickCommandResult(draft, labels);
}

function buildQuickCommandResult(
  draft: QuickDraft,
  labels: QuickAliasLabels,
): QuickBuildResult | null {
  switch (draft.kind) {
    case "filter":
      return buildFilter(draft, labels);
    case "sort":
      if (draft.columns.length === 0) return null;
      return {
        type: "sort",
        params: {
          select: draft.columns.join(","),
          output: "",
          reverse: draft.order === "desc",
          numeric: draft.numeric,
        },
        alias: labels.sort,
      };
    case "replace":
      return buildReplace(draft, labels);
    case "pivot":
      return buildPivot(draft, labels);
    case "date":
      return buildDate(draft, labels);
    case "text-transform":
      return buildTextTransform(draft, labels);
    case "number-transform":
      return buildNumberTransform(draft, labels);
    case "slice":
      return buildSlice(draft, labels);
    case "pad":
      return buildPad(draft, labels);
    case "window":
      return buildWindow(draft, labels);
    case "fill":
      return buildFill(draft, labels);
    case "groupby":
      return buildGroupAggregate(draft, labels);
    case "top":
      return buildTopRows(draft, labels);
    case "rename-column":
      return buildRenameColumn(draft, labels);
    case "dedup":
      return buildDedup(draft, labels);
    case "select-columns":
      return buildColumnSelection(
        draft.columns,
        "select",
        labels.selectColumns,
      );
    case "drop-columns":
      return buildColumnSelection(draft.columns, "drop", labels.dropColumns);
    case "batch-search":
      return {
        type: "batch-search",
        params: draft.params,
        alias: labels.batchFilter,
      };
    default:
      return null;
  }
}
