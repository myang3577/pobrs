// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The search state and the graph maps are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The signature names the target, the allocated set, the graph, and optional weapon-set rules.
/* oxlint-disable eslint/max-params */

import type { AllocMode, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { adjacencyOf, kindsOf, staysMainOf, unlocksOf } from "./path-graph";
import type { Edges } from "./path-graph";

interface WeaponSetPathOptions {
  readonly mode: AllocMode;
  readonly set1: ReadonlySet<number>;
  readonly set2: ReadonlySet<number>;
  readonly set3?: ReadonlySet<number> | undefined;
}

interface Graph {
  readonly adjacency: ReadonlyMap<number, readonly number[]>;
  readonly kinds: ReadonlyMap<number, TreeNodeKind>;
  readonly staysMain: ReadonlySet<number>;
  readonly unlocks: ReadonlyMap<number, readonly number[]>;
}

interface Search {
  readonly parents: Map<number, number>;
  readonly queue: number[];
  readonly seen: Set<number>;
}

/** Kinds that a path does not cross: a mastery is a leaf, and a class start has no points. */
const BLOCKED_KINDS: ReadonlySet<TreeNodeKind> = new Set(["mastery", "start"]);
/** Unallocated kinds that a weapon-set path does not cross, because they are global. */
const GLOBAL_KINDS: ReadonlySet<TreeNodeKind> = new Set(["keystone", "socket"]);

/**
 * Whether the unlock constraint of a node is unmet. Upstream `PassiveSpec.lua` neither crosses
 * nor ends at such a node, and does not start a path from it.
 */
function isLocked(graph: Graph, allocated: ReadonlySet<number>, id: number): boolean {
  const unlocks = graph.unlocks.get(id);
  return unlocks !== undefined && !unlocks.every((unlock) => allocated.has(unlock));
}

function setOf(sets: WeaponSetPathOptions | undefined, id: number): AllocMode {
  if (sets === undefined) {
    return 0;
  }
  if (sets.set1.has(id)) {
    return 1;
  }
  if (sets.set2.has(id)) {
    return 2;
  }
  if (sets.set3?.has(id) === true) {
    return 3;
  }
  return 0;
}

/** An allocated node that a path can anchor on for the active allocation mode. */
function isCompatibleAnchor(
  graph: Graph,
  allocated: ReadonlySet<number>,
  sets: WeaponSetPathOptions | undefined,
  id: number,
  requireMain: boolean,
): boolean {
  if (!allocated.has(id) || graph.kinds.get(id) === "mastery" || isLocked(graph, allocated, id)) {
    return false;
  }
  if (sets === undefined || sets.mode === 0) {
    return true;
  }
  const nodeSet = setOf(sets, id);
  return nodeSet === 0 || (!requireMain && nodeSet === sets.mode);
}

function isCrossable(
  graph: Graph,
  allocated: ReadonlySet<number>,
  inSetMode: boolean,
  id: number,
): boolean {
  if (allocated.has(id) || isLocked(graph, allocated, id)) {
    return false;
  }
  const kind = graph.kinds.get(id);
  if (kind === undefined || BLOCKED_KINDS.has(kind)) {
    return false;
  }
  return !(inSetMode && GLOBAL_KINDS.has(kind));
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

function stepPromotion(
  graph: Graph,
  allocated: ReadonlySet<number>,
  sets: WeaponSetPathOptions,
  search: Search & { readonly anchorSet: AllocMode; readonly current: number },
): readonly number[] | undefined {
  for (const next of graph.adjacency.get(search.current) ?? []) {
    if (
      allocated.has(next) &&
      graph.kinds.get(next) !== "mastery" &&
      !isLocked(graph, allocated, next)
    ) {
      const nextSet = setOf(sets, next);
      if (nextSet === 0) {
        return chainToTarget(search.parents, search.current);
      }
      if (nextSet === search.anchorSet && !search.seen.has(next)) {
        search.seen.add(next);
        search.parents.set(next, search.current);
        search.queue.push(next);
      }
    }
  }
  return undefined;
}

/**
 * Shortest allocated branch inside `anchorSet` from any allocated main node to `anchorId`,
 * returned from main side to `anchorId` (inclusive). Used when Main mode promotes a weapon-set
 * branch back to main.
 */
function promotionBranch(
  graph: Graph,
  allocated: ReadonlySet<number>,
  sets: WeaponSetPathOptions,
  anchorId: number,
): readonly number[] {
  const anchorSet = setOf(sets, anchorId);
  if (anchorSet === 0) {
    return [];
  }
  const search: Search = { parents: new Map(), queue: [anchorId], seen: new Set([anchorId]) };
  for (const current of search.queue) {
    const found = stepPromotion(graph, allocated, sets, { ...search, anchorSet, current });
    if (found !== undefined) {
      return found;
    }
  }
  return [anchorId];
}

/** Picks a main anchor over a weapon-set anchor when both are adjacent to `current`. */
function bestAnchor(
  graph: Graph,
  allocated: ReadonlySet<number>,
  sets: WeaponSetPathOptions | undefined,
  neighbors: readonly number[],
  requireMain: boolean,
): number | undefined {
  const compatible = neighbors.filter((id) =>
    isCompatibleAnchor(graph, allocated, sets, id, requireMain),
  );
  return compatible.find((id) => setOf(sets, id) === 0) ?? compatible[0];
}

function withPromotion(
  graph: Graph,
  allocated: ReadonlySet<number>,
  sets: WeaponSetPathOptions | undefined,
  anchorId: number,
  path: readonly number[],
): readonly number[] {
  if (sets === undefined || sets.mode !== 0 || setOf(sets, anchorId) === 0) {
    return path;
  }
  return [...promotionBranch(graph, allocated, sets, anchorId), ...path];
}

function enqueueNeighbors(
  graph: Graph,
  allocated: ReadonlySet<number>,
  search: Search,
  current: number,
  neighbors: readonly number[],
  rules: { readonly inSetMode: boolean; readonly requireMain: boolean },
): void {
  for (const id of neighbors) {
    if (
      !search.seen.has(id) &&
      isCrossable(graph, allocated, rules.inSetMode, id) &&
      (!rules.requireMain || graph.staysMain.has(id))
    ) {
      search.seen.add(id);
      search.parents.set(id, current);
      search.queue.push(id);
    }
  }
}

/** Breadth-first search from the target. The first node that touches a valid anchor ends it. */
function searchPath(
  graph: Graph,
  allocated: ReadonlySet<number>,
  targetId: number,
  sets: WeaponSetPathOptions | undefined,
): readonly number[] | undefined {
  const inSetMode = sets !== undefined && sets.mode > 0;
  const search: Search = { parents: new Map(), queue: [targetId], seen: new Set([targetId]) };
  for (const current of search.queue) {
    const requireMain = inSetMode && graph.staysMain.has(current);
    const neighbors = graph.adjacency.get(current) ?? [];
    const anchor = bestAnchor(graph, allocated, sets, neighbors, requireMain);
    if (anchor !== undefined) {
      return withPromotion(graph, allocated, sets, anchor, chainToTarget(search.parents, current));
    }
    enqueueNeighbors(graph, allocated, search, current, neighbors, { inSetMode, requireMain });
  }
  return undefined;
}

/** A mastery is a leaf: it can only be allocated next to a compatible allocated node. */
function masteryPath(
  graph: Graph,
  allocated: ReadonlySet<number>,
  targetId: number,
  sets: WeaponSetPathOptions | undefined,
): readonly number[] | undefined {
  const next = graph.adjacency.get(targetId) ?? [];
  const anchor = bestAnchor(graph, allocated, sets, next, false);
  if (anchor !== undefined) {
    return withPromotion(graph, allocated, sets, anchor, [targetId]);
  }
  return undefined;
}

/**
 * The nodes of the shortest path from a compatible allocated node to the target. In `Main` mode
 * (`mode === 0`), anchoring on a weapon-set branch prepends that branch so it is promoted back to
 * main. In `Set 1`/`Set 2` mode, paths anchor only on main nodes and nodes of the active set, and
 * main-only nodes (`keystone`, `socket`, `ascendancy`) must reach a main anchor on the main graph.
 * Such a path can end at an unallocated keystone or socket but does not cross it. No path crosses,
 * ends at, or starts from a node whose unlock constraint is unmet.
 *
 * The path is empty when the target is allocated, and `undefined` when no valid route exists.
 */
function shortestPathToAllocated(
  targetId: number,
  allocated: ReadonlySet<number>,
  nodes: readonly TreeNodeView[],
  edges: Edges,
  sets?: WeaponSetPathOptions,
): readonly number[] | undefined {
  if (allocated.has(targetId)) {
    return [];
  }
  const graph: Graph = {
    adjacency: adjacencyOf(edges),
    kinds: kindsOf(nodes),
    staysMain: staysMainOf(nodes),
    unlocks: unlocksOf(nodes),
  };
  const kind = graph.kinds.get(targetId);
  if (
    allocated.size === 0 ||
    kind === undefined ||
    kind === "start" ||
    isLocked(graph, allocated, targetId)
  ) {
    return undefined;
  }
  if (kind === "mastery") {
    return masteryPath(graph, allocated, targetId, sets);
  }
  return searchPath(graph, allocated, targetId, sets);
}

export { shortestPathToAllocated };
