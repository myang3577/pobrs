// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ANNOTATION_COLORS } from "../../tree/draw/annotations";
import { COLORS } from "../../tree/draw/scene/tree-draw";
import type { FakeCanvas } from "../fake-canvas";
import { TreeTab } from "../../tree/TreeTab";
import { countAllocation } from "../../tree/toolbar/allocation-counts";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";
import { installFakeCanvas } from "../fake-canvas";

function node(id: number, at: { x: number; y: number }, kind: TreeNodeView["kind"]): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind,
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    ...at,
  };
}

function noop(): void {
  // The tests do not click nodes.
}

const TREE: TreeGraphView = {
  edges: [],
  nodes: [
    node(1, { x: -1000, y: 0 }, "normal"),
    node(2, { x: 1000, y: 0 }, "notable"),
    node(3, { x: 0, y: 500 }, "normal"),
    node(4, { x: 0, y: -500 }, "start"),
    // Ascendancy nodes: one start node and two others.
    { ...node(5, { x: 200, y: 200 }, "start"), ascendancy: true, ascendancy_name: "Juggernaut" },
    { ...node(6, { x: 300, y: 200 }, "notable"), ascendancy: true, ascendancy_name: "Juggernaut" },
    { ...node(7, { x: 400, y: 200 }, "normal"), ascendancy: true, ascendancy_name: "Juggernaut" },
    node(8, { x: -300, y: -300 }, "normal"),
    // On the horizontal center line, and inside the canvas after a zoom in.
    node(9, { x: 500, y: 0 }, "normal"),
  ],
  version: "test",
};

function renderTree(allocated: readonly number[]): FakeCanvas {
  const canvas = installFakeCanvas();
  render(
    createElement(TreeTab, {
      allocated,
      buildRevision: 0,
      game: "poe1",
      hasBuild: true,
      onPreviewNode: undefined,
      onToggleNode: noop,
      tree: TREE,
    }),
  );
  return canvas;
}

/** The newest search match ring. */
function matchRing(canvas: FakeCanvas): { x: number; y: number; radius: number } {
  const ring = canvas.rings.findLast((entry) => entry.color === COLORS.match);
  if (ring === undefined) {
    throw new Error("no match ring");
  }
  return ring;
}

describe("tree toolbar allocated points", () => {
  it("counts passive and ascendancy points, without start nodes", () => {
    renderTree([1, 2, 3, 4, 5, 6, 7]);
    expect(screen.getByText("Allocated: 3")).toBeInstanceOf(HTMLElement);
    expect(screen.getByText("Ascendancy: 2")).toBeInstanceOf(HTMLElement);
  });

  it("shows zero points for an empty allocation", () => {
    renderTree([]);
    expect(screen.getByText("Allocated: 0")).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText(/^Ascendancy:/u)).toBeNull();
  });

  it("counts only allocated nodes that the tree has, plus synthetic cluster jewel nodes", () => {
    expect(countAllocation(TREE.nodes, [1, 6, 99])).toStrictEqual({ ascendancy: 1, points: 1 });
    expect(countAllocation(TREE.nodes, [1, 4, 6, 65_536, 65_537])).toStrictEqual({
      ascendancy: 1,
      points: 3,
    });
  });

  it("renders backend allocation_counts consistently with cluster jewel nodes", () => {
    const canvas = installFakeCanvas();
    expect(canvas).toBeDefined();
    render(
      createElement(TreeTab, {
        allocated: [4, 1, 65_536, 65_537],
        allocationCounts: {
          ascendancy: 0,
          budget_points: 3,
          max_ascendancy: 0,
          max_points: 0,
          points: 3,
          total: 4,
        },
        buildRevision: 0,
        game: "poe1",
        hasBuild: true,
        onPreviewNode: undefined,
        onToggleNode: noop,
        tree: TREE,
      }),
    );
    expect(screen.getByText("Allocated: 3")).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText(/^Ascendancy:/u)).toBeNull();
    expect(screen.getByText("9 nodes · 4 allocated")).toBeInstanceOf(HTMLElement);
  });
});

describe("tree toolbar zoom", () => {
  it("zooms in and out about the center, and Reset view fits the tree again", () => {
    const canvas = renderTree([]);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "Node 9" } });
    const fit = matchRing(canvas);
    // The default canvas is 800x600. Node 9 is on the horizontal center line.
    expect(fit.y).toBe(300);
    const offset = fit.x - 400;

    fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    const zoomedIn = matchRing(canvas);
    expect(zoomedIn.x - 400).toBeCloseTo(offset * 1.25);
    expect(zoomedIn.y).toBeCloseTo(300);

    fireEvent.click(screen.getByRole("button", { name: "Zoom out" }));
    fireEvent.click(screen.getByRole("button", { name: "Zoom out" }));
    expect(matchRing(canvas).x - 400).toBeCloseTo(offset * 0.8);

    fireEvent.click(screen.getByRole("button", { name: "Reset view" }));
    expect(matchRing(canvas).x).toBeCloseTo(fit.x);
  });
});

describe("tree toolbar fit allocated", () => {
  it("centers and zooms in on the allocated nodes, and Reset view fits the tree again", () => {
    const canvas = renderTree([1]);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "Node 1" } });
    const fit = matchRing(canvas);
    expect(fit.x).not.toBeCloseTo(400);

    fireEvent.click(screen.getByRole("button", { name: "Fit allocated" }));
    const fitted = matchRing(canvas);
    expect(fitted.x).toBeCloseTo(400);
    expect(fitted.y).toBeCloseTo(300);

    fireEvent.click(screen.getByRole("button", { name: "Reset view" }));
    expect(matchRing(canvas).x).toBeCloseTo(fit.x);
  });

  it("fits the whole tree when no node is allocated", () => {
    const canvas = renderTree([]);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "Node 9" } });
    const fit = matchRing(canvas);
    fireEvent.click(screen.getByRole("button", { name: "Zoom in" }));

    fireEvent.click(screen.getByRole("button", { name: "Fit allocated" }));

    expect(matchRing(canvas).x).toBeCloseTo(fit.x);
  });
});

describe("tree annotations", () => {
  it("draws the halo of an anointed node that the build view reports", () => {
    const canvas = installFakeCanvas();
    render(
      createElement(TreeTab, {
        allocated: [4],
        buildRevision: 0,
        game: "poe1",
        hasBuild: true,
        onPreviewNode: undefined,
        onToggleNode: noop,
        tree: TREE,
        treeAnnotations: {
          anointed_nodes: [{ name: "Node 2", node_id: 2, source: "Glyph Charm" }],
          jewel_radii: [],
          timeless_nodes: [],
        },
      }),
    );
    expect(canvas.rings.some((ring) => ring.color === ANNOTATION_COLORS.anointed)).toBe(true);
  });

  it("gives a new mock build no annotations, as it has no items", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    const build = await client.newBuild("poe1");
    expect(build.evaluated).toBe(true);
    expect(build.tree_annotations).toStrictEqual({
      anointed_nodes: [],
      jewel_radii: [],
      timeless_nodes: [],
    });
  });
});
