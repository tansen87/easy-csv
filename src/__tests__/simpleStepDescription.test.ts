import { describe, expect, it } from "vitest";

import type { PipelineStep } from "@/types/xan";
import { describeSimpleStep } from "@/modules/simple-mode/lib/describeStep";

function step(
  id: string,
  parameters: Record<string, unknown>,
  alias?: string,
): PipelineStep {
  return {
    id: `${id}-1`,
    command: { id, name: id } as any,
    parameters,
    alias,
  };
}

describe("describeSimpleStep", () => {
  it("reads the numeric filter expression", () => {
    expect(
      describeSimpleStep(
        step("filter", { expression: 'col("金额") > 1000', parallel: false }),
      ),
    ).toEqual({ verb: "search", detail: "金额 > 1000" });
  });

  it("turns search flags into readable filter details", () => {
    expect(
      describeSimpleStep(
        step("search", { select: "状态", empty: true }),
      ),
    ).toEqual({ verb: "search", detail: "状态 = ∅" });
    expect(
      describeSimpleStep(
        step("search", {
          select: "城市",
          exact: true,
          pattern: "上海",
          "invert-match": true,
        }),
      ),
    ).toEqual({ verb: "search", detail: "城市 ≠ 上海" });
  });

  it("keeps the sort columns and direction apart", () => {
    expect(
      describeSimpleStep(
        step("sort", { select: '"金额","数量"', reverse: true }),
      ),
    ).toEqual({ verb: "sort", detail: "金额, 数量", order: "desc" });
    expect(describeSimpleStep(step("sort", { columns: '"金额"' }))).toEqual({
      verb: "sort",
      detail: "金额",
      order: "asc",
    });
    // A stale boolean `columns` default must not leak into the label.
    expect(
      describeSimpleStep(step("sort", { select: "金额", columns: false })),
    ).toEqual({ verb: "sort", detail: "金额", order: "asc" });
    expect(
      describeSimpleStep(
        step("sort", { select: "金额", reverse: true, numeric: true }),
      ),
    ).toEqual({
      verb: "sort",
      detail: "金额",
      order: "desc",
      numeric: true,
    });
  });

  it("marks a dedup over every column", () => {
    expect(describeSimpleStep(step("dedup", { select: "" }))).toEqual({
      verb: "dedup",
      detail: "",
      all: true,
    });
  });

  it("summarises a groupby", () => {
    expect(
      describeSimpleStep(
        step("groupby", {
          columns: "城市",
          expression: 'count() as "订单数",sum(col("金额")) as "金额合计"',
        }),
      ),
    ).toEqual({ verb: "group", detail: "城市 · 订单数" });
  });

  it("reads fill targets and fixed values", () => {
    expect(describeSimpleStep(step("fill", { select: "city" }))).toEqual({
      verb: "fill",
      detail: "city",
    });
    expect(
      describeSimpleStep(step("fill", { select: "city", value: "n/a" })),
    ).toEqual({ verb: "fill", detail: "city = n/a" });
  });

  it("reads each date column with its own formats", () => {
    const dateStep: PipelineStep = {
      ...step("map", {
        expression:
          'strftime(datetime(col("date"), "%Y%m%d"), "%d/%m/%Y") as "date", strftime(datetime(col("amount"), "%d/%m/%Y"), "%Y-%m-%d") as "amount"',
      }),
      simpleDraft: {
        kind: "date",
        columns: [
          {
            column: "date",
            inputFormat: "%Y%m%d",
            outputFormat: "%d/%m/%Y",
          },
          {
            column: "amount",
            inputFormat: "%d/%m/%Y",
            outputFormat: "%Y-%m-%d",
          },
        ],
      },
    };

    expect(describeSimpleStep(dateStep)).toEqual({
      verb: "date",
      detail:
        "date · YYYYMMDD → DD/MM/YYYY; amount · DD/MM/YYYY → YYYY-MM-DD",
    });
  });

  it("falls back to the alias for an unknown command", () => {
    expect(describeSimpleStep(step("join", {}, "合并订单表"))).toEqual({
      verb: "other",
      detail: "合并订单表",
    });
  });
});