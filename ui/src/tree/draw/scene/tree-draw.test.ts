// @vitest-environment jsdom

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { TreeArcView, TreeGraphView, TreeNodeView } from "../../../backend/types";
import { activeAscendancies, ascendancyLabels } from "../ascendancy-labels";
import { describe, expect, it } from "vitest";
import type { FakeCanvas } from "../../../testing/fake-canvas";
import type { ViewTransform } from "../../tree-geometry";
import { drawTree } from "./tree-draw";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { isEdgeVisible } from "../edges/edge-cull";

const SIZE = { height: 600, width: 800 };
const EDGES: readonly (readonly [number, number])[] = [[1, 2]];
const VIEW = { offsetX: 400, offsetY: 300, scale: 1 };

interface At {
  readonly x: number;
  readonly y: number;
  readonly ascendancyName: string | null;
}

function node(id: number, at: At): TreeNodeView {
  return {
    ascendancy: at.ascendancyName !== null,
    ascendancy_name: at.ascendancyName,
    granted_skills: [],
    id,
    kind: "normal",
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x: at.x,
    y: at.y,
  };
}

function draw(
  nodes: readonly TreeNodeView[],
  arcs: readonly TreeArcView[],
  view: ViewTransform = VIEW,
): FakeCanvas {
  const canvas = installFakeCanvas();
  const graph: TreeGraphView = {
    arcs,
    edges: EDGES,
    nodes,
    version: "t",
  };
  drawTree(canvas.context, {
    allocated: new Set(),
    clusterSockets: new Set(),
    game: "poe1",
    graph,
    hoverId: undefined,
    jewelRadii: new Map(),
    matches: new Set(),
    nodeById: new Map(nodes.map((item) => [item.id, item])),
    path: new Set(),
    pathStart: undefined,
    size: SIZE,
    view,
  });
  return canvas;
}

describe("edge culling", () => {
  // Both ends are 4600 px and 5400 px from the canvas. The orbit around (0, 0) crosses it.
  const ends = [
    node(1, { ascendancyName: null, x: -5000, y: 0 }),
    node(2, { ascendancyName: null, x: 5000, y: 0 }),
  ];

  it("draws an arc whose ends are off the canvas but whose orbit crosses it", () => {
    const canvas = draw(ends, [{ from: 1, radius: 5000, to: 2, x: 0, y: 0 }]);
    expect(canvas.edgeArcs).toStrictEqual([{ radius: 5000, x: 400, y: 300 }]);
  });

  it("skips an arc whose orbit is far from the canvas", () => {
    const canvas = draw(ends, [{ from: 1, radius: 5000, to: 2, x: 30_000, y: 0 }]);
    expect(canvas.edgeArcs).toStrictEqual([]);
  });

  it("draws a straight edge that crosses the canvas and skips one outside it", () => {
    expect(draw(ends, []).edgeLines).toHaveLength(1);
    const outside = [
      node(1, { ascendancyName: null, x: -5000, y: -5000 }),
      node(2, { ascendancyName: null, x: 5000, y: -5000 }),
    ];
    expect(draw(outside, []).edgeLines).toStrictEqual([]);
  });

  it("tests the box of the orbit, not the ends", () => {
    const arc = { from: 1, radius: 5000, to: 2, x: 0, y: 0 };
    const far = { from: { x: -9000, y: -9000 }, to: { x: -9000, y: 9000 } };
    expect(isEdgeVisible(far, arc, VIEW, SIZE)).toBe(true);
    expect(isEdgeVisible(far, undefined, VIEW, SIZE)).toBe(false);
  });
});

describe("ascendancy labels", () => {
  const nodes = [
    node(1, { ascendancyName: "Juggernaut", x: 100, y: 200 }),
    node(2, { ascendancyName: "Juggernaut", x: 300, y: 400 }),
    node(3, { ascendancyName: "Berserker", x: -50, y: 0 }),
    node(4, { ascendancyName: null, x: 0, y: 0 }),
  ];

  it("puts each name at the centroid of its nodes", () => {
    expect(ascendancyLabels(nodes, new Set())).toStrictEqual([
      { name: "Juggernaut", x: 200, y: 300 },
      { name: "Berserker", x: -50, y: 0 },
    ]);
  });

  it("keeps the shorter of two overlapping names, or the active one", () => {
    const lich = [
      node(1, { ascendancyName: "Abyssal Lich", x: 1000, y: 1000 }),
      node(2, { ascendancyName: "Lich", x: 1010, y: 990 }),
      node(3, { ascendancyName: "Berserker", x: -50, y: 0 }),
    ];
    expect(ascendancyLabels(lich, new Set()).map((label) => label.name)).toStrictEqual([
      "Lich",
      "Berserker",
    ]);
    expect(
      ascendancyLabels(lich, new Set(["Abyssal Lich"])).map((label) => label.name),
    ).toStrictEqual(["Abyssal Lich", "Berserker"]);
    const byId = new Map(lich.map((entry) => [entry.id, entry]));
    expect(activeAscendancies(new Set([1, 3]), byId)).toStrictEqual(
      new Set(["Abyssal Lich", "Berserker"]),
    );
  });

  it("draws the names at the projected centroid", () => {
    expect(draw(nodes, []).labels).toStrictEqual([
      { text: "Juggernaut", x: 600, y: 600 },
      { text: "Berserker", x: 350, y: 300 },
    ]);
  });

  it("draws no name when the zoom makes it unreadable", () => {
    expect(draw(nodes, [], { ...VIEW, scale: 0.05 }).labels).toStrictEqual([]);
  });
});
