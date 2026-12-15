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
    granted_skills: [],
    id,
    kind,
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    ...at,
    unsupported_lines: [],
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

describe("tree toolbar allocation counts", () => {
  it("counts only allocated nodes that the tree has, plus synthetic cluster jewel nodes", () => {
    expect(countAllocation(TREE.nodes, [1, 6, 99])).toStrictEqual({ ascendancy: 1, points: 1 });
    expect(countAllocation(TREE.nodes, [1, 4, 6, 65_536, 65_537])).toStrictEqual({
      ascendancy: 1,
      points: 3,
    });
  });
});

describe("tree keyboard zoom", () => {
  it("zooms in and out about the center, and 0 fits the tree again", () => {
    const canvas = renderTree([]);
    const tree = screen.getByLabelText("Passive tree");
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "Node 9" } });
    const fit = matchRing(canvas);
    // The default canvas is 800x600. Node 9 is on the horizontal center line.
    expect(fit.y).toBe(300);
    const offset = fit.x - 400;

    fireEvent.keyDown(tree, { key: "+" });
    const zoomedIn = matchRing(canvas);
    expect(zoomedIn.x - 400).toBeCloseTo(offset * 1.25);
    expect(zoomedIn.y).toBeCloseTo(300);

    fireEvent.keyDown(tree, { key: "-" });
    fireEvent.keyDown(tree, { key: "-" });
    expect(matchRing(canvas).x - 400).toBeCloseTo(offset * 0.8);

    fireEvent.keyDown(tree, { key: "0" });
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
          class_start_paths: [],
          jewel_radii: [],
          threshold_sockets: [],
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
      class_start_paths: [],
      jewel_radii: [],
      threshold_sockets: [],
      timeless_nodes: [],
    });
  });
});
