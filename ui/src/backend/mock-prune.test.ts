// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { TreeGraphView, TreeNodeKind } from "./types";
import { describe, expect, it } from "vitest";
import { unallocateNode } from "./mock-prune";

function node(id: number, kind: TreeNodeKind = "normal"): TreeGraphView["nodes"][number] {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind,
    mastery_effects: [],
    name: `n${id}`,
    stats: [],
    x: id,
    y: 0,
  };
}

// The chain 1 - 2 - 3 - 4 with the branch 2 - 5 and the mastery 6 at node 3. Node 1 is the start.
const TREE: TreeGraphView = {
  edges: [
    [1, 2],
    [2, 3],
    [3, 4],
    [2, 5],
    [3, 6],
  ],
  nodes: [node(1, "start"), node(2), node(3), node(4), node(5), node(6, "mastery")],
  version: "test",
};

describe(unallocateNode, () => {
  it("removes the nodes that lose their link to the class start", () => {
    expect(unallocateNode([1, 2, 3, 4, 5, 6], 3, TREE)).toStrictEqual([1, 2, 5]);
    expect(unallocateNode([1, 2, 3, 4, 5, 6], 2, TREE)).toStrictEqual([1]);
  });

  it("keeps the nodes that stay linked, and the leaf nodes", () => {
    expect(unallocateNode([1, 2, 3, 4, 5, 6], 4, TREE)).toStrictEqual([1, 2, 3, 5, 6]);
    expect(unallocateNode([1, 2, 3, 6], 6, TREE)).toStrictEqual([1, 2, 3]);
  });

  it("keeps nodes that were not linked before", () => {
    expect(unallocateNode([1, 2, 99], 2, TREE)).toStrictEqual([1, 99]);
  });

  it("does not unallocate the class start", () => {
    expect(() => unallocateNode([1, 2], 1, TREE)).toThrow("class start");
  });
});
