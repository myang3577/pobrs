// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import type { TreeNodeView } from "../../backend/types";
import type { ViewTransform } from "../tree-geometry";
import { fitAllocatedTransform } from "./fit-allocated";
import { fitTransform } from "../tree-geometry";

const SIZE = { height: 600, width: 800 };

function node(id: number, x: number, y: number): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind: "normal",
    mastery_effects: [],
    name: "",
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x,
    y,
  };
}

const NODES = [node(1, -1000, 0), node(2, 1000, 0), node(3, 100, 100), node(4, 300, 100)];

function fitted(allocated: readonly number[]): ViewTransform {
  const view = fitAllocatedTransform(NODES, allocated, SIZE);
  if (view === undefined) {
    throw new Error("no view");
  }
  return view;
}

describe(fitAllocatedTransform, () => {
  it("has nothing to fit when no node of the tree is allocated", () => {
    expect(fitAllocatedTransform(NODES, [], SIZE)).toBeUndefined();
    expect(fitAllocatedTransform(NODES, [99], SIZE)).toBeUndefined();
  });

  it("centers the allocated nodes and zooms in on them", () => {
    const view = fitted([3, 4]);

    expect(view.scale).toBeGreaterThan(fitTransform(NODES, SIZE).scale);
    // The middle of the allocated box, (200, 100), is the middle of the canvas.
    expect(view.offsetX + 200 * view.scale).toBeCloseTo(400);
    expect(view.offsetY + 100 * view.scale).toBeCloseTo(300);
  });

  it("keeps a single allocated node in the canvas center", () => {
    const view = fitted([1]);

    expect(view.offsetX).toBeCloseTo(400 + 1000 * view.scale);
    expect(view.offsetY).toBeCloseTo(300);
  });
});
