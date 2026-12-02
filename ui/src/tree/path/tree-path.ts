// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The search state and the graph maps are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The signature names the target, the allocated set, and the graph. The graph has two parts.
/* oxlint-disable eslint/max-params */

import type { TreeNodeKind, TreeNodeView } from "../../backend/types";

type Edges = readonly (readonly [number, number])[];

interface Graph {
  readonly adjacency: ReadonlyMap<number, readonly number[]>;
  readonly kinds: ReadonlyMap<number, TreeNodeKind>;
}

interface Search {
  readonly parents: Map<number, number>;
  readonly queue: number[];
  readonly seen: Set<number>;
}

/** Kinds that a path does not cross: a mastery is a leaf, and a class start has no points. */
const BLOCKED_KINDS: ReadonlySet<TreeNodeKind> = new Set(["mastery", "start"]);

const adjacencyCache = new WeakMap<Edges, ReadonlyMap<number, readonly number[]>>();
const kindCache = new WeakMap<readonly TreeNodeView[], ReadonlyMap<number, TreeNodeKind>>();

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

/** An allocated node that a path can start from. A mastery is a leaf and anchors nothing. */
function isAnchor(graph: Graph, allocated: ReadonlySet<number>, id: number): boolean {
  return allocated.has(id) && graph.kinds.get(id) !== "mastery";
}

function isCrossable(graph: Graph, id: number): boolean {
  const kind = graph.kinds.get(id);
  return kind !== undefined && !BLOCKED_KINDS.has(kind);
}

/** Nodes from `from` back to the target, in order, by the parent links of the search. */
function chainToTarget(parents: ReadonlyMap<number, number>, from: number): readonly number[] {
  const chain = [from];
  let next = parents.get(from);
  while (next !== undefined) {
    chain.push(next);
    next = parents.get(next);
  }
  return chain;
}

function enqueueNeighbors(
  graph: Graph,
  search: Search,
  current: number,
  neighbors: readonly number[],
): void {
  for (const id of neighbors) {
    if (!search.seen.has(id) && isCrossable(graph, id)) {
      search.seen.add(id);
      search.parents.set(id, current);
      search.queue.push(id);
    }
  }
}

/** Breadth-first search from the target. The first node that touches an allocated node ends it. */
function searchPath(
  graph: Graph,
  allocated: ReadonlySet<number>,
  targetId: number,
): readonly number[] | undefined {
  const search: Search = { parents: new Map(), queue: [targetId], seen: new Set([targetId]) };
  for (const current of search.queue) {
    const neighbors = graph.adjacency.get(current) ?? [];
    if (neighbors.some((id) => isAnchor(graph, allocated, id))) {
      return chainToTarget(search.parents, current);
    }
    enqueueNeighbors(graph, search, current, neighbors);
  }
  return undefined;
}

/** A mastery is a leaf: it can only be allocated next to an allocated node. */
function masteryPath(
  graph: Graph,
  allocated: ReadonlySet<number>,
  targetId: number,
): readonly number[] | undefined {
  const next = graph.adjacency.get(targetId) ?? [];
  if (next.some((id) => isAnchor(graph, allocated, id))) {
    return [targetId];
  }
  return undefined;
}

/**
 * The unallocated nodes of the shortest path from an allocated node to the target. The path
 * starts next to the allocated node and ends with the target. It does not cross masteries or
 * class starts, and a mastery is not a starting point.
 *
 * The path is `[targetId]` when the target is next to an allocated node. The path is empty when
 * the target is allocated. The result is `undefined` when no valid path exists: no node is
 * allocated, the target is a class start, or no route reaches an allocated node.
 */
function shortestPathToAllocated(
  targetId: number,
  allocated: ReadonlySet<number>,
  nodes: readonly TreeNodeView[],
  edges: Edges,
): readonly number[] | undefined {
  if (allocated.has(targetId)) {
    return [];
  }
  const graph: Graph = { adjacency: adjacencyOf(edges), kinds: kindsOf(nodes) };
  const kind = graph.kinds.get(targetId);
  if (allocated.size === 0 || kind === undefined || kind === "start") {
    return undefined;
  }
  if (kind === "mastery") {
    return masteryPath(graph, allocated, targetId);
  }
  return searchPath(graph, allocated, targetId);
}

export { shortestPathToAllocated };
