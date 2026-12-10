import type { CommandDialogType, QuickActionKind } from "@/types/dialog";

/**
 * The 16 operations the simple picker offers (design 089). All but DuckDB
 * reuse the guided quick actions; DuckDB opens the full parameter form.
 */
export type SimpleOperationGroup = "rows" | "arrange" | "columns" | "content" | "query";

export type SimpleOperationAction =
  | { kind: "quick"; quick: QuickActionKind }
  | {
      kind: "command";
      command: CommandDialogType;
      params: Record<string, unknown>;
    };

export type SimpleOperation = {
  id: string;
  group: SimpleOperationGroup;
  labelKey:
    | "simpleOpFilter"
    | "simpleOpDedup"
    | "simpleOpSort"
    | "simpleOpGroup"
    | "simpleOpPivot"
    | "simpleOpWindow"
    | "simpleOpSelect"
    | "simpleOpDrop"
    | "simpleOpRename"
    | "simpleOpReplace"
    | "simpleOpText"
    | "simpleOpDate"
    | "simpleOpNumber"
    | "simpleOpPad"
    | "simpleOpDuckdb"
    | "simpleOpFill";
  descKey:
    | "simpleOpFilterDesc"
    | "simpleOpDedupDesc"
    | "simpleOpSortDesc"
    | "simpleOpGroupDesc"
    | "simpleOpPivotDesc"
    | "simpleOpWindowDesc"
    | "simpleOpSelectDesc"
    | "simpleOpDropDesc"
    | "simpleOpRenameDesc"
    | "simpleOpReplaceDesc"
    | "simpleOpTextDesc"
    | "simpleOpDateDesc"
    | "simpleOpNumberDesc"
    | "simpleOpPadDesc"
    | "simpleOpDuckdbDesc"
    | "simpleOpFillDesc";
  action: SimpleOperationAction;
};

export const SIMPLE_OPERATIONS: SimpleOperation[] = [
  {
    id: "filter",
    group: "rows",
    labelKey: "simpleOpFilter",
    descKey: "simpleOpFilterDesc",
    action: { kind: "quick", quick: "filter" },
  },
  {
    id: "dedup",
    group: "rows",
    labelKey: "simpleOpDedup",
    descKey: "simpleOpDedupDesc",
    action: { kind: "quick", quick: "dedup" },
  },
  {
    id: "sort",
    group: "arrange",
    labelKey: "simpleOpSort",
    descKey: "simpleOpSortDesc",
    action: { kind: "quick", quick: "sort" },
  },
  {
    id: "group",
    group: "arrange",
    labelKey: "simpleOpGroup",
    descKey: "simpleOpGroupDesc",
    action: { kind: "quick", quick: "groupby" },
  },
  {
    id: "pivot",
    group: "arrange",
    labelKey: "simpleOpPivot",
    descKey: "simpleOpPivotDesc",
    action: { kind: "quick", quick: "pivot" },
  },
  {
    id: "window",
    group: "arrange",
    labelKey: "simpleOpWindow",
    descKey: "simpleOpWindowDesc",
    action: { kind: "quick", quick: "window" },
  },
  {
    id: "select",
    group: "columns",
    labelKey: "simpleOpSelect",
    descKey: "simpleOpSelectDesc",
    action: { kind: "quick", quick: "select-columns" },
  },
  {
    id: "drop",
    group: "columns",
    labelKey: "simpleOpDrop",
    descKey: "simpleOpDropDesc",
    action: { kind: "quick", quick: "drop-columns" },
  },
  {
    id: "rename",
    group: "columns",
    labelKey: "simpleOpRename",
    descKey: "simpleOpRenameDesc",
    action: { kind: "quick", quick: "rename-column" },
  },
  {
    id: "replace",
    group: "content",
    labelKey: "simpleOpReplace",
    descKey: "simpleOpReplaceDesc",
    action: { kind: "quick", quick: "replace" },
  },
  {
    id: "text",
    group: "content",
    labelKey: "simpleOpText",
    descKey: "simpleOpTextDesc",
    action: { kind: "quick", quick: "text-transform" },
  },
  {
    id: "date",
    group: "content",
    labelKey: "simpleOpDate",
    descKey: "simpleOpDateDesc",
    action: { kind: "quick", quick: "date" },
  },
  {
    id: "number",
    group: "content",
    labelKey: "simpleOpNumber",
    descKey: "simpleOpNumberDesc",
    action: { kind: "quick", quick: "number-transform" },
  },
  {
    id: "pad",
    group: "content",
    labelKey: "simpleOpPad",
    descKey: "simpleOpPadDesc",
    action: { kind: "quick", quick: "pad" },
  },
  {
    id: "fill",
    group: "content",
    labelKey: "simpleOpFill",
    descKey: "simpleOpFillDesc",
    action: { kind: "quick", quick: "fill" },
  },
  {
    id: "duckdb",
    group: "query",
    labelKey: "simpleOpDuckdb",
    descKey: "simpleOpDuckdbDesc",
    action: { kind: "command", command: "duckdb", params: {} },
  },
];

export const SIMPLE_OPERATION_GROUP_ORDER: SimpleOperationGroup[] = [
  "rows",
  "arrange",
  "columns",
  "content",
  "query",
];