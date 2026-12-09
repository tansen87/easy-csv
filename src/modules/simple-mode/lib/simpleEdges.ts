import type { PipelineEdge, PipelineStep } from "@/types/xan";

/** Input-table node id used by the advanced canvas. */
export const SIMPLE_INPUT_NODE_ID = "table-node";

/**
 * Simple mode edits exactly one straight pipeline: the first step hangs off
 * the input table and every later step follows the previous one.
 *
 * Edges sourced from `table-node` do not create an execution dependency
 * (design 086), so the run still has a single root at the first step.
 */
export function buildSimpleEdges(steps: PipelineStep[]): PipelineEdge[] {
  return steps.map((step, index) => {
    const source =
      index === 0 ? SIMPLE_INPUT_NODE_ID : steps[index - 1].id;
    return {
      id: `e-${source}-${step.id}`,
      source,
      target: step.id,
    };
  });
}

/**
 * True when `edges` already is exactly the linear chain for `steps`.
 * Used by the simple-mode repair path to avoid rewriting (and re-rendering)
 * a pipeline that is already wired correctly.
 */
export function isSimpleChain(
  steps: PipelineStep[],
  edges: PipelineEdge[],
): boolean {
  const chain = buildSimpleEdges(steps);
  if (edges.length !== chain.length) return false;
  return chain.every(
    (edge, index) =>
      edges[index].source === edge.source &&
      edges[index].target === edge.target,
  );
}

/**
 * True when every edge is the next consecutive link of the simple chain.
 * An empty list counts as a prefix. This lets simple mode finish an old
 * partially-wired pipeline without touching a deliberately branched graph
 * (whose next edge jumps somewhere else).
 */
export function isSimpleChainPrefix(
  steps: PipelineStep[],
  edges: PipelineEdge[],
): boolean {
  const chain = buildSimpleEdges(steps);
  if (edges.length > chain.length) return false;
  return edges.every((edge, index) => {
    const expected = chain[index];
    return (
      !!expected &&
      edge.source === expected.source &&
      edge.target === expected.target
    );
  });
}