// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView } from "../../../backend/types";

type TreeEdge = TreeGraphView["edges"][number];

const edgeIndexCache = new WeakMap<
  TreeGraphView["edges"],
  ReadonlyMap<number, readonly number[]>
>();

function addEdgeIndex(index: Map<number, number[]>, id: number, edge: number): void {
  const list = index.get(id);
  if (list === undefined) {
    index.set(id, [edge]);
  } else {
    list.push(edge);
  }
}

/** The positions in `edges` of the edges of each node. The index is built once for each list. */
function edgeIndexOf(edges: TreeGraphView["edges"]): ReadonlyMap<number, readonly number[]> {
  let index = edgeIndexCache.get(edges);
  if (index === undefined) {
    const built = new Map<number, number[]>();
    for (const [position, [from, to]] of edges.entries()) {
      addEdgeIndex(built, from, position);
      addEdgeIndex(built, to, position);
    }
    index = built;
    edgeIndexCache.set(edges, index);
  }
  return index;
}

/** The positions of the edges of the nodes, in ascending order. */
function positionsOf(
  index: ReadonlyMap<number, readonly number[]>,
  ids: ReadonlySet<number>,
): readonly number[] {
  const positions = new Set<number>();
  for (const id of ids) {
    for (const position of index.get(id) ?? []) {
      positions.add(position);
    }
  }
  return [...positions].toSorted((left, right) => left - right);
}

/**
 * The edges that touch one of the nodes, in graph order. A hover changes only a few nodes, so this
 * avoids a scan of all edges of the tree.
 */
function edgesTouching(graph: TreeGraphView, ids: ReadonlySet<number>): readonly TreeEdge[] {
  const touching: TreeEdge[] = [];
  for (const position of positionsOf(edgeIndexOf(graph.edges), ids)) {
    const edge = graph.edges[position];
    if (edge !== undefined) {
      touching.push(edge);
    }
  }
  return touching;
}

export { edgesTouching };
export type { TreeEdge };
