// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and coordinates read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock canvas context methods are plain functions in tests.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import { REFUND_COLOR, drawRefundNodes } from "./refund";
import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";

class StubPath2D {
  public segments = 0;

  public moveTo(): void {
    this.segments += 1;
  }

  public lineTo(): void {
    this.segments += 1;
  }
}

function makeNode(id: number, x: number): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind: "normal",
    mastery_effects: [],
    name: `N${id}`,
    stats: [],
    x,
    y: 0,
  };
}

function makeCtx(): {
  readonly ctx: CanvasRenderingContext2D;
  readonly arcs: ReturnType<typeof vi.fn<() => void>>;
  readonly strokes: ReturnType<typeof vi.fn<() => void>>;
} {
  const arcs = vi.fn<() => void>();
  const strokes = vi.fn<() => void>();
  const noop = vi.fn<() => void>();
  const ctx = {
    arc: arcs,
    beginPath: noop,
    lineWidth: 0,
    restore: noop,
    save: noop,
    stroke: strokes,
    strokeStyle: "",
  } as unknown as CanvasRenderingContext2D;
  return { arcs, ctx, strokes };
}

describe(drawRefundNodes, () => {
  const nodes = [makeNode(1, 0), makeNode(2, 100), makeNode(3, 200)];
  const graph: TreeGraphView = {
    edges: [
      [1, 2],
      [2, 3],
    ],
    nodes,
    version: "test",
  };
  const nodeById = new Map(nodes.map((node) => [node.id, node]));
  const base = {
    allocated: new Set([1, 2, 3]),
    graph,
    nodeById,
    size: { height: 400, width: 600 },
    view: { offsetX: 50, offsetY: 200, scale: 1 },
  };

  it("does nothing when the refund set is empty", () => {
    const { arcs, ctx, strokes } = makeCtx();
    drawRefundNodes(ctx, { ...base, refund: new Set() });
    expect(arcs).not.toHaveBeenCalled();
    expect(strokes).not.toHaveBeenCalled();
  });

  it("draws refund rings and branch edges for every node to be refunded", () => {
    vi.stubGlobal("Path2D", StubPath2D);
    const { arcs, ctx, strokes } = makeCtx();
    drawRefundNodes(ctx, { ...base, refund: new Set([2, 3]) });
    expect(arcs).toHaveBeenCalledTimes(2);
    expect(strokes).toHaveBeenCalledTimes(3);
    expect(ctx.strokeStyle).toBe(REFUND_COLOR);
    vi.unstubAllGlobals();
  });
});
