// Weapon sets are numbered 0, 1, and 2, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

// The search state and the graph maps are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, TreeGraphView, TreeNodeView } from "../../backend/types";
import { adjacencyOf, staysMainOf } from "./path-graph";

/** Longest allocation path, in points, that a candidate can need, as in the desktop backend. */
const MAX_POWER_PATH_POINTS = 10;

/** Most candidates that one request evaluates. The nearest candidates come first. */
const MAX_POWER_CANDIDATES = 256;

/** The allocation of a build that the candidate search starts from. */
interface PowerCandidateRequest {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly set1: readonly number[];
  readonly set2: readonly number[];
  readonly weaponSet: AllocMode;
}

/** One node of the search, and whether its path is still on the main tree. */
interface PowerStep {
  readonly id: number;
  readonly onMain: boolean;
  readonly depth: number;
}

/** Breadth-first search state of the candidate paths. */
interface PowerSearch {
  readonly adjacency: ReadonlyMap<number, readonly number[]>;
  readonly nodes: ReadonlyMap<number, TreeNodeView>;
  readonly staysMain: ReadonlySet<number>;
  readonly weaponSet: AllocMode;
  readonly allocated: ReadonlySet<number>;
  readonly candidates: number[];
  readonly parents: Map<number, number>;
  readonly queue: PowerStep[];
  readonly seen: Set<number>;
}

/** The weapon set (`1` or `2`) of an allocated node, or `0` for main nodes. */
function nodeSet(request: PowerCandidateRequest, id: number): AllocMode {
  if (request.set1.includes(id)) {
    return 1;
  }
  if (request.set2.includes(id)) {
    return 2;
  }
  return 0;
}

/**
 * Allocated nodes that a new path can start from, in ascending order like the desktop backend.
 * Main mode does not use weapon-set nodes. Masteries and nodes outside the tree are left out.
 */
function anchors(
  request: PowerCandidateRequest,
  nodes: ReadonlyMap<number, TreeNodeView>,
): PowerStep[] {
  return [...new Set(request.allocated)]
    .filter((id) => {
      const kind = nodes.get(id)?.kind;
      return kind !== undefined && kind !== "mastery";
    })
    .toSorted((left, right) => left - right)
    .map((id): PowerStep => ({ depth: 0, id, onMain: nodeSet(request, id) === 0 }))
    .filter((step) => step.onMain || nodeSet(request, step.id) === request.weaponSet);
}

/**
 * The step onto `next`, or `undefined` when a path cannot cross it. In weapon-set mode, new
 * travel nodes join the set, so a path that left the main tree cannot reach a main-only node.
 */
function stepOnto(search: PowerSearch, from: PowerStep, next: number): PowerStep | undefined {
  const node = search.nodes.get(next);
  if (search.allocated.has(next) || search.seen.has(next) || node === undefined) {
    return undefined;
  }
  if (node.ascendancy || node.kind === "mastery" || node.kind === "start") {
    return undefined;
  }
  const onMain = search.weaponSet === 0 || search.staysMain.has(next);
  if (onMain && search.weaponSet > 0 && !from.onMain) {
    return undefined;
  }
  return { depth: from.depth + 1, id: next, onMain };
}

function visit(search: PowerSearch, from: PowerStep, next: number): void {
  const step = stepOnto(search, from, next);
  if (step === undefined) {
    return;
  }
  search.seen.add(next);
  search.parents.set(next, from.id);
  // In weapon-set mode, a path can end at a main-only node but cannot cross it.
  if (search.weaponSet === 0 || !step.onMain) {
    search.queue.push(step);
  }
  const kind = search.nodes.get(next)?.kind;
  if (kind === "notable" || kind === "keystone") {
    search.candidates.push(next);
  }
}

/** Nodes from the anchor side to `target`. The anchor itself is not part of the path. */
function pathTo(parents: ReadonlyMap<number, number>, target: number): readonly number[] {
  const path = [target];
  let parent = parents.get(target);
  while (parent !== undefined && parents.has(parent)) {
    path.unshift(parent);
    parent = parents.get(parent);
  }
  return path;
}

/**
 * Shortest allocation paths to the nearest unallocated notables and keystones, as the desktop
 * backend finds them for the node power heatmap. Each path ends with its candidate.
 */
function powerCandidatePaths(request: PowerCandidateRequest): readonly (readonly number[])[] {
  const nodes = new Map(request.tree.nodes.map((node) => [node.id, node]));
  const queue = anchors(request, nodes);
  const search: PowerSearch = {
    adjacency: adjacencyOf(request.tree.edges),
    allocated: new Set(request.allocated),
    candidates: [],
    nodes,
    parents: new Map(),
    queue,
    seen: new Set(queue.map((step) => step.id)),
    staysMain: staysMainOf(request.tree.nodes),
    weaponSet: request.weaponSet,
  };
  for (const current of search.queue) {
    if (current.depth < MAX_POWER_PATH_POINTS) {
      for (const next of search.adjacency.get(current.id) ?? []) {
        visit(search, current, next);
      }
    }
  }
  return search.candidates
    .slice(0, MAX_POWER_CANDIDATES)
    .map((target) => pathTo(search.parents, target));
}

export { powerCandidatePaths };
