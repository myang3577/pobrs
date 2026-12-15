// @vitest-environment jsdom

// Tree positions and canvas sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// States and fake canvases are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLORS, drawTree } from "./tree-draw";
import { describe, expect, it, vi } from "vitest";
import { drawTreeBase, drawTreeOverlay } from "./tree-layers";
import { drawTreeFrame, resizeBackingStore } from "./canvas-layers";
import { DEMO_JEWEL_RADII } from "../../../backend/mock-build/passive/demo-jewel-radii";
import type { DrawState } from "./tree-draw";
import { FOCUS_COLOR } from "../node-power";
import type { FakeCanvas } from "../../../testing/fake-canvas";
import { REFUND_COLOR } from "../refund";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { treeNode } from "../../../assets/tree-sprites/sprite-fixtures";

const NODES = [
  treeNode(1, { x: 0, y: 0 }),
  treeNode(2, { x: 100, y: 0 }),
  treeNode(3, { x: 200, y: 0 }),
  treeNode(4, { kind: "socket", x: 0, y: 100 }),
];
const POWER_COLOR = "#123456";
const HOVER_JEWEL_RING = "rgba(255, 255, 255, 0.85)";
const SOCKETED_JEWEL_RING = "rgba(232, 184, 74, 0.75)";

function stateOf(marks: Partial<DrawState>): DrawState {
  return {
    allocated: new Set([1]),
    clusterSockets: new Set(),
    game: "poe1",
    graph: {
      edges: [
        [1, 2],
        [2, 3],
        [1, 4],
      ],
      jewel_radii: DEMO_JEWEL_RADII.poe1,
      nodes: NODES,
      version: "t",
    },
    hoverId: undefined,
    jewelRadii: new Map([[4, { increased: false, inner: 0, outer: 300 }]]),
    matches: new Set(),
    nodeById: new Map(NODES.map((node) => [node.id, node])),
    path: new Set(),
    pathStart: undefined,
    power: new Map([[3, POWER_COLOR]]),
    size: { height: 600, width: 800 },
    view: { offsetX: 400, offsetY: 300, scale: 1 },
    ...marks,
  };
}

/** The hover, path, refund, search, and focus marks of one scene. */
const MARKED = stateOf({
  allocated: new Set([1, 2]),
  currentMatchId: 3,
  focusedId: 3,
  hoverId: 4,
  matches: new Set([3]),
  path: new Set([3]),
  pathStart: 3,
  refund: new Set([2]),
});

function colorsOf(canvas: FakeCanvas): readonly string[] {
  return canvas.rings.map((ring) => ring.color);
}

function count(canvas: FakeCanvas, color: string): number {
  return colorsOf(canvas).filter((each) => each === color).length;
}

function drawOverlayOf(state: DrawState): FakeCanvas {
  const canvas = installFakeCanvas();
  drawTreeOverlay(canvas.context, state);
  return canvas;
}

function drawWhole(state: DrawState): FakeCanvas {
  const canvas = installFakeCanvas();
  drawTree(canvas.context, state);
  return canvas;
}

describe("tree layers", () => {
  it("draws the base layer without the jewel rings and the marks of the interaction", () => {
    const canvas = installFakeCanvas();
    drawTreeBase(canvas.context, MARKED);
    const marks = new Set([COLORS.hover, COLORS.path, COLORS.match, REFUND_COLOR, FOCUS_COLOR]);
    expect(colorsOf(canvas).filter((color) => marks.has(color))).toStrictEqual([]);
    expect(count(canvas, HOVER_JEWEL_RING)).toBe(0);
    expect([count(canvas, SOCKETED_JEWEL_RING), count(canvas, POWER_COLOR)]).toStrictEqual([0, 1]);
    expect(canvas.edgeLines).toHaveLength(3);
  });

  it("draws the path edges and rings, the hover, and the jewel rings on the overlay", () => {
    const canvas = installFakeCanvas();
    drawTreeOverlay(canvas.context, MARKED);
    // The path edge from node 3 to the allocated node 2, and the refund edge from 1 to 2.
    expect(canvas.edgeLines).toHaveLength(2);
    expect([count(canvas, COLORS.path), count(canvas, COLORS.hover)]).toStrictEqual([1, 1]);
    // The five full discs of the PoE 1 radius preview.
    expect(count(canvas, HOVER_JEWEL_RING)).toBe(5);
    expect([count(canvas, SOCKETED_JEWEL_RING), count(canvas, POWER_COLOR)]).toStrictEqual([1, 0]);
  });

  it("draws the jewel rings above the nodes, as upstream", () => {
    const colors = colorsOf(drawOverlayOf(MARKED));
    expect(colors.lastIndexOf(COLORS.hover)).toBeLessThan(colors.indexOf(HOVER_JEWEL_RING));
    const whole = colorsOf(drawWhole(MARKED));
    expect(whole.lastIndexOf(COLORS.hover)).toBeLessThan(whole.indexOf(SOCKETED_JEWEL_RING));
  });

  it("draws the refund, search, and focus rings on the overlay", () => {
    const canvas = installFakeCanvas();
    drawTreeOverlay(canvas.context, MARKED);
    expect(count(canvas, REFUND_COLOR)).toBe(1);
    expect([count(canvas, COLORS.match), count(canvas, COLORS.matchCurrent)]).toStrictEqual([1, 1]);
    expect(count(canvas, FOCUS_COLOR)).toBe(1);
  });

  it("draws the same rings as the whole tree when the overlay covers the base", () => {
    const whole = installFakeCanvas();
    drawTree(whole.context, MARKED);
    const layered = installFakeCanvas();
    drawTreeBase(layered.context, MARKED);
    drawTreeOverlay(layered.context, MARKED);
    expect(colorsOf(layered).toSorted()).toStrictEqual(colorsOf(whole).toSorted());
  });
});

describe(drawTreeFrame, () => {
  it("draws the base layer again only when the base state or the pixel ratio changes", () => {
    const canvas = installFakeCanvas();
    const layer = {
      canvas: document.createElement("canvas"),
      ctx: canvas.context,
      drawn: undefined,
      ratio: 0,
    };
    const base = {};
    drawTreeFrame(canvas.context, layer, { base, ratio: 2, state: stateOf({}) });
    drawTreeFrame(canvas.context, layer, { base, ratio: 2, state: stateOf({ hoverId: 2 }) });
    expect(count(canvas, POWER_COLOR)).toBe(1);
    expect(count(canvas, COLORS.hover)).toBe(1);
    drawTreeFrame(canvas.context, layer, { base, ratio: 1, state: stateOf({}) });
    drawTreeFrame(canvas.context, layer, { base: {}, ratio: 1, state: stateOf({}) });
    expect(count(canvas, POWER_COLOR)).toBe(3);
  });

  it("draws the whole tree without a base layer", () => {
    const canvas = installFakeCanvas();
    drawTreeFrame(canvas.context, undefined, {
      base: {},
      ratio: 1,
      state: stateOf({ hoverId: 2 }),
    });
    expect([count(canvas, POWER_COLOR), count(canvas, COLORS.hover)]).toStrictEqual([1, 1]);
  });

  it("skips drawing when the canvas size is empty", () => {
    const canvas = installFakeCanvas();
    const layer = {
      canvas: document.createElement("canvas"),
      ctx: canvas.context,
      drawn: undefined,
      ratio: 0,
    };
    drawTreeFrame(canvas.context, layer, {
      base: {},
      ratio: 2,
      state: stateOf({ hoverId: 2, size: { height: 0, width: 0 } }),
    });
    expect([canvas.rings.length, layer.drawn]).toStrictEqual([0, undefined]);
  });
});

describe(resizeBackingStore, () => {
  it("sets the backing store size only when the device pixel size changes", () => {
    const canvas = document.createElement("canvas");
    const setWidth = vi.spyOn(canvas, "width", "set");
    resizeBackingStore(canvas, { height: 300.4, width: 400.2 }, 2);
    resizeBackingStore(canvas, { height: 300.4, width: 400.2 }, 2);
    resizeBackingStore(canvas, { height: 300.6, width: 400 }, 2);
    expect([canvas.width, canvas.height, setWidth.mock.calls.length]).toStrictEqual([800, 601, 1]);
    resizeBackingStore(canvas, { height: 300, width: 400 }, 1.5);
    expect([canvas.width, canvas.height, setWidth.mock.calls.length]).toStrictEqual([600, 450, 2]);
  });
});
