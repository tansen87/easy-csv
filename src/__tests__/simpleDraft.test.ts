import { describe, expect, it } from "vitest";

import { buildQuickCommand } from "@/modules/dialogs/quick/lib/buildQuickCommand";
import { draftFromStep } from "@/modules/simple-mode/lib/draftFromStep";
import type { QuickAliasLabels } from "@/modules/dialogs/quick/types";
import type { PipelineStep } from "@/types/xan";

const labels = {
  filterOperator: {
    equals: "=",
    not_equals: "≠",
    greater_than: ">",
    greater_or_equal: "≥",
    less_than: "<",
    less_or_equal: "≤",
    is_null: "空",
    is_not_null: "非空",
    regex: "正则",
  },
  sort: "Sort",
  replace: "Replace",
  date: "Date",
  textTransform: "Text",
  numberTransform: "Number",
  slice: { left: "Left" },
  pad: { pad: "Pad" },
  window: "Window",
  batchFilter: "Batch",
  pivotAgg: "Agg",
  pivotGroupby: "Group",
  pivot: "Pivot",
  fill: "Fill",
  groupAggregate: "Group",
  topRows: "Top",
  renameColumn: "Rename",
} as unknown as QuickAliasLabels;

function step(
  commandId: string,
  parameters: Record<string, unknown>,
): PipelineStep {
  return {
    id: "s1",
    command: { id: commandId, name: commandId } as PipelineStep["command"],
    parameters,
  };
}

describe("draftFromStep (design 089)", () => {
  it("turns a search step back into the guided filter draft", () => {
    const draft = draftFromStep(
      step("search", {
        select: "金额",
        exact: true,
        pattern: "1000",
        "add-pattern": ["2000"],
        "ignore-case": true,
      }),
    );

    expect(draft).toMatchObject({
      kind: "filter",
      mode: "text",
      column: "金额",
      textOperator: "equals",
      values: ["1000", "2000"],
      ignoreCase: true,
    });
  });

  it("keeps a regex search on the regex operator", () => {
    const draft = draftFromStep(
      step("search", {
        select: "city",
        pattern: "^上海",
        regex: true,
      }),
    );

    expect(draft).toMatchObject({
      kind: "filter",
      textOperator: "regex",
      values: ["^上海"],
    });
  });

  it("recovers the numeric filter and sort drafts", () => {
    expect(
      draftFromStep(
        step("filter", { expression: 'col("金额") >= 1000' }),
      ),
    ).toMatchObject({
      kind: "filter",
      mode: "number",
      column: "金额",
      numberOperator: "greater_or_equal",
      numberValue: "1000",
    });

    expect(
      draftFromStep(
        step("sort", { select: '"城市","金额"', reverse: true, numeric: true }),
      ),
    ).toMatchObject({
      kind: "sort",
      columns: ["城市", "金额"],
      order: "desc",
      numeric: true,
    });
  });

  it("round-trips a recovered filter through buildQuickCommand", () => {
    const original = step("search", {
      select: "name",
      exact: true,
      pattern: "Alice",
      "add-pattern": [],
      "ignore-case": false,
      "invert-match": false,
    });

    expect(buildQuickCommand(draftFromStep(original)!, labels)).toMatchObject({
      type: "search",
      params: {
        select: "name",
        exact: true,
        pattern: "Alice",
        "add-pattern": [],
        "ignore-case": false,
        "invert-match": false,
      },
    });
  });

  it("recovers a dedup step with its keep mode", () => {
    const draft = draftFromStep(
      step("dedup", { select: '"城市"', "keep-last": true }),
    );

    expect(draft).toMatchObject({
      kind: "dedup",
      columns: ["城市"],
      keep: "last",
      external: false,
    });
    expect(buildQuickCommand(draft!, labels)).toMatchObject({
      type: "dedup",
      params: { select: "城市", "keep-last": true },
    });
  });

  it("recovers a keep-columns step", () => {
    const draft = draftFromStep(
      step("select", { selection: '"城市","金额"' }),
    );

    expect(draft).toMatchObject({
      kind: "select-columns",
      columns: ["城市", "金额"],
    });
    expect(buildQuickCommand(draft!, labels)).toMatchObject({
      type: "select",
      params: { selection: "城市,金额" },
    });
  });

  it("recovers a drop-columns step", () => {
    const draft = draftFromStep(step("drop", { selection: "备注" }));

    expect(draft).toMatchObject({
      kind: "drop-columns",
      columns: ["备注"],
    });
    expect(buildQuickCommand(draft!, labels)).toMatchObject({
      type: "drop",
      params: { selection: "备注" },
    });
  });

  it("never combines the on-disk index with last / duplicates", () => {
    expect(
      buildQuickCommand(
        { kind: "dedup", columns: [], keep: "duplicates", external: true },
        labels,
      ),
    ).toMatchObject({
      type: "dedup",
      params: { select: "", "keep-duplicates": true },
    });

    const last = buildQuickCommand(
      { kind: "dedup", columns: ["城市"], keep: "last", external: true },
      labels,
    );
    expect(last?.params).not.toHaveProperty("external");
  });
});