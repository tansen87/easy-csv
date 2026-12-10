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
    ).toEqual({ verb: "filter", detail: "金额 > 1000" });
  });

  it("turns search flags into readable filter details", () => {
    expect(
      describeSimpleStep(
        step("search", { select: "状态", empty: true }),
      ),
    ).toEqual({ verb: "filter", detail: "状态 = ∅" });
    expect(
      describeSimpleStep(
        step("search", {
          select: "城市",
          exact: true,
          pattern: "上海",
          "invert-match": true,
        }),
      ),
    ).toEqual({ verb: "filter", detail: "城市 ≠ 上海" });
  });

  it("keeps sort direction and column list", () => {
    expect(
      describeSimpleStep(
        step("sort", { columns: '"金额","数量"', reverse: true }),
      ),
    ).toEqual({ verb: "sort", detail: "金额, 数量 ↓" });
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

  it("recognises the map-backed operations by their expression", () => {
    expect(
      describeSimpleStep(
        step("map", {
          expression: 'replace(col("城市"), "沪", "上海") as "城市"',
        }),
      ).verb,
    ).toBe("replace");
    expect(
      describeSimpleStep(
        step("map", {
          expression: 'strftime(datetime(col("日期"), "%Y-%m-%d"), "%Y-%m")',
        }),
      ),
    ).toEqual({ verb: "date", detail: "日期" });
    expect(
      describeSimpleStep(
        step("transform", {
          expression:
            'col("城市").lower() as "城市", col("品类").trim() as "品类"',
        }),
      ),
    ).toEqual({ verb: "text", detail: "城市, 品类" });
    expect(
      describeSimpleStep(
        step("map", { expression: 'abs(col("金额")) as "金额"' }),
      ),
    ).toEqual({ verb: "number", detail: "金额" });
  });

  it("describes a row slice and a top-N", () => {
    expect(describeSimpleStep(step("slice", { last: "100" }))).toEqual({
      verb: "slice",
      detail: "last 100",
    });
    expect(describeSimpleStep(step("top", { column: "金额", limit: 5 }))).toEqual(
      { verb: "slice", detail: "金额 ↓ 5" },
    );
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

  it("falls back to the alias for an unknown command", () => {
    expect(describeSimpleStep(step("join", {}, "合并订单表"))).toEqual({
      verb: "other",
      detail: "合并订单表",
    });
  });
});