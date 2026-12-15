// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { AllocMode, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { EMPTY_TRACE, stepTrace } from "./trace-path";
import { adjacencyOf, kindsOf } from "./path-graph";
import { describe, expect, it } from "vitest";
import { countUnallocatedNodes } from "./use-tree-path";
import { shortestPathToAllocated } from "./tree-path";
import { treeNodeView } from "../../testing/fixtures/tree-node";

function node(id: number, kind: TreeNodeKind = "normal"): TreeNodeView {
  return treeNodeView({ id, kind, name: `n${id}`, x: id });
}

const NODES = [
  node(1),
  node(2),
  node(3),
  node(4, "notable"),
  node(5, "mastery"),
  node(6, "start"),
  node(7),
  node(9),
];

// The chain 1-2-3-4 is the long route. The mastery 5 and the class start 6 are short cuts.
const EDGES: readonly (readonly [number, number])[] = [
  [1, 2],
  [2, 3],
  [3, 4],
  [1, 5],
  [5, 4],
  [1, 6],
  [6, 7],
  [7, 4],
];

function pathTo(target: number, allocated: readonly number[]): readonly number[] | undefined {
  return shortestPathToAllocated(target, new Set(allocated), NODES, EDGES);
}

describe(shortestPathToAllocated, () => {
  it("returns only the target next to an allocated node", () => {
    expect(pathTo(4, [3])).toStrictEqual([4]);
    expect(pathTo(2, [1])).toStrictEqual([2]);
  });

  it("returns the nodes from the allocated side to the target", () => {
    expect(pathTo(4, [1])).toStrictEqual([2, 3, 4]);
    expect(pathTo(3, [1])).toStrictEqual([2, 3]);
  });

  it("starts from the nearest allocated node", () => {
    expect(pathTo(4, [1, 2])).toStrictEqual([3, 4]);
  });

  it("returns no path when no node is allocated", () => {
    expect(pathTo(4, [])).toBeUndefined();
  });

  it("returns no path when no route reaches an allocated node", () => {
    expect(pathTo(9, [1])).toBeUndefined();
    expect(pathTo(4, [9])).toBeUndefined();
  });

  it("does not start a path from an allocated mastery", () => {
    // 5 is a mastery next to 4 and 1. Only the mastery is allocated.
    expect(pathTo(4, [5])).toBeUndefined();
    expect(pathTo(2, [5])).toBeUndefined();
    // With the normal node 1 also allocated, the path ignores the mastery as a bridge.
    expect(pathTo(4, [5, 1])).toStrictEqual([2, 3, 4]);
  });

  it("does not cross masteries or class starts", () => {
    // Through 5 the path is [5, 4], through 6 and 7 it is [6, 7, 4]. Both are shorter than 3.
    expect(pathTo(4, [1])).toStrictEqual([2, 3, 4]);
    expect(pathTo(7, [1])).toStrictEqual([2, 3, 4, 7]);
  });

  it("allows a mastery next to an allocated node, and no class start", () => {
    expect(pathTo(5, [4])).toStrictEqual([5]);
    expect(pathTo(5, [9])).toBeUndefined();
    expect(pathTo(6, [1])).toBeUndefined();
  });

  it("does not path through an unallocated class start toward another node", () => {
    expect(pathTo(7, [1])).toStrictEqual([2, 3, 4, 7]);
  });

  it("returns no node for an allocated target", () => {
    expect(pathTo(1, [1])).toStrictEqual([]);
  });
});

describe("locked nodes", () => {
  // 1 and 3 show. The short route 1-2-3 crosses 2, which needs 9. The long route is 1-4-5-3.
  const LOCKED_NODES = [
    node(1),
    treeNodeView({ id: 2, kind: "notable", unlock_nodes: [9] }),
    node(3),
    node(4),
    node(5),
    node(9),
  ];
  const LOCKED_EDGES: readonly (readonly [number, number])[] = [
    [1, 2],
    [2, 3],
    [1, 4],
    [4, 5],
    [5, 3],
  ];
  function lockedPath(target: number, allocated: readonly number[]): readonly number[] | undefined {
    return shortestPathToAllocated(target, new Set(allocated), LOCKED_NODES, LOCKED_EDGES);
  }

  it("does not cross a node whose unlock constraint is unmet", () => {
    expect(lockedPath(3, [1])).toStrictEqual([4, 5, 3]);
    expect(lockedPath(3, [1, 9])).toStrictEqual([2, 3]);
  });

  it("does not end at a locked node", () => {
    expect(lockedPath(2, [1])).toBeUndefined();
    expect(lockedPath(2, [1, 9])).toStrictEqual([2]);
  });

  it("does not start from an allocated locked node, which still has an empty path", () => {
    expect(lockedPath(3, [2])).toBeUndefined();
    expect(lockedPath(2, [2])).toStrictEqual([]);
  });

  it("does not let a Shift trace reach a locked node", () => {
    const graph = {
      adjacency: adjacencyOf(LOCKED_EDGES),
      kinds: kindsOf(LOCKED_NODES),
      pathTo: (id: number): readonly number[] | undefined => lockedPath(id, [1]),
    };
    const trace = stepTrace(stepTrace(EMPTY_TRACE, 3, graph), 2, graph);

    expect(trace.nodes).toStrictEqual([4, 5, 3]);
    expect(trace.rejected).toBe(true);
  });
});

describe("weapon-set pathing", () => {
  it("isolates Set 1 and Set 2 paths and promotes weapon-set branches in Main mode", () => {
    // Chain 1(main) - 2(set1) - 3(set1) - 4(target).
    const set1Only = new Set([2, 3]);
    const empty = new Set<number>();

    // Set 1 can continue directly from Set 1 anchor node 3.
    expect(
      shortestPathToAllocated(4, new Set([1, 2, 3]), NODES, EDGES, {
        mode: 1,
        set1: set1Only,
        set2: empty,
      }),
    ).toStrictEqual([4]);

    // Set 2 cannot anchor on or cross Set 1 nodes [2, 3]; only main node 1 is valid, and no
    // Unallocated route connects 1 to 4 without crossing blocked mastery/start or set1 nodes.
    expect(
      shortestPathToAllocated(4, new Set([1, 2, 3]), NODES, EDGES, {
        mode: 2,
        set1: set1Only,
        set2: empty,
      }),
    ).toBeUndefined();

    // Main mode promotes the Set 1 branch [2, 3] along with target 4, spending only 1 new point.
    const promoted = shortestPathToAllocated(4, new Set([1, 2, 3]), NODES, EDGES, {
      mode: 0,
      set1: set1Only,
      set2: empty,
    });
    expect(promoted).toStrictEqual([2, 3, 4]);
    expect(countUnallocatedNodes([2, 3, 4], new Set([1, 2, 3]))).toBe(1);
  });

  // 1(main) - 2(normal) - 3(keystone) - 4(normal); 1(main) - 5(socket) - 6(normal)
  const mainRuleNodes: readonly TreeNodeView[] = [
    node(1),
    node(2),
    node(3, "keystone"),
    node(4),
    node(5, "socket"),
    node(6),
  ];
  const mainRuleEdges: readonly (readonly [number, number])[] = [
    [1, 2],
    [2, 3],
    [3, 4],
    [1, 5],
    [5, 6],
  ];
  function setPath(
    target: number,
    allocated: readonly number[],
    sets: { readonly mode: AllocMode; readonly set1?: readonly number[] },
  ): readonly number[] | undefined {
    return shortestPathToAllocated(target, new Set(allocated), mainRuleNodes, mainRuleEdges, {
      mode: sets.mode,
      set1: new Set(sets.set1),
      set2: new Set(),
    });
  }

  it("blocks main-only nodes behind weapon-set bridges in set mode", () => {
    expect(setPath(3, [1], { mode: 1 })).toBeUndefined();
    expect(setPath(3, [1, 2], { mode: 1, set1: [2] })).toBeUndefined();
    expect(setPath(4, [1], { mode: 1 })).toBeUndefined();
    expect(setPath(3, [1, 2], { mode: 0, set1: [2] })).toStrictEqual([2, 3]);
  });

  it("ends a set path at a main-only node on main but does not cross it", () => {
    expect(setPath(5, [1], { mode: 1 })).toStrictEqual([5]);
    expect(setPath(6, [1], { mode: 1 })).toBeUndefined();
    expect(setPath(6, [1], { mode: 0 })).toStrictEqual([5, 6]);
    expect(setPath(6, [1, 5], { mode: 1 })).toStrictEqual([6]);
  });
});
