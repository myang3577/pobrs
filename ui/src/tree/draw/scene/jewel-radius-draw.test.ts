// @vitest-environment jsdom

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FixedJewelRadii, JewelRadius } from "../jewel-radius";
import type { Game, TreeGraphView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import type { FakeCanvas } from "../../../testing/fake-canvas";
import { drawTree } from "./tree-draw";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { treeNodeView } from "../../../testing/fixtures/tree-node";

const OUTER_SOCKET_ID = 2491;
const CHILD_SOCKET_ID = 10_532;
const SCENE_NODES = [
  treeNodeView({ id: 1, kind: "socket", x: 1000 }),
  treeNodeView({ id: 2, kind: "socket", x: 2000 }),
  treeNodeView({ id: OUTER_SOCKET_ID, kind: "socket", x: 4000 }),
  treeNodeView({ id: CHILD_SOCKET_ID, kind: "socket", x: 5000 }),
];
const SCENE_BY_ID = new Map(SCENE_NODES.map((entry) => [entry.id, entry]));
const MOUNTED_CHILD_SOCKETS: ReadonlySet<number> = new Set([CHILD_SOCKET_ID]);

const POE2_RADII: FixedJewelRadii = {
  Large: 1092,
  Medium: 966,
  Small: 840,
  "Very Large": 1260,
};

interface DrawOptions {
  readonly fixedRadii?: FixedJewelRadii;
  readonly game?: Game;
  readonly hoverId?: number;
  readonly jewelRadii?: ReadonlyMap<number, JewelRadius>;
}

function drawRings(scale: number, options: DrawOptions = {}): FakeCanvas["rings"] {
  const canvas = installFakeCanvas();
  const { fixedRadii, game = "poe1", hoverId, jewelRadii = new Map() } = options;
  const graph: TreeGraphView = {
    edges: [],
    ...(fixedRadii !== undefined && { fixed_jewel_radii: fixedRadii }),
    nodes: SCENE_NODES,
    version: "t",
  };
  drawTree(canvas.context, {
    allocated: new Set(),
    clusterSockets: MOUNTED_CHILD_SOCKETS,
    game,
    graph,
    hoverId,
    jewelRadii,
    matches: new Set(),
    nodeById: SCENE_BY_ID,
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    view: { offsetX: 100, offsetY: 300, scale },
  });
  return canvas.rings;
}

/** The center and radius of each fixed size ring drawn at scale 0.1. */
function hoverRingCoords(hoverId: number): readonly (readonly [number, number])[] {
  return drawRings(0.1, { hoverId })
    .filter((ring) => ring.radius >= 96)
    .map((ring) => [ring.x, ring.radius]);
}

describe("jewel ring drawing", () => {
  it("draws every fixed ring of a hovered socket, scaled from tree units to pixels", () => {
    // The socket is at x = 1000: 100 + 1000 * 0.1 = 200 px.
    expect(hoverRingCoords(1)).toStrictEqual([
      [200, 96],
      [200, 144],
      [200, 180],
      [200, 240],
      [200, 288],
    ]);
  });

  it("strokes both edges of a ring that does not start at the socket", () => {
    const rings = drawRings(0.1, { jewelRadii: new Map([[2, { inner: 1320, outer: 1680 }]]) });
    expect(rings.map((ring) => [ring.x, ring.radius])).toContainEqual([300, 168]);
    expect(rings.map((ring) => [ring.x, ring.radius])).toContainEqual([300, 132]);
  });

  it("draws no radius ring without a hovered socket", () => {
    expect(drawRings(0.1).filter((ring) => ring.radius === 144)).toStrictEqual([]);
  });

  it("draws hover rings on an outer cluster socket but not on its mounted child socket", () => {
    // The outer socket is at 100 + 4000 * 0.1 = 500 px, the child socket at 600 px.
    expect(hoverRingCoords(OUTER_SOCKET_ID)).toStrictEqual(
      [96, 144, 180, 240, 288].map((radius) => [500, radius]),
    );
    expect(hoverRingCoords(CHILD_SOCKET_ID)).toStrictEqual([]);
  });

  it("skips a ring without a positive outer radius", () => {
    const rings = drawRings(0.1, { jewelRadii: new Map([[2, { inner: 0, outer: 0 }]]) });
    expect(rings.map((ring) => [ring.x, ring.radius])).not.toContainEqual([300, 0]);
  });

  it("draws PoE 2 hover rings from the tree graph fixed_jewel_radii", () => {
    const rings = drawRings(0.5, { fixedRadii: POE2_RADII, game: "poe2", hoverId: 1 })
      .filter((ring) => ring.radius >= 400)
      .map((ring) => [ring.x, ring.radius]);
    expect(rings).toStrictEqual([
      [600, 420],
      [600, 483],
      [600, 546],
      [600, 630],
    ]);
  });
});
