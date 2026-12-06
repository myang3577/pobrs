// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView } from "./types";

const EMPTY = 0;

interface MockWeaponSets {
  readonly set1: readonly number[];
  readonly set2: readonly number[];
}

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

function addSetReachable(
  tree: TreeGraphView,
  sets: { readonly mainOnly: ReadonlySet<number>; readonly setNodes: ReadonlySet<number> },
  keep: Set<number>,
): void {
  const allowed = new Set([...sets.mainOnly, ...sets.setNodes]);
  for (const id of linkedToStart(tree, allowed)) {
    if (sets.setNodes.has(id) || sets.mainOnly.has(id)) {
      keep.add(id);
    }
  }
}

/** Allocated nodes reachable under their own weapon-set graph (`main`, `set1`, `set2`). */
function linkedByWeaponSet(
  tree: TreeGraphView,
  allocated: readonly number[],
  sets?: MockWeaponSets,
): ReadonlySet<number> {
  if (sets === undefined || (sets.set1.length === EMPTY && sets.set2.length === EMPTY)) {
    return linkedToStart(tree, new Set(allocated));
  }
  const set1 = new Set(sets.set1.filter((id) => allocated.includes(id)));
  const set2 = new Set(sets.set2.filter((id) => allocated.includes(id)));
  const mainOnly = new Set(allocated.filter((id) => !set1.has(id) && !set2.has(id)));
  const keep = new Set(linkedToStart(tree, mainOnly));
  addSetReachable(tree, { mainOnly, setNodes: set1 }, keep);
  addSetReachable(tree, { mainOnly, setNodes: set2 }, keep);
  return keep;
}

/**
 * The allocated nodes after unallocating a node with optional weapon-set isolation. Nodes that
 * lose their link to a class start go too, as in the backend. Throws for a class start.
 */
function unallocateNodeWithSets(
  allocated: readonly number[],
  nodeId: number,
  context: { readonly tree: TreeGraphView; readonly sets?: MockWeaponSets | undefined },
): readonly number[] {
  const { sets, tree } = context;
  if (tree.nodes.some((node) => node.id === nodeId && node.kind === "start")) {
    throw new Error("invalid input: the class start node cannot be unallocated");
  }
  const before = linkedByWeaponSet(tree, allocated, sets);
  const rest = allocated.filter((id) => id !== nodeId);
  const after = linkedByWeaponSet(tree, rest, sets);
  return rest.filter((id) => !before.has(id) || after.has(id));
}

/** Unallocates a node from a plain main-tree allocation, pruning disconnected nodes. */
function unallocateNode(
  allocated: readonly number[],
  nodeId: number,
  tree: TreeGraphView,
): readonly number[] {
  return unallocateNodeWithSets(allocated, nodeId, { tree });
}

export { unallocateNode, unallocateNodeWithSets };
