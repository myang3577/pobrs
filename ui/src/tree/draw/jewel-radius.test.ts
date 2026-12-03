// The jewel socket view has `null` for an empty socket.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { DEFAULT_HOVER_RADIUS, jewelRadiusOf, jewelRings, socketRadii } from "./jewel-radius";
import type { TreeGraphView, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { describe, expect, it } from "vitest";
import type { FakeCanvas } from "../../testing/fake-canvas";
import { drawTree } from "./tree-draw";
import { installFakeCanvas } from "../../testing/fake-canvas";

function node(id: number, kind: TreeNodeKind): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind,
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    x: id * 1000,
    y: 0,
  };
}

const SOCKET = node(1, "socket");
const OTHER_SOCKET = node(2, "socket");
const NOTABLE = node(3, "notable");
const NODES = [SOCKET, OTHER_SOCKET, NOTABLE];
const BY_ID = new Map(NODES.map((item) => [item.id, item]));

describe(jewelRadiusOf, () => {
  it.each([
    ["Small", 800],
    ["Medium", 1200],
    ["Large", 1500],
    ["Very Large", 1800],
  ])("reads the %s radius line", (size, radius) => {
    expect(
      jewelRadiusOf(`Rarity: UNIQUE\nThread of Hope\nCrimson Jewel\nRadius: ${size}\n+1`),
    ).toBe(radius);
  });

  it("is undefined without a known radius line", () => {
    expect(jewelRadiusOf("Rarity: RARE\nBrood Gem\nViridian Jewel\n+1 to all")).toBeUndefined();
    expect(jewelRadiusOf("Radius: Huge")).toBeUndefined();
  });
});

describe(socketRadii, () => {
  it("maps socket nodes to the radius of their jewel", () => {
    const sockets = [
      { item_id: 7, item_title: "A", node_id: 1, node_name: "Socket" },
      { item_id: 8, item_title: "B", node_id: 2, node_name: "Socket" },
      { item_id: null, item_title: null, node_id: 3, node_name: "Socket" },
    ];
    const items = [
      { id: 7, raw: "Radius: Medium", title: "A" },
      { id: 8, raw: "no radius", title: "B" },
    ];
    expect([...socketRadii(sockets, items)]).toStrictEqual([[1, 1200]]);
  });
});

describe(jewelRings, () => {
  it("draws Large on a hovered socket without a jewel radius", () => {
    expect(jewelRings(BY_ID, new Map(), 1)).toStrictEqual([
      { hovered: true, nodeId: 1, radius: DEFAULT_HOVER_RADIUS },
    ]);
    expect(DEFAULT_HOVER_RADIUS).toBe(1500);
  });

  it("uses the jewel radius of a hovered socket and keeps other jewel rings", () => {
    const rings = jewelRings(
      BY_ID,
      new Map([
        [1, 800],
        [2, 1800],
      ]),
      1,
    );
    expect(rings).toStrictEqual([
      { hovered: true, nodeId: 1, radius: 800 },
      { hovered: false, nodeId: 2, radius: 1800 },
    ]);
  });

  it("draws nothing for a hovered node that is not a socket", () => {
    expect(jewelRings(BY_ID, new Map(), 3)).toStrictEqual([]);
  });
});

function draw(scale: number, hoverId?: number): FakeCanvas["rings"] {
  const canvas = installFakeCanvas();
  const graph: TreeGraphView = { edges: [], nodes: NODES, version: "t" };
  drawTree(canvas.context, {
    allocated: new Set(),
    graph,
    hoverId,
    jewelRadii: new Map(),
    matches: new Set(),
    nodeById: BY_ID,
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    view: { offsetX: 100, offsetY: 300, scale },
  });
  return canvas.rings;
}

describe("jewel ring drawing", () => {
  it("scales the ring of a hovered socket from tree units to pixels", () => {
    // The socket is at x = 1000: 100 + 1000 * 0.1 = 200 px. Its ring radius is 1500 * 0.1.
    const rings = draw(0.1, 1).filter((ring) => ring.radius === 150);
    expect(rings.map((ring) => [ring.x, ring.y])).toStrictEqual([[200, 300]]);
  });

  it("draws no radius ring without a hovered socket", () => {
    expect(draw(0.1).filter((ring) => ring.radius === 150)).toStrictEqual([]);
  });
});
