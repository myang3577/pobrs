// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLORS, drawTree } from "./draw/tree-draw";
import type { TreeGraphView, TreeNodeView } from "../backend/types";
import { centerOn, project } from "./tree-geometry";
import { describe, expect, it } from "vitest";
import { findMatchingNodes } from "./tree-search";
import { installFakeCanvas } from "../testing/fake-canvas";

function node(id: number, name: string, stats: string[]): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind: "normal",
    mastery_effects: [],
    name,
    stats,
    x: id * 100,
    y: id * 50,
  };
}

const WALKER = node(2, "Fire Walker", ["30% increased Fire Damage"]);
const NODES = [
  node(1, "Heart of Oak", ["+10% to maximum Life", "Regenerate 1% of Life per second"]),
  WALKER,
  node(3, "Iron Reflexes", ["Converts all Evasion Rating to Armour"]),
];

function ids(query: string): number[] {
  return findMatchingNodes(NODES, query).map((match) => match.id);
}

describe("tree node search", () => {
  it("matches names and stat lines without regard to case", () => {
    expect(ids("HEART")).toStrictEqual([1]);
    expect(ids("fire damage")).toStrictEqual([2]);
    expect(ids("evasion rating")).toStrictEqual([3]);
  });

  it("needs every word of one alternative, and any of the comma-separated alternatives", () => {
    expect(ids("life regenerate")).toStrictEqual([1]);
    expect(ids("fire armour")).toStrictEqual([]);
    expect(ids("walker, reflexes")).toStrictEqual([2, 3]);
    expect(ids("walker,, ")).toStrictEqual([2]);
  });

  it("matches nothing for a blank query", () => {
    expect(ids("")).toStrictEqual([]);
    expect(ids("  , ")).toStrictEqual([]);
  });

  it("centers the view on a node and keeps the zoom", () => {
    const view = { offsetX: 7, offsetY: -3, scale: 0.5 };
    const centered = centerOn(view, WALKER, { height: 600, width: 800 });
    expect(centered.scale).toBe(0.5);
    expect(project(centered, WALKER)).toStrictEqual({ x: 400, y: 300 });
  });

  it("draws a ring of at least 7 px around each match when zoomed out", () => {
    const canvas = installFakeCanvas();
    const graph: TreeGraphView = { edges: [], nodes: NODES, version: "t" };
    drawTree(canvas.context, {
      allocated: new Set(),
      clusterSockets: new Set(),
      currentMatchId: 2,
      game: "poe1",
      graph,
      hoverId: undefined,
      jewelRadii: new Map(),
      matches: new Set([1, 2]),
      nodeById: new Map(NODES.map((item) => [item.id, item])),
      path: new Set(),
      pathStart: undefined,
      size: { height: 600, width: 800 },
      view: { offsetX: 0, offsetY: 0, scale: 0.01 },
    });
    const amber = canvas.rings.filter((ring) => ring.color === COLORS.match);
    expect(amber.map((ring) => [ring.x, ring.y])).toStrictEqual([
      [1, 0.5],
      [2, 1],
    ]);
    expect(amber.every((ring) => ring.radius >= 7)).toBe(true);
    const current = canvas.rings.filter((ring) => ring.color === COLORS.matchCurrent);
    expect(current).toHaveLength(1);
    expect(current[0]?.x).toBe(2);
  });
});
