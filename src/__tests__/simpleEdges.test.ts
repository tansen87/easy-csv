import { describe, expect, it } from "vitest";

import { buildExecutionBranches } from "@/hooks/execution/buildBranches";
import {
  buildSimpleEdges,
  isSimpleChain,
  isSimpleChainPrefix,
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
});