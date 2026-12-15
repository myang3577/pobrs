// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and coordinates read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock canvas context methods are plain functions in tests.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import { COMPARE_COLORS, REFUND_COLOR, drawRefundNodes, drawSpecCompare } from "./refund";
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
    granted_skills: [],
    id,
    kind: "normal",
    mastery_effects: [],
    name: `N${id}`,
    stats: [],
    unsupported_lines: [],
    x,
    y: 0,
  };
}

function makeCtx(): {
  readonly ctx: CanvasRenderingContext2D;
  readonly arcs: ReturnType<typeof vi.fn<() => void>>;
  readonly strokes: ReturnType<typeof vi.fn<() => void>>;
  readonly dashes: ReturnType<typeof vi.fn<(segments: readonly number[]) => void>>;
  readonly strokeColors: string[];
} {
  const arcs = vi.fn<() => void>();
  const strokeColors: string[] = [];
  const dashes = vi.fn<(segments: readonly number[]) => void>();
  const noop = vi.fn<() => void>();
  const ctxObj = {
    arc: arcs,
    beginPath: noop,
    lineWidth: 0,
    restore: noop,
    save: noop,
    setLineDash: dashes,
    stroke: vi.fn<() => void>(),
    strokeStyle: "",
  };
  ctxObj.stroke.mockImplementation(() => {
    strokeColors.push(ctxObj.strokeStyle);
  });
  return {
    arcs,
    ctx: ctxObj as unknown as CanvasRenderingContext2D,
    dashes,
    strokeColors,
    strokes: ctxObj.stroke,
  };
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

  it("draws no ring or edge for a locked node, which upstream does not draw", () => {
    vi.stubGlobal("Path2D", StubPath2D);
    const { arcs, ctx, strokes } = makeCtx();
    drawRefundNodes(ctx, { ...base, locked: new Set([3]), refund: new Set([2, 3]) });
    // The ring of 2 and the edge 1-2. The ring of 3 and the edge 2-3 do not draw.
    expect([arcs.mock.calls.length, strokes.mock.calls.length]).toStrictEqual([1, 2]);
    vi.unstubAllGlobals();
  });

  it("does not draw refund edges across ascendancy boundaries", () => {
    vi.stubGlobal("Path2D", StubPath2D);
    const ascNode: TreeNodeView = {
      ...makeNode(4, 300),
      ascendancy: true,
      ascendancy_name: "Juggernaut",
    };
    const mixedNodes = [...nodes, ascNode];
    const mixedGraph: TreeGraphView = {
      edges: [[1, 4]],
      nodes: mixedNodes,
      version: "test",
    };
    const { arcs, ctx, strokes } = makeCtx();
    drawRefundNodes(ctx, {
      ...base,
      allocated: new Set([1, 4]),
      graph: mixedGraph,
      nodeById: new Map(mixedNodes.map((node) => [node.id, node])),
      refund: new Set([1, 4]),
    });
    // Both node rings are stroked (2 arcs + 2 strokes), with no cross-ascendancy edge stroke.
    expect(arcs).toHaveBeenCalledTimes(2);
    expect(strokes).toHaveBeenCalledTimes(2);
    vi.unstubAllGlobals();
  });

  it("draws rings for added, removed, moved, and changed nodes", () => {
    const { arcs, ctx, dashes, strokeColors } = makeCtx();
    drawSpecCompare(ctx, {
      nodeById,
      size: base.size,
      specCompare: {
        addedNodes: new Set([2]),
        changedNodes: new Set([1]),
        comparedMasteries: new Map(),
        movedNodes: new Set([1]),
        removedNodes: new Set([3]),
      },
      view: base.view,
    });
    expect(arcs).toHaveBeenCalledTimes(4);
    expect(strokeColors).toStrictEqual([
      COMPARE_COLORS.added,
      COMPARE_COLORS.removed,
      COMPARE_COLORS.moved,
      COMPARE_COLORS.changed,
    ]);
    expect(dashes.mock.calls).toStrictEqual([[[5, 3]], [[]], [[2, 3]], [[]]]);
  });

  it("skips spec compare drawing when overlay is absent or empty", () => {
    const { arcs, ctx } = makeCtx();
    drawSpecCompare(ctx, { nodeById, size: base.size, specCompare: undefined, view: base.view });
    drawSpecCompare(ctx, {
      nodeById,
      size: base.size,
      specCompare: {
        addedNodes: new Set(),
        changedNodes: new Set(),
        comparedMasteries: new Map(),
        movedNodes: new Set(),
        removedNodes: new Set(),
      },
      view: base.view,
    });
    expect(arcs).not.toHaveBeenCalled();
  });
});
