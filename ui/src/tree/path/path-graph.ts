// The graph maps are mutable types that the rule rejects.

import type { TreeNodeKind, TreeNodeView } from "../../backend/types";

type Edges = readonly (readonly [number, number])[];

/** Node kinds that always stay in the main tree in `PoE` 2 (`PassiveSpec.lua`). */
const STAYS_MAIN_KINDS: ReadonlySet<TreeNodeKind> = new Set(["keystone", "socket", "start"]);

const adjacencyCache = new WeakMap<Edges, ReadonlyMap<number, readonly number[]>>();
const kindCache = new WeakMap<readonly TreeNodeView[], ReadonlyMap<number, TreeNodeKind>>();
const staysMainCache = new WeakMap<readonly TreeNodeView[], ReadonlySet<number>>();
const unlockCache = new WeakMap<readonly TreeNodeView[], ReadonlyMap<number, readonly number[]>>();

/** Neighbors of each node. The cache lives as long as the edge list. */
function adjacencyOf(edges: Edges): ReadonlyMap<number, readonly number[]> {
  const cached = adjacencyCache.get(edges);
  if (cached !== undefined) {
    return cached;
  }
  const adjacency = new Map<number, number[]>();
  function link(from: number, to: number): void {
    const list = adjacency.get(from);
    if (list === undefined) {
      adjacency.set(from, [to]);
    } else {
      list.push(to);
    }
  }
  for (const [from, to] of edges) {
    link(from, to);
    link(to, from);
  }
  adjacencyCache.set(edges, adjacency);
  return adjacency;
}

function kindsOf(nodes: readonly TreeNodeView[]): ReadonlyMap<number, TreeNodeKind> {
  const cached = kindCache.get(nodes);
  if (cached !== undefined) {
    return cached;
  }
  const kinds = new Map(nodes.map((node) => [node.id, node.kind]));
  kindCache.set(nodes, kinds);
  return kinds;
}

function staysMainOf(nodes: readonly TreeNodeView[]): ReadonlySet<number> {
  const cached = staysMainCache.get(nodes);
  if (cached !== undefined) {
    return cached;
  }
  const mainOnly = nodes.filter((node) => node.ascendancy || STAYS_MAIN_KINDS.has(node.kind));
  const staysMain = new Set(mainOnly.map((node) => node.id));
  staysMainCache.set(nodes, staysMain);
  return staysMain;
}

/** The unlock nodes of each node that has an unlock constraint (`unlockConstraint.nodes`). */
function unlocksOf(nodes: readonly TreeNodeView[]): ReadonlyMap<number, readonly number[]> {
  const cached = unlockCache.get(nodes);
  if (cached !== undefined) {
    return cached;
  }
  const unlocks = new Map<number, readonly number[]>();
  for (const node of nodes) {
    if (node.unlock_nodes !== undefined) {
      unlocks.set(node.id, node.unlock_nodes);
    }
  }
  unlockCache.set(nodes, unlocks);
  return unlocks;
}

export { adjacencyOf, kindsOf, staysMainOf, unlocksOf };
export type { Edges };
