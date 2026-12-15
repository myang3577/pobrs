// @vitest-environment jsdom

import type { Game, JewelRadiusView, TreeGraphView, TreeNodeView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { DEMO_JEWEL_RADII } from "../../../backend/mock-build/passive/demo-jewel-radii";
import type { FakeCanvas } from "../../../testing/fake-canvas";
import type { SocketRadius } from "../radius/jewel-radius";
import { drawTree } from "./tree-draw";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { treeNodeView } from "../../../testing/fixtures/tree-node";

const HOVER_SOCKET_ID = 1;
const JEWELED_SOCKET_ID = 2;
const OUTER_SOCKET_ID = 2491;
const CHILD_SOCKET_ID = 10_532;
const SCENE_NODES: readonly TreeNodeView[] = [
  treeNodeView({ id: HOVER_SOCKET_ID, kind: "socket", x: 1000 }),
  treeNodeView({ id: JEWELED_SOCKET_ID, kind: "socket", x: 2000 }),
  treeNodeView({ id: OUTER_SOCKET_ID, kind: "socket", x: 4000 }),
  treeNodeView({ id: CHILD_SOCKET_ID, kind: "socket", x: 5000 }),
];
const SCENE_BY_ID: ReadonlyMap<number, TreeNodeView> = new Map(
  SCENE_NODES.map((entry) => [entry.id, entry]),
);
const MOUNTED_CHILD_SOCKETS: ReadonlySet<number> = new Set([CHILD_SOCKET_ID]);

const POE1_SCALE = 0.1;
const POE2_SCALE = 0.5;
const POE1_HOVER_RADII = {
  large: 180,
  massive: 288,
  medium: 144,
  small: 96,
  veryLarge: 240,
} as const;
const POE1_HOVER_PIXELS: readonly number[] = Object.values(POE1_HOVER_RADII).toSorted(
  (low, high) => low - high,
);
const HOVER_SOCKET_SCREEN_X = 200;
const JEWELED_SOCKET_SCREEN_X = 300;
const OUTER_SOCKET_SCREEN_X = 500;
const POE2_HOVER_SOCKET_SCREEN_X = 600;
const POE2_MIN_RING_RADIUS = 400;
const POE2_HOVER_RADII = { large: 546, medium: 483, small: 420, veryLarge: 630 } as const;
const POE2_HOVER_PIXELS: readonly number[] = Object.values(POE2_HOVER_RADII).toSorted(
  (low, high) => low - high,
);
const INNER_RING_PIXELS = 132;
const OUTER_RING_PIXELS = 168;
const ZERO_RADIUS = 0;

interface DrawOptions {
  readonly radii?: readonly JewelRadiusView[];
  readonly game?: Game;
  readonly hoverId?: number;
  readonly jewelRadii?: readonly (readonly [number, SocketRadius])[];
}

function drawRings(scale: number, options: DrawOptions = {}): Readonly<FakeCanvas["rings"]> {
  const canvas = installFakeCanvas();
  const { game = "poe1", hoverId, jewelRadii } = options;
  const graph: TreeGraphView = {
    edges: [],
    jewel_radii: options.radii ?? DEMO_JEWEL_RADII[game],
    nodes: SCENE_NODES,
    version: "t",
  };
  drawTree(canvas.context, {
    allocated: new Set(),
    clusterSockets: MOUNTED_CHILD_SOCKETS,
    game,
    graph,
    hoverId,
    jewelRadii: new Map(jewelRadii),
    matches: new Set(),
    nodeById: SCENE_BY_ID,
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    view: { offsetX: 100, offsetY: 300, scale },
  });
  return canvas.rings;
}

/** The center and radius of each fixed size PoE 1 ring. */
function hoverRingCoords(hoverId: number): readonly (readonly [number, number])[] {
  return drawRings(POE1_SCALE, { hoverId })
    .filter((ring) => ring.radius >= POE1_HOVER_RADII.small)
    .map((ring) => [ring.x, ring.radius]);
}

describe("jewel ring drawing", () => {
  it("draws every fixed ring of a hovered socket, scaled from tree units to pixels", () => {
    // The socket is at x = 1000: 100 + 1000 * 0.1 = 200 px.
    expect(hoverRingCoords(HOVER_SOCKET_ID)).toStrictEqual(
      POE1_HOVER_PIXELS.map((radius) => [HOVER_SOCKET_SCREEN_X, radius]),
    );
  });

  it("strokes both edges of a ring that does not start at the socket", () => {
    const rings = drawRings(POE1_SCALE, {
      jewelRadii: [[JEWELED_SOCKET_ID, { increased: false, inner: 1320, outer: 1680 }]],
    });
    const coords = rings.map((ring) => [ring.x, ring.radius]);
    expect(coords).toContainEqual([JEWELED_SOCKET_SCREEN_X, OUTER_RING_PIXELS]);
    expect(coords).toContainEqual([JEWELED_SOCKET_SCREEN_X, INNER_RING_PIXELS]);
  });

  it("draws no hover rings without the jewel_radii of the tree graph", () => {
    expect(
      drawRings(POE1_SCALE, { hoverId: HOVER_SOCKET_ID, radii: [] }).filter(
        (ring) => ring.radius >= POE1_HOVER_RADII.small,
      ),
    ).toStrictEqual([]);
  });

  it("draws no radius ring without a hovered socket", () => {
    expect(
      drawRings(POE1_SCALE).filter((ring) => ring.radius === POE1_HOVER_RADII.medium),
    ).toStrictEqual([]);
  });

  it("draws hover rings on an outer cluster socket but not on its mounted child socket", () => {
    // The outer socket is at 100 + 4000 * 0.1 = 500 px, the child socket at 600 px.
    expect(hoverRingCoords(OUTER_SOCKET_ID)).toStrictEqual(
      POE1_HOVER_PIXELS.map((radius) => [OUTER_SOCKET_SCREEN_X, radius]),
    );
    expect(hoverRingCoords(CHILD_SOCKET_ID)).toStrictEqual([]);
  });

  it("skips a ring without a positive outer radius", () => {
    const rings = drawRings(POE1_SCALE, {
      jewelRadii: [
        [JEWELED_SOCKET_ID, { increased: false, inner: ZERO_RADIUS, outer: ZERO_RADIUS }],
      ],
    });
    expect(rings.map((ring) => [ring.x, ring.radius])).not.toContainEqual([
      JEWELED_SOCKET_SCREEN_X,
      ZERO_RADIUS,
    ]);
  });

  it("draws PoE 2 hover rings from the tree graph jewel_radii", () => {
    const rings = drawRings(POE2_SCALE, {
      game: "poe2",
      hoverId: HOVER_SOCKET_ID,
    })
      .filter((ring) => ring.radius >= POE2_MIN_RING_RADIUS)
      .map((ring) => [ring.x, ring.radius]);
    expect(rings).toStrictEqual(
      POE2_HOVER_PIXELS.map((radius) => [POE2_HOVER_SOCKET_SCREEN_X, radius]),
    );
  });
});
