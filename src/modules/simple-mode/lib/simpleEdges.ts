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

/**
 * Topology-based check for a straight chain: ignores edge array order and
 * tolerates missing trailing links (a step added in advanced mode before it
 * was wired). Every existing edge must be a distinct link of the chain built
 * for `steps`; any branch or rewired edge is rejected.
 */
export function isLinearChain(
  steps: PipelineStep[],
  edges: PipelineEdge[],
): boolean {
  const chain = buildSimpleEdges(steps);
  const expected = new Set(chain.map((edge) => `${edge.source}\0${edge.target}`));
  const seen = new Set<string>();
  for (const edge of edges) {
    const key = `${edge.source}\0${edge.target}`;
    if (!expected.has(key) || seen.has(key)) return false;
    seen.add(key);
  }
  return true;
}

const isOutputStep = (step: PipelineStep) => step.command?.id === "output";

/** Output is terminal: keep any output step at the end of the linear chain. */
function pinOutputLast(steps: PipelineStep[]): PipelineStep[] {
  const regular = steps.filter((step) => !isOutputStep(step));
  const output = steps.filter(isOutputStep);
  return output.length > 0 ? [...regular, ...output] : steps;
}

/**
 * Insert a step after `afterStepId` (or at the end when it is absent/unknown).
 * Used by simple mode so "add after this step" lands at the requested index;
 * output stays pinned at the end.
 */
export function insertStepAfter(
  steps: PipelineStep[],
  step: PipelineStep,
  afterStepId?: string,
): PipelineStep[] {
  const index = afterStepId
    ? steps.findIndex((candidate) => candidate.id === afterStepId)
    : -1;
  const at = index >= 0 ? index + 1 : steps.length;
  const next = [...steps.slice(0, at), step, ...steps.slice(at)];
  return pinOutputLast(next);
}

/**
 * Move a step to another index. Output cannot be moved and stays pinned last;
 * returns the original array when the order would not change, so callers can
 * skip committing a no-op.
 */
export function moveStepTo(
  steps: PipelineStep[],
  fromIndex: number,
  toIndex: number,
): PipelineStep[] {
  if (
    fromIndex < 0 ||
    fromIndex >= steps.length ||
    toIndex < 0 ||
    toIndex >= steps.length ||
    fromIndex === toIndex
  ) {
    return steps;
  }
  const moving = steps[fromIndex];
  if (isOutputStep(moving)) return steps;

  const next = [...steps];
  next.splice(fromIndex, 1);
  next.splice(toIndex, 0, moving);
  const pinned = pinOutputLast(next);
  const unchanged = pinned.every((step, index) => step.id === steps[index]?.id);
  return unchanged ? steps : pinned;
}