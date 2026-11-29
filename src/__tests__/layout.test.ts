import { describe, it, expect } from "vitest";
import { Position } from "reactflow";
import {
  resolveHandles,
  handleAnchor,
  getEdgeEndpoints,
  pickStartHandle,
  buildConnectPreviewPath,
  transformBezierPath,
  sideToPosition,
  oppositePosition,
  estimateStepHeight,
  getLayoutedElements,
} from "@/modules/pipeline/lib/layout";
import type { PipelineStep } from "@/types/xan";

function node(_id: string, x: number, y: number, width = 220, height = 90) {
  return { position: { x, y }, width, height };
}

describe("resolveHandles", () => {
  it("connects right→left when target is horizontally to the right", () => {
    const { sourceHandle, targetHandle } = resolveHandles(
      "a",
      "b",
      node("a", 0, 0),
      node("b", 300, 0),
    );
    expect(sourceHandle).toBe("right-source");
    expect(targetHandle).toBe("left-target");
  });

  it("connects left→right when target is horizontally to the left", () => {
    const { sourceHandle, targetHandle } = resolveHandles(
      "a",
      "b",
      node("a", 300, 0),
      node("b", 0, 0),
    );
    expect(sourceHandle).toBe("left-source");
    expect(targetHandle).toBe("right-target");
  });

  it("connects bottom→top when target is vertically below", () => {
    const { sourceHandle, targetHandle } = resolveHandles(
      "a",
      "b",
      node("a", 0, 0),
      node("b", 0, 300),
    );
    expect(sourceHandle).toBe("bottom-source");
    expect(targetHandle).toBe("top-target");
  });

  it("connects top→bottom when target is vertically above", () => {
    const { sourceHandle, targetHandle } = resolveHandles(
      "a",
      "b",
      node("a", 0, 300),
      node("b", 0, 0),
    );
    expect(sourceHandle).toBe("top-source");
    expect(targetHandle).toBe("bottom-target");
  });

  it("prefers vertical connection on a diagonal layout", () => {
    const { sourceHandle, targetHandle } = resolveHandles(
      "a",
      "b",
      node("a", 0, 0),
      node("b", 100, 300),
    );
    expect(sourceHandle).toBe("bottom-source");
    expect(targetHandle).toBe("top-target");
  });

  it("uses table- prefix for the table-node", () => {
    const { sourceHandle, targetHandle } = resolveHandles(
      "table-node",
      "b",
      node("table-node", 0, 0),
      node("b", 300, 0),
    );
    expect(sourceHandle).toBe("table-right-source");
    expect(targetHandle).toBe("left-target");

    const vertical = resolveHandles(
      "a",
      "table-node",
      node("a", 0, 0),
      node("table-node", 0, 300),
    );
    expect(vertical.sourceHandle).toBe("bottom-source");
    expect(vertical.targetHandle).toBe("table-top-target");
  });

  it("accounts for node centers when sizes differ", () => {
    // 源节点很宽(500):左上角在目标左侧,但中心已落在目标右侧 → 走 left→right
    const wide = node("a", 0, 0, 500, 100);
    const { sourceHandle, targetHandle } = resolveHandles(
      "a",
      "b",
      wide,
      node("b", 150, 0, 40, 90),
    );
    expect(sourceHandle).toBe("left-source");
    expect(targetHandle).toBe("right-target");
  });

  it("falls back to right→left when positions are unknown", () => {
    const { sourceHandle, targetHandle } = resolveHandles("a", "b");
    expect(sourceHandle).toBe("right-source");
    expect(targetHandle).toBe("left-target");
  });
});

describe("handleAnchor", () => {
  const rect = { x: 100, y: 200, width: 200, height: 100 };

  it("returns the left edge midpoint for left handles", () => {
    expect(handleAnchor(rect, "left-source")).toEqual({ x: 100, y: 250 });
  });

  it("returns the right edge midpoint for right handles", () => {
    expect(handleAnchor(rect, "right-target")).toEqual({ x: 300, y: 250 });
  });

  it("returns the top edge midpoint for top handles", () => {
    expect(handleAnchor(rect, "top-source")).toEqual({ x: 200, y: 200 });
  });

  it("returns the bottom edge midpoint for bottom handles", () => {
    expect(handleAnchor(rect, "bottom-target")).toEqual({ x: 200, y: 300 });
  });
});

describe("getEdgeEndpoints", () => {
  it("uses vertical endpoints for a vertical edge", () => {
    const source = { x: 0, y: 0, width: 220, height: 90 };
    const target = { x: 0, y: 300, width: 220, height: 90 };
    const { start, end } = getEdgeEndpoints("a", "b", source, target);
    expect(start).toEqual({ x: 110, y: 90 });
    expect(end).toEqual({ x: 110, y: 300 });
  });

  it("uses horizontal endpoints for a horizontal edge", () => {
    const source = { x: 0, y: 0, width: 220, height: 90 };
    const target = { x: 300, y: 0, width: 220, height: 90 };
    const { start, end } = getEdgeEndpoints("a", "b", source, target);
    expect(start).toEqual({ x: 220, y: 45 });
    expect(end).toEqual({ x: 300, y: 45 });
  });
});

describe("sideToPosition", () => {
  it("maps handle names to React Flow positions", () => {
    expect(sideToPosition("left-source")).toBe(Position.Left);
    expect(sideToPosition("table-right-target")).toBe(Position.Right);
    expect(sideToPosition("top-source")).toBe(Position.Top);
    expect(sideToPosition("bottom-target")).toBe(Position.Bottom);
  });
});

describe("oppositePosition", () => {
  it("returns the mirrored side", () => {
    expect(oppositePosition(Position.Left)).toBe(Position.Right);
    expect(oppositePosition(Position.Right)).toBe(Position.Left);
    expect(oppositePosition(Position.Top)).toBe(Position.Bottom);
    expect(oppositePosition(Position.Bottom)).toBe(Position.Top);
  });
});

describe("pickStartHandle", () => {
  const rect = { x: 0, y: 0, width: 220, height: 90 };

  it("defaults to right-source while the cursor is inside the node", () => {
    expect(pickStartHandle("a", rect, { x: 110, y: 45 })).toBe("right-source");
  });

  it("picks bottom-source when the cursor is below the node", () => {
    expect(pickStartHandle("a", rect, { x: 110, y: 300 })).toBe(
      "bottom-source",
    );
  });

  it("picks top-source when the cursor is above the node", () => {
    expect(pickStartHandle("a", rect, { x: 110, y: -100 })).toBe("top-source");
  });

  it("picks right-source when the cursor is to the right", () => {
    expect(pickStartHandle("a", rect, { x: 400, y: 45 })).toBe("right-source");
  });

  it("picks left-source when the cursor is to the left", () => {
    expect(pickStartHandle("a", rect, { x: -300, y: 45 })).toBe("left-source");
  });

  it("keeps the table- prefix for the table node", () => {
    expect(pickStartHandle("table-node", rect, { x: 110, y: 300 })).toBe(
      "table-bottom-source",
    );
  });
});

describe("buildConnectPreviewPath", () => {
  const sourceRect = { x: 0, y: 0, width: 220, height: 90 };

  it("builds a bezier from the source anchor to a free cursor", () => {
    const { d, sourceAnchor, targetAnchor } = buildConnectPreviewPath({
      sourceId: "a",
      sourceRect,
      sourceHandle: "right-source",
      cursor: { x: 500, y: 45 },
    });
    expect(d).toMatch(/^M[\d.]+,[\d.]+ C[\d.]+,[\d.]+ [\d.]+,[\d.]+ [\d.]+,[\d.]+$/);
    expect(sourceAnchor).toEqual({ x: 220, y: 45 });
    expect(targetAnchor).toEqual({ x: 500, y: 45 });
  });

  it("snaps to the target node anchors when hovering a target", () => {
    const targetRect = { x: 0, y: 300, width: 220, height: 90 };
    const { d, sourceAnchor, targetAnchor } = buildConnectPreviewPath({
      sourceId: "a",
      sourceRect,
      sourceHandle: "right-source",
      cursor: { x: 500, y: 400 },
      target: { id: "b", rect: targetRect },
    });
    // 垂直排布 → 底部→顶部,锚点吸附到真实边上
    expect(sourceAnchor).toEqual({ x: 110, y: 90 });
    expect(targetAnchor).toEqual({ x: 110, y: 300 });
    expect(d).toMatch(/^M[\d.]+,[\d.]+ C/);
  });

  it("resolves handles from the target node, ignoring the initial sourceHandle", () => {
    const targetRect = { x: 300, y: 0, width: 220, height: 90 };
    const { sourceAnchor, targetAnchor } = buildConnectPreviewPath({
      sourceId: "a",
      sourceRect,
      sourceHandle: "top-source",
      cursor: { x: 500, y: 45 },
      target: { id: "b", rect: targetRect },
    });
    expect(sourceAnchor).toEqual({ x: 220, y: 45 });
    expect(targetAnchor).toEqual({ x: 300, y: 45 });
  });
});

describe("transformBezierPath", () => {
  it("maps every bezier point through the affine transform", () => {
    const d = "M0,0 C10,0 20,0 30,0";
    const out = transformBezierPath(d, (p) => ({
      x: p.x + 100,
      y: p.y * 2,
    }));
    expect(out).toBe("M100,0 C110,0 120,0 130,0");
  });

  it("returns the input unchanged for unexpected formats", () => {
    const d = "M0,0 L1,1";
    expect(transformBezierPath(d, (p) => p)).toBe(d);
  });
});

/* Design 087 §8: two steps must never land on top of each other. The old grid
   stepped columns by exactly the card width and rows by 75 while cards are
   85-125 tall, so the third step overlapped the second. */
describe("step placement", () => {
  const noop = () => {};
  const GAP_X = 32;
  const GAP_Y = 18;

  const step = (id: string, parameters: Record<string, unknown> = {}) =>
    ({
      id,
      command: { id: "dedup", name: "dedup" },
      parameters,
    }) as unknown as PipelineStep;

  const layout = (steps: PipelineStep[]) =>
    getLayoutedElements(
      true,
      steps,
      [],
      [],
      {},
      noop,
      noop,
      noop,
      noop,
      noop,
      noop,
      noop,
      undefined,
      [],
      undefined,
      null,
      noop,
      false,
    ).nodes;

  const box = (n: { position: { x: number; y: number } }, h: number) => ({
    x: n.position.x,
    y: n.position.y,
    w: 220,
    h,
  });

  it("estimates a taller card as parameters pile up", () => {
    expect(estimateStepHeight(step("a"))).toBe(66);
    // Two chips share a row; the third starts a new one.
    expect(estimateStepHeight(step("a", { a: 1, b: 2 }))).toBe(66);
    expect(estimateStepHeight(step("a", { a: 1, b: 2, c: 3 }))).toBe(86);
    expect(estimateStepHeight(step("a", { a: 1, b: 2, c: 3, d: 4, e: 5 }))).toBe(106);
    // Off flags draw no chip, so they must not inflate the box.
    expect(estimateStepHeight(step("a", { flag: false }))).toBe(66);
  });

  it("leaves a vertical gap between stacked steps, whatever their height", () => {
    const steps = [step("a", { x: 1 }), step("b", { a: 1, b: 2, c: 3, d: 4 })];
    const nodes = layout(steps);
    const a = box(nodes[1], computeH(steps[0]));
    const b = box(nodes[2], computeH(steps[1]));
    expect(a.x).toBe(b.x);
    expect(b.y - (a.y + a.h)).toBeGreaterThanOrEqual(GAP_Y);
  });

  it("never overlaps two steps packed into neighbouring columns", () => {
    // Six one-line cards: the sixth starts a second column.
    const steps = Array.from({ length: 6 }, (_, i) => step(`s${i}`));
    const nodes = layout(steps).slice(1);
    for (let i = 0; i < nodes.length; i++) {
      for (let j = i + 1; j < nodes.length; j++) {
        const a = box(nodes[i], computeH(steps[i]));
        const b = box(nodes[j], computeH(steps[j]));
        const apartX = b.x - (a.x + a.w) >= GAP_X || a.x - (b.x + b.w) >= GAP_X;
        const apartY = b.y - (a.y + a.h) >= GAP_Y || a.y - (b.y + b.h) >= GAP_Y;
        expect(apartX || apartY).toBe(true);
      }
    }
  });

  it("offers a new step a slot below cards that are already on screen", () => {
    // The canvas feeds live positions back in (usePipelineLayout); a third step
    // added afterwards must not be handed the first card's slot again.
    const placed = [
      { ...step("a", { x: 1 }), position: { x: 64, y: 0 } },
      { ...step("b", { x: 1 }), position: { x: 64, y: 84 } },
      step("c", { x: 1 }),
    ];
    const nodes = layout(placed);
    const c = nodes[3].position;
    expect(c.x).toBe(64);
    expect(c.y).toBeGreaterThanOrEqual(162); // 84 + 66 + 18 - 6 (estimate slack)
  });

  it("starts clear of the input table's right edge", () => {
    const nodes = layout([step("a")]);
    // Table defaults to x -500 with width 520, so its right edge is at 20.
    expect(nodes[1].position.x).toBeGreaterThanOrEqual(20 + 32);
  });

  function computeH(s: PipelineStep) {
    return estimateStepHeight(s);
  }
});
