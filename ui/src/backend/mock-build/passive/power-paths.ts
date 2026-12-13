// Weapon sets are numbered 0, 1, and 2, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

// The search state and the graph maps are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, TreeGraphView, TreeNodeView } from "../../types";
import { adjacencyOf, staysMainOf } from "../../../tree/path/path-graph";

/** The allocation of a build that the path search starts from. */
interface PowerPathRequest {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly weaponSetNodes: readonly [readonly number[], readonly number[], readonly number[]];
  readonly weaponSet: AllocMode;
}

/** One node of the search, its distance, and whether its path is still on the main tree. */
interface PowerStep {
  readonly id: number;
  readonly distance: number;
  readonly onMain: boolean;
}

/** Breadth-first search state of the paths. */
interface PowerSearch {
  readonly nodes: ReadonlyMap<number, TreeNodeView>;
  readonly staysMain: ReadonlySet<number>;
  readonly weaponSet: AllocMode;
  readonly allocated: ReadonlySet<number>;
  readonly parents: Map<number, number>;
  readonly seen: Set<number>;
}

/** The weapon set (`1`, `2`, or `3`) of an allocated node, or `0` for main nodes. */
function nodeSet(request: PowerPathRequest, id: number): AllocMode {
  if (request.weaponSetNodes[0].includes(id)) {
    return 1;
  }
  if (request.weaponSetNodes[1].includes(id)) {
    return 2;
  }
  if (request.weaponSetNodes[2].includes(id)) {
    return 3;
  }
  return 0;
}

/** Allocated nodes that a new path can start from, as in the desktop backend. */
function anchors(request: PowerPathRequest, nodes: ReadonlyMap<number, TreeNodeView>): PowerStep[] {
  return [...new Set(request.allocated)]
    .filter((id) => nodes.has(id))
    .toSorted((left, right) => left - right)
    .map((id): PowerStep => ({ distance: 0, id, onMain: nodeSet(request, id) === 0 }))
    .filter((step) => step.onMain || nodeSet(request, step.id) === request.weaponSet);
}

/**
 * Whether a path can go from `from` onto `next` (`canTraverse`): it does not leave a mastery,
 * enter a start, or cross into another ascendancy.
 */
function canTraverse(search: PowerSearch, from: PowerStep, next: TreeNodeView): boolean {
  const node = search.nodes.get(from.id);
  if (node === undefined || node.kind === "mastery" || next.kind === "start") {
    return false;
  }
  const sameAscendancy = (node.ascendancy_name ?? "") === (next.ascendancy_name ?? "");
  return sameAscendancy || (from.distance === 0 && !next.ascendancy);
}

/**
 * Whether a weapon-set path breaks the main-tree rules on the step onto `next`: a path does not
 * cross a main-only node, and a path that left the main tree cannot reach one.
 */
function breaksSetRules(search: PowerSearch, from: PowerStep, onMain: boolean): boolean {
  if (search.weaponSet === 0) {
    return false;
  }
  const crossesMainOnly = from.distance > 0 && search.staysMain.has(from.id);
  return crossesMainOnly || (onMain && !from.onMain);
}

/** The step onto `next`, or `undefined` when a path cannot take it. */
function stepOnto(search: PowerSearch, from: PowerStep, next: number): PowerStep | undefined {
  const node = search.nodes.get(next);
  if (search.allocated.has(next) || search.seen.has(next) || node === undefined) {
    return undefined;
  }
  const onMain = search.weaponSet === 0 || search.staysMain.has(next);
  if (!canTraverse(search, from, node) || breaksSetRules(search, from, onMain)) {
    return undefined;
  }
  return { distance: from.distance + 1, id: next, onMain };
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
 * The shortest allocation path of each reachable unallocated node, as the desktop backend finds
 * it (`PassiveSpec:BuildAllDependsAndPaths`). Each path ends with its node.
 */
function powerPaths(request: PowerPathRequest): ReadonlyMap<number, readonly number[]> {
  const nodes = new Map(request.tree.nodes.map((node) => [node.id, node]));
  const adjacency = adjacencyOf(request.tree.edges);
  const queue = anchors(request, nodes);
  const search: PowerSearch = {
    allocated: new Set(request.allocated),
    nodes,
    parents: new Map(),
    seen: new Set(queue.map((step) => step.id)),
    staysMain: staysMainOf(request.tree.nodes),
    weaponSet: request.weaponSet,
  };
  for (const current of queue) {
    const steps = (adjacency.get(current.id) ?? []).flatMap((next) => {
      const step = stepOnto(search, current, next);
      if (step !== undefined) {
        search.seen.add(next);
        search.parents.set(next, current.id);
      }
      return step ?? [];
    });
    queue.push(...steps);
  }
  return new Map([...search.parents.keys()].map((id) => [id, pathTo(search.parents, id)]));
}

export { powerPaths };
