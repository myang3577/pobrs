// Tree positions, scales, and generator constants read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Node lists and probes are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE_RADIUS, findNodeAt } from "../tree-geometry";
import type { TreeNodeKind, TreeNodeView } from "../../backend/types";
import { describe, expect, it } from "vitest";
import type { Point } from "../tree-geometry";
import { treeNode } from "../../assets/tree-sprites/sprite-fixtures";

const KINDS: readonly TreeNodeKind[] = [
  "normal",
  "notable",
  "keystone",
  "mastery",
  "socket",
  "start",
];
const SPRITE_RADII = { keystone: 80, mastery: 44, normal: 40, notable: 56, socket: 56, start: 40 };

/** A tree of nodes at fixed pseudo-random places, with class starts and nodes on cell edges. */
function scatteredNodes(): readonly TreeNodeView[] {
  let seed = 7;
  function next(): number {
    seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
    return seed / 2_147_483_648;
  }
  const nodes = [...Array.from({ length: 900 }).keys()].map((index) =>
    treeNode(index + 1, {
      ascendancy_name: null,
      kind: KINDS[index % KINDS.length] ?? "normal",
      x: Math.round((next() - 0.5) * 24_000),
      y: Math.round((next() - 0.5) * 24_000),
    }),
  );
  const edges = [-401, -400, -399, -1, 0, 1, 399, 400, 401].map((at, index) =>
    treeNode(2000 + index, { x: at, y: 400 - at }),
  );
  // Two nodes at one place: the first one wins.
  return [...nodes, ...edges, treeNode(3000, { x: 5, y: 5 }), treeNode(3001, { x: 5, y: 5 })];
}

interface Probe {
  readonly scale: number;
  readonly radii: Readonly<Record<TreeNodeKind, number>>;
  readonly skip: boolean;
}

/** The nearest node in reach by a scan of all nodes: the behavior that the grid must keep. */
function scanNearest(
  nodes: readonly TreeNodeView[],
  world: Point,
  probe: Probe,
): number | undefined {
  const hits = nodes
    .map((node, index) => ({
      distance: Math.hypot(node.x - world.x, node.y - world.y),
      index,
      node,
    }))
    .filter(
      (hit) =>
        !(probe.skip && hit.node.kind === "start" && hit.node.ascendancy_name === null) &&
        hit.distance <= Math.max(probe.radii[hit.node.kind], 8 / probe.scale),
    )
    .toSorted((left, right) => left.distance - right.distance || left.index - right.index);
  return hits[0]?.node.id;
}

/** World points on a coarse grid, and points next to each node, so that many probes hit. */
function probePoints(nodes: readonly TreeNodeView[]): readonly Point[] {
  const points: Point[] = [];
  for (let x = -12_400; x <= 12_400; x += 173) {
    for (let y = -12_400; y <= 12_400; y += 211) {
      points.push({ x, y });
    }
  }
  for (const node of nodes) {
    points.push({ x: node.x + 13, y: node.y - 9 }, { x: node.x - 47, y: node.y + 31 });
  }
  return points;
}

interface Outcome {
  /** The probes whose grid result differs from the scan, as `x,y` keys. */
  readonly mismatches: readonly string[];
  readonly hit: boolean;
}

/** Whether the grid finds the same node as the scan at the world point. */
function matchesScan(nodes: readonly TreeNodeView[], at: Point, probe: Probe): boolean {
  const view = { offsetX: 640, offsetY: 360, scale: probe.scale };
  const point = { x: at.x * view.scale + view.offsetX, y: at.y * view.scale + view.offsetY };
  const world = {
    x: (point.x - view.offsetX) / view.scale,
    y: (point.y - view.offsetY) / view.scale,
  };
  const query = { nodeRadii: probe.radii, point, skipHiddenClassStarts: probe.skip, view };
  return findNodeAt(nodes, query)?.id === scanNearest(nodes, world, probe);
}

function compare(nodes: readonly TreeNodeView[], probe: Probe): Outcome {
  const points = probePoints(nodes);
  return {
    hit: points.some((at) => scanNearest(nodes, at, probe) !== undefined),
    mismatches: points
      .filter((at) => !matchesScan(nodes, at, probe))
      .map((at) => `${at.x},${at.y}`),
  };
}

const MATCHED: Outcome = { hit: true, mismatches: [] };

/** The node at the screen point of an unscaled view whose origin is the canvas corner. */
function idAt(nodes: readonly TreeNodeView[], point: Point): number | undefined {
  return findNodeAt(nodes, { point, view: { offsetX: 0, offsetY: 0, scale: 1 } })?.id;
}

describe("grid hit test", () => {
  const nodes = scatteredNodes();

  it("finds the same node as a scan of all nodes at a normal zoom", () => {
    expect(compare(nodes, { radii: NODE_RADIUS, scale: 0.3, skip: false })).toStrictEqual(MATCHED);
    expect(compare(nodes, { radii: SPRITE_RADII, scale: 1, skip: false })).toStrictEqual(MATCHED);
  });

  it("finds the same node when the grab distance spans many cells", () => {
    expect(compare(nodes, { radii: NODE_RADIUS, scale: 0.01, skip: false })).toStrictEqual(MATCHED);
    expect(compare(nodes, { radii: SPRITE_RADII, scale: 0.004, skip: true })).toStrictEqual(
      MATCHED,
    );
  });

  it("skips hidden class starts like a scan of all nodes", () => {
    expect(compare(nodes, { radii: SPRITE_RADII, scale: 0.05, skip: true })).toStrictEqual(MATCHED);
  });

  it("finds nodes across cell edges and keeps the first of equally near nodes", () => {
    const points = [
      { x: -400, y: 800 },
      { x: 400, y: 0 },
      { x: 401, y: -1 },
      { x: 5, y: 5 },
      { x: 30_000, y: 30_000 },
    ];
    expect(points.map((point) => idAt(nodes, point))).toStrictEqual([
      2001,
      2007,
      2008,
      3000,
      undefined,
    ]);
  });
});
