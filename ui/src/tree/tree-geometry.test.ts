// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { TreeGraphView, TreeNodeView } from "../backend/types";
import {
  arcIndex,
  arcKey,
  arcSweep,
  clampTooltipPosition,
  findNodeAt,
  fitTransform,
  panBy,
  zoomAt,
} from "./tree-geometry";
import { describe, expect, it } from "vitest";
import { SPRITE_NODE_RADII } from "../assets/tree-sprites/node-sprites";

function node(id: number, x: number, y: number): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind: "normal",
    mastery_effects: [],
    name: `n${id}`,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x,
    y,
  };
}

const NODES = [node(1, -1000, -500), node(2, 1000, 500)];
const SIZE = { height: 400, width: 400 };

describe("tree geometry", () => {
  it("fits all nodes inside the canvas", () => {
    const view = fitTransform(NODES, SIZE);
    for (const item of NODES) {
      const sx = item.x * view.scale + view.offsetX;
      const sy = item.y * view.scale + view.offsetY;
      expect(sx).toBeGreaterThanOrEqual(0);
      expect(sx).toBeLessThanOrEqual(SIZE.width);
      expect(sy).toBeGreaterThanOrEqual(0);
      expect(sy).toBeLessThanOrEqual(SIZE.height);
    }
  });

  it("keeps the point under the cursor fixed while zooming", () => {
    const view = fitTransform(NODES, SIZE);
    const zoomed = zoomAt(view, 1.5, { x: 120, y: 80 });
    expect((120 - zoomed.offsetX) / zoomed.scale).toBeCloseTo((120 - view.offsetX) / view.scale);
    expect((80 - zoomed.offsetY) / zoomed.scale).toBeCloseTo((80 - view.offsetY) / view.scale);
  });

  it("limits the zoom range", () => {
    const view = fitTransform(NODES, SIZE);
    expect(zoomAt(view, 1e9, { x: 0, y: 0 }).scale).toBe(2);
    expect(zoomAt(view, 1e-9, { x: 0, y: 0 }).scale).toBe(0.01);
  });

  it("pans by the pointer movement", () => {
    const view = panBy({ offsetX: 5, offsetY: 6, scale: 1 }, { x: 10, y: 10 }, { x: 20, y: 8 });
    expect([view.offsetX, view.offsetY]).toStrictEqual([15, 4]);
  });

  it("finds the node under a point and nothing elsewhere", () => {
    const view = { offsetX: 0, offsetY: 0, scale: 1 };
    expect(findNodeAt(NODES, { point: { x: 1000, y: 500 }, view })?.id).toBe(2);
    expect(findNodeAt(NODES, { point: { x: 0, y: 0 }, view })).toBeUndefined();
  });

  it("picks the nearest node when multiple nodes are within reach", () => {
    const view = { offsetX: 0, offsetY: 0, scale: 1 };
    const closeNodes = [node(1, 0, 0), node(2, 10, 0)];
    expect(findNodeAt(closeNodes, { point: { x: 7, y: 0 }, view })?.id).toBe(2);
    expect(findNodeAt(closeNodes, { point: { x: 3, y: 0 }, view })?.id).toBe(1);
  });

  it("hits the outer ring of a sprite-sized node when sprite radii are active", () => {
    const view = { offsetX: 0, offsetY: 0, scale: 1 };
    const single = [node(1, 0, 0)];
    // Distance 30 exceeds plain normal radius (18) but is inside PoE 1 sprite radius (40).
    expect(findNodeAt(single, { point: { x: 30, y: 0 }, view })).toBeUndefined();
    expect(
      findNodeAt(single, { nodeRadii: SPRITE_NODE_RADII.poe1, point: { x: 30, y: 0 }, view })?.id,
    ).toBe(1);
  });

  it("skips hidden PoE 2 base class start nodes while keeping ascendancy starts hittable", () => {
    const view = { offsetX: 0, offsetY: 0, scale: 1 };
    const classStart: TreeNodeView = { ...node(1, 0, 0), kind: "start", name: "SIX" };
    const ascendancyStart: TreeNodeView = {
      ...node(2, 200, 0),
      ascendancy: true,
      ascendancy_name: "Pathfinder",
      kind: "start",
    };
    const nearby = node(3, 12, 0);
    const list = [classStart, ascendancyStart, nearby];
    expect(findNodeAt(list, { point: { x: 0, y: 0 }, view })?.id).toBe(1);
    expect(findNodeAt(list, { point: { x: 0, y: 0 }, skipHiddenClassStarts: true, view })?.id).toBe(
      3,
    );
    expect(
      findNodeAt(list, { point: { x: 200, y: 0 }, skipHiddenClassStarts: true, view })?.id,
    ).toBe(2);
  });

  it("clamps tooltip coordinates inside the container bounding box", () => {
    const pos = clampTooltipPosition(
      { x: 780, y: 580 },
      { height: 120, width: 280 },
      { height: 600, width: 800 },
    );
    expect(pos.left).toBe(512);
    expect(pos.top).toBe(472);

    const smallContainer = clampTooltipPosition(
      { x: 100, y: 100 },
      { height: 200, width: 300 },
      { height: 150, width: 200 },
    );
    expect(smallContainer.left).toBe(8);
    expect(smallContainer.top).toBe(8);
  });
});

describe("orbit arc geometry", () => {
  const center = { x: 100, y: 100 };
  function at(degrees: number): { x: number; y: number } {
    const radius = 50;
    return {
      x: center.x + radius * Math.cos((degrees * Math.PI) / 180),
      y: center.y + radius * Math.sin((degrees * Math.PI) / 180),
    };
  }

  it("sweeps clockwise on screen for a short positive turn", () => {
    const sweep = arcSweep(center, at(10), at(70));
    expect(sweep.anticlockwise).toBe(false);
    expect(sweep.startAngle).toBeCloseTo(Math.PI / 18);
    expect(sweep.endAngle).toBeCloseTo((70 * Math.PI) / 180);
  });

  it("sweeps anticlockwise for a short negative turn", () => {
    const sweep = arcSweep(center, at(70), at(10));
    expect(sweep.anticlockwise).toBe(true);
    expect(sweep.endAngle - sweep.startAngle).toBeCloseTo(-Math.PI / 3);
  });

  it("takes the shorter side across the angle wrap", () => {
    const sweep = arcSweep(center, at(170), at(-170));
    expect(sweep.anticlockwise).toBe(false);
    expect(sweep.endAngle - sweep.startAngle).toBeCloseTo(Math.PI / 9);
    const back = arcSweep(center, at(-170), at(170));
    expect(back.anticlockwise).toBe(true);
    expect(back.endAngle - back.startAngle).toBeCloseTo(-Math.PI / 9);
  });

  it("never sweeps more than half a circle", () => {
    for (let degrees = -179; degrees < 180; degrees += 7) {
      const sweep = arcSweep(center, at(0), at(degrees));
      expect(Math.abs(sweep.endAngle - sweep.startAngle)).toBeLessThanOrEqual(Math.PI + 1e-9);
    }
  });

  it("indexes arcs by edge key in either id order, once per graph", () => {
    const graph: TreeGraphView = {
      arcs: [{ from: 3, radius: 162, to: 9, x: 0, y: 0 }],
      edges: [[3, 9]],
      nodes: [],
      version: "test",
    };
    const index = arcIndex(graph);
    expect(index.get(arcKey(9, 3))?.radius).toBe(162);
    expect(index.get(arcKey(3, 4))).toBeUndefined();
    expect(arcIndex(graph)).toBe(index);
    expect(arcIndex({ edges: [], nodes: [], version: "x" }).size).toBe(0);
  });
});
