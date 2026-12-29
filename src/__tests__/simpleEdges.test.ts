import { describe, expect, it } from "vitest";

import { buildExecutionBranches } from "@/hooks/execution/buildBranches";
import {
  buildSimpleEdges,
  insertStepAfter,
  isLinearChain,
  isSimpleChain,
  isSimpleChainPrefix,
  moveStepTo,
} from "@/modules/simple-mode/lib/simpleEdges";
import type { PipelineStep } from "@/types/xan";

function step(id: string): PipelineStep {
  return {
    id,
    command: { id: "filter", name: "filter" } as PipelineStep["command"],
    parameters: {},
  };
}

describe("simple-mode wiring (design 089)", () => {
  const steps = [step("a"), step("b"), step("c")];

  it("connects the steps into one chain from the input table", () => {
    expect(buildSimpleEdges(steps)).toEqual([
      { id: "e-table-node-a", source: "table-node", target: "a" },
      { id: "e-a-b", source: "a", target: "b" },
      { id: "e-b-c", source: "b", target: "c" },
    ]);
  });

  it("produces exactly one execution branch", () => {
    const branches = buildExecutionBranches(steps, buildSimpleEdges(steps));

    expect(branches).toHaveLength(1);
    expect(branches[0].map((s) => s.id)).toEqual(["a", "b", "c"]);
  });

  it("recognises a complete chain and a partial prefix", () => {
    const chain = buildSimpleEdges(steps);

    expect(isSimpleChain(steps, chain)).toBe(true);
    expect(isSimpleChainPrefix(steps, chain)).toBe(true);
    expect(isSimpleChain(steps, chain.slice(0, 2))).toBe(false);
    expect(isSimpleChainPrefix(steps, chain.slice(0, 2))).toBe(true);
    expect(isSimpleChainPrefix(steps, [])).toBe(true);
  });

  it("does not treat a branched advanced graph as a simple prefix", () => {
    const branch = [
      { id: "e-table-node-a", source: "table-node", target: "a" },
      { id: "e-a-b", source: "a", target: "b" },
      { id: "e-a-c", source: "a", target: "c" },
    ];

    expect(isSimpleChain(steps, branch)).toBe(false);
    expect(isSimpleChainPrefix(steps, branch)).toBe(false);
  });

  it("checks linear topology regardless of edge order or missing tail links", () => {
    const chain = buildSimpleEdges(steps);

    // Edge array order differs, but the graph is still the same straight chain.
    expect(isLinearChain(steps, [chain[1], chain[0], chain[2]])).toBe(true);
    // A step added in advanced mode without its incoming edge is still linear.
    expect(isLinearChain(steps, chain.slice(0, 2))).toBe(true);
    expect(isLinearChain(steps, [])).toBe(true);
    // Duplicate links or a branch/rewire are not linear.
    expect(isLinearChain(steps, [chain[0], chain[0], chain[1]])).toBe(false);
    expect(
      isLinearChain(steps, [
        chain[0],
        chain[1],
        { id: "e-a-c", source: "a", target: "c" },
      ]),
    ).toBe(false);
    expect(
      isLinearChain(steps, [
        { id: "e-table-node-b", source: "table-node", target: "b" },
      ]),
    ).toBe(false);
  });
});

describe("simple-mode step order", () => {
  const outputStep = (id: string): PipelineStep => ({
    id,
    command: { id: "output", name: "output" } as PipelineStep["command"],
    parameters: {},
  });

  it("inserts a step right after the requested step and keeps a straight chain", () => {
    const current = [step("a"), step("b"), step("c")];
    const inserted = insertStepAfter(current, step("x"), "a");

    expect(inserted.map((s) => s.id)).toEqual(["a", "x", "b", "c"]);
    expect(buildSimpleEdges(inserted)).toEqual([
      { id: "e-table-node-a", source: "table-node", target: "a" },
      { id: "e-a-x", source: "a", target: "x" },
      { id: "e-x-b", source: "x", target: "b" },
      { id: "e-b-c", source: "b", target: "c" },
    ]);
    expect(isSimpleChain(inserted, buildSimpleEdges(inserted))).toBe(true);
  });

  it("appends when the anchor is missing and pins output last", () => {
    const current = [step("a"), step("b")];

    expect(insertStepAfter(current, step("x")).map((s) => s.id)).toEqual([
      "a",
      "b",
      "x",
    ]);
    expect(
      insertStepAfter(current, step("x"), "missing").map((s) => s.id),
    ).toEqual(["a", "b", "x"]);

    const withOutput = [step("a"), outputStep("out"), step("b")];
    expect(
      insertStepAfter(withOutput, step("x"), "a").map((s) => s.id),
    ).toEqual(["a", "x", "b", "out"]);
  });

  it("moves steps, refuses to move output and skips no-op moves", () => {
    const current = [step("a"), step("b"), step("c")];

    expect(moveStepTo(current, 0, 2).map((s) => s.id)).toEqual(["b", "c", "a"]);
    expect(moveStepTo(current, 2, 0).map((s) => s.id)).toEqual(["c", "a", "b"]);
    expect(moveStepTo(current, 1, 1)).toBe(current);
    expect(moveStepTo(current, -1, 1)).toBe(current);
    expect(moveStepTo(current, 0, 5)).toBe(current);

    const withOutput = [step("a"), step("b"), outputStep("out")];
    expect(moveStepTo(withOutput, 2, 0)).toBe(withOutput);
    // Moving b down past output keeps output pinned, so the order is unchanged.
    expect(moveStepTo(withOutput, 1, 2)).toBe(withOutput);
    expect(moveStepTo(withOutput, 0, 1).map((s) => s.id)).toEqual([
      "b",
      "a",
      "out",
    ]);
  });
});