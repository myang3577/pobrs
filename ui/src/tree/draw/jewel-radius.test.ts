// @vitest-environment jsdom

// The jewel socket view has `null` for an empty socket.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FixedJewelRadii, JewelRingState } from "./jewel-radius";
import type { Game, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { describe, expect, it } from "vitest";
import { fixedRadii, jewelRadiusOf, jewelRings, socketRadii } from "./jewel-radius";
import { treeNodeView } from "../../testing/fixtures/tree-node";

function node(id: number, kind: TreeNodeKind, x = id * 1000): TreeNodeView {
  return treeNodeView({ id, kind, x });
}

const SOCKET = node(1, "socket");
const OTHER_SOCKET = node(2, "socket");
const NOTABLE = node(3, "notable");
/** A real `PoE` 1 outer cluster jewel socket of the static tree. */
const OUTER_SOCKET = node(2491, "socket", 4000);
/** A real `PoE` 1 child socket under `OUTER_SOCKET`. It keeps its static tree ID below 65536. */
const CHILD_SOCKET = node(10_532, "socket", 5000);
/** A synthetic `PoE` 1 child socket ID, for a socket without a static tree node. */
const SYNTHETIC_SOCKET = node(65_537, "socket", 6000);
const NODES = [SOCKET, OTHER_SOCKET, NOTABLE, OUTER_SOCKET, CHILD_SOCKET, SYNTHETIC_SOCKET];
const BY_ID = new Map(NODES.map((item) => [item.id, item]));
/** The mounted child sockets, as `clusterSocketIds` gives them from the cluster graph. */
const CLUSTER_SOCKETS: ReadonlySet<number> = new Set([CHILD_SOCKET.id]);
const NO_CLUSTER_SOCKETS: ReadonlySet<number> = new Set();

const POE2_FIXED_RADII: FixedJewelRadii = {
  Large: 1092,
  Medium: 966,
  Small: 840,
  "Very Large": 1260,
};

function ringState(
  game: Game,
  clusterSockets: ReadonlySet<number>,
  hoverId: number,
): JewelRingState {
  return { clusterSockets, game, hoverId, jewelRadii: new Map(), nodeById: BY_ID };
}

const LIONEYE = "Rarity: UNIQUE\nLioneye's Fall\nImperial Bow\nRadius: Medium\n+1";
const INTUITIVE_LEAP = "Rarity: UNIQUE\nIntuitive Leap\nViridian Jewel\nRadius: Small\n+1";

describe(jewelRadiusOf, () => {
  it.each([
    ["Small", 960],
    ["Medium", 1440],
    ["Large", 1800],
    ["Very Large", 2400],
    ["Massive", 2880],
  ])("reads the PoE 1 %s radius line", (size, radius) => {
    expect(jewelRadiusOf("poe1", `Rarity: UNIQUE\nX\nViridian Jewel\nRadius: ${size}\n+1`)).toBe(
      radius,
    );
  });

  it.each([
    ["Small", 840],
    ["Medium", 966],
    ["Large", 1092],
    ["Very Large", 1260],
  ])("reads the PoE 2 %s radius line from backend radii", (size, radius) => {
    expect(
      jewelRadiusOf("poe2", `Rarity: UNIQUE\nX\nRuby\nRadius: ${size}\n+1`, POE2_FIXED_RADII),
    ).toBe(radius);
  });

  it("has no hard-coded PoE 2 radii when backend radii are absent", () => {
    expect(jewelRadiusOf("poe2", "Rarity: UNIQUE\nX\nRuby\nRadius: Small\n+1")).toBeUndefined();
    expect(fixedRadii("poe2")).toStrictEqual([]);
  });

  it("reads fixed radius uniques", () => {
    expect(jewelRadiusOf("poe1", LIONEYE)).toBe(1440);
    expect(jewelRadiusOf("poe1", INTUITIVE_LEAP)).toBe(960);
  });

  it("is undefined without a known radius line", () => {
    expect(
      jewelRadiusOf("poe1", "Rarity: RARE\nBrood Gem\nViridian Jewel\n+1 to all"),
    ).toBeUndefined();
    expect(jewelRadiusOf("poe1", "Radius: Huge")).toBeUndefined();
    // PoE 2 has no Massive radius.
    expect(jewelRadiusOf("poe2", "Radius: Massive", POE2_FIXED_RADII)).toBeUndefined();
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
    const jewels = { clusterSockets: NO_CLUSTER_SOCKETS, items, sockets };
    expect([...socketRadii("poe1", jewels)]).toStrictEqual([[1, { inner: 0, outer: 1440 }]]);
    expect([...socketRadii("poe2", { ...jewels, fixedRadii: POE2_FIXED_RADII })]).toStrictEqual([
      [1, { inner: 0, outer: 966 }],
    ]);
  });

  it("gives no ring from the jewel text in a PoE 1 cluster child socket", () => {
    const sockets = [
      { item_id: 7, item_title: "A", node_id: OUTER_SOCKET.id, node_name: "Socket" },
      { item_id: 7, item_title: "A", node_id: CHILD_SOCKET.id, node_name: "Socket" },
      { item_id: 7, item_title: "A", node_id: SYNTHETIC_SOCKET.id, node_name: "Socket" },
    ];
    const items = [{ id: 7, raw: "Radius: Medium", title: "A" }];
    const jewels = { clusterSockets: CLUSTER_SOCKETS, items, sockets };
    expect([...socketRadii("poe1", jewels)]).toStrictEqual([
      [OUTER_SOCKET.id, { inner: 0, outer: 1440 }],
    ]);
  });

  it("prefers the rings of the engine, which know variable radii", () => {
    const sockets = [{ item_id: 7, item_title: "A", node_id: 1, node_name: "Socket" }];
    const items = [{ id: 7, raw: "Radius: Variable", title: "A" }];
    const highlight = {
      affected_nodes: [3],
      inner_radius: 1320,
      item_name: "Thread of Hope",
      outer_radius: 1680,
      socket_id: 1,
    };
    const jewels = { clusterSockets: NO_CLUSTER_SOCKETS, items, sockets };
    expect([...socketRadii("poe1", jewels, [highlight])]).toStrictEqual([
      [1, { inner: 1320, outer: 1680 }],
    ]);
  });

  it("draws only the rings of the engine on an evaluated build", () => {
    // The engine leaves out a cluster child socket, an inactive weapon set socket, and a second
    // `Limited to: 1` jewel. Their jewel text has a radius, but they get no ring.
    const sockets = [
      { item_id: 7, item_title: "A", node_id: 1, node_name: "Socket" },
      { item_id: 8, item_title: "B", node_id: 2, node_name: "Socket" },
      { item_id: 9, item_title: "C", node_id: CHILD_SOCKET.id, node_name: "Socket" },
      { item_id: 10, item_title: "D", node_id: 4, node_name: "Socket" },
    ];
    const items = [
      { id: 7, raw: "Radius: Medium", title: "A" },
      { id: 8, raw: "Radius: Large", title: "B" },
      { id: 9, raw: "Radius: Small", title: "C" },
      { id: 10, raw: "Radius: Medium\nLimited to: 1", title: "D" },
    ];
    const highlight = {
      affected_nodes: [3],
      inner_radius: 0,
      item_name: "A",
      outer_radius: 1440,
      socket_id: 1,
    };
    const jewels = { clusterSockets: CLUSTER_SOCKETS, items, sockets };
    expect([...socketRadii("poe1", jewels, [highlight])]).toStrictEqual([
      [1, { inner: 0, outer: 1440 }],
    ]);
    expect([...socketRadii("poe2", jewels, [])]).toStrictEqual([]);
  });
});

describe(jewelRings, () => {
  it("draws every fixed ring on a hovered socket without a jewel radius", () => {
    expect(fixedRadii("poe1")).toStrictEqual([960, 1440, 1800, 2400, 2880]);
    expect(fixedRadii("poe2", POE2_FIXED_RADII)).toStrictEqual([840, 966, 1092, 1260]);
    expect(jewelRings(ringState("poe1", NO_CLUSTER_SOCKETS, 1))).toStrictEqual(
      fixedRadii("poe1").map((outer) => ({ hovered: true, inner: 0, nodeId: 1, outer })),
    );
    expect(
      jewelRings({
        ...ringState("poe2", NO_CLUSTER_SOCKETS, 1),
        fixedJewelRadii: POE2_FIXED_RADII,
      }),
    ).toStrictEqual(
      [840, 966, 1092, 1260].map((outer) => ({ hovered: true, inner: 0, nodeId: 1, outer })),
    );
  });

  it("draws the jewel ring of a hovered socket over the fixed rings and keeps other jewel rings", () => {
    const rings = jewelRings({
      ...ringState("poe1", NO_CLUSTER_SOCKETS, 1),
      jewelRadii: new Map([
        [1, { inner: 0, outer: 960 }],
        [2, { inner: 1320, outer: 2400 }],
      ]),
    });
    expect(rings).toStrictEqual([
      ...fixedRadii("poe1").map((outer) => ({ hovered: true, inner: 0, nodeId: 1, outer })),
      { hovered: false, inner: 0, nodeId: 1, outer: 960 },
      { hovered: false, inner: 1320, nodeId: 2, outer: 2400 },
    ]);
  });

  it("draws nothing for a hovered node that is not a socket", () => {
    expect(jewelRings(ringState("poe1", NO_CLUSTER_SOCKETS, 3))).toStrictEqual([]);
  });

  it("draws no fixed rings on a hovered PoE 1 cluster child socket", () => {
    expect(jewelRings(ringState("poe1", CLUSTER_SOCKETS, CHILD_SOCKET.id))).toStrictEqual([]);
    expect(jewelRings(ringState("poe1", CLUSTER_SOCKETS, SYNTHETIC_SOCKET.id))).toStrictEqual([]);
    expect(jewelRings(ringState("poe1", CLUSTER_SOCKETS, OUTER_SOCKET.id))).toHaveLength(5);
  });
});
