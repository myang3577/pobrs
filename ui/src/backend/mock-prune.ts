// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView } from "./types";

/** Neighbors of each node. A mastery is a leaf, so it has none. */
function walkableNeighbors(tree: TreeGraphView): ReadonlyMap<number, readonly number[]> {
  const masteries = new Set(
    tree.nodes.filter((node) => node.kind === "mastery").map((node) => node.id),
  );
  const neighbors = new Map<number, number[]>();
  function link(from: number, to: number): void {
    if (!masteries.has(from)) {
      neighbors.set(from, [...(neighbors.get(from) ?? []), to]);
    }
  }
  for (const [from, to] of tree.edges) {
    link(from, to);
    link(to, from);
  }
  return neighbors;
}

/** Allocated nodes that a chain of allocated nodes links to an allocated class start. */
function linkedToStart(tree: TreeGraphView, allocated: ReadonlySet<number>): ReadonlySet<number> {
  const neighbors = walkableNeighbors(tree);
  const starts = tree.nodes.filter((node) => node.kind === "start" && allocated.has(node.id));
  const visited = new Set(starts.map((node) => node.id));
  for (const current of visited) {
    for (const next of neighbors.get(current) ?? []) {
      if (allocated.has(next)) {
        visited.add(next);
      }
    }
  }
  return visited;
}

/**
 * The allocated nodes after unallocating a node. Nodes that were linked to a class start only
 * through it go too, as in the backend. Throws for a class start.
 */
function unallocateNode(
  allocated: readonly number[],
  nodeId: number,
  tree: TreeGraphView,
): readonly number[] {
  if (tree.nodes.some((node) => node.id === nodeId && node.kind === "start")) {
    throw new Error("invalid input: the class start node cannot be unallocated");
  }
  const before = linkedToStart(tree, new Set(allocated));
  const rest = allocated.filter((id) => id !== nodeId);
  const after = linkedToStart(tree, new Set(rest));
  return rest.filter((id) => !before.has(id) || after.has(id));
}

export { unallocateNode };
