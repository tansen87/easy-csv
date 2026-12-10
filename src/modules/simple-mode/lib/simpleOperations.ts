import type { CommandDialogType, QuickActionKind } from "@/types/dialog";

/**
 * The 15 operations the simple picker offers (design 089). Fourteen reuse the
 * guided quick actions; map has no guided draft yet, so it opens the existing
 * command parameter panel instead.
 */
export type SimpleOperationGroup = "rows" | "arrange" | "columns" | "content";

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
    | "simpleOpMap"
    | "simpleOpReplace"
    | "simpleOpText"
    | "simpleOpDate"
    | "simpleOpNumber"
    | "simpleOpPad";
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
    | "simpleOpMapDesc"
    | "simpleOpReplaceDesc"
    | "simpleOpTextDesc"
    | "simpleOpDateDesc"
    | "simpleOpNumberDesc"
    | "simpleOpPadDesc";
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
    id: "map",
    group: "columns",
    labelKey: "simpleOpMap",
    descKey: "simpleOpMapDesc",
    action: {
      kind: "command",
      command: "map",
      params: { expression: "", output: "" },
    },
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
];

export const SIMPLE_OPERATION_GROUP_ORDER: SimpleOperationGroup[] = [
  "rows",
  "arrange",
  "columns",
  "content",
];