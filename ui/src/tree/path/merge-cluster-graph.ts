// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ClusterGraphView, TreeGraphView } from "../../backend/types";

const EMPTY = 0;

function edgeKey(from: number, to: number): string {
  return `${Math.min(from, to)}:${Math.max(from, to)}`;
}

interface EdgeCollector {
  readonly seen: Set<string>;
  readonly edges: (readonly [number, number])[];
}

function appendUniqueEdges(
  source: readonly (readonly [number, number])[],
  collector: EdgeCollector,
  skipIds?: ReadonlySet<number>,
): void {
  for (const [from, to] of source) {
    const skipped = skipIds !== undefined && (skipIds.has(from) || skipIds.has(to));
    const key = edgeKey(from, to);
    if (!skipped && !collector.seen.has(key)) {
      collector.seen.add(key);
      collector.edges.push([from, to]);
    }
  }
}

/**
 * Merges build-specific `PoE` 1 cluster jewel nodes and edges onto the static passive tree graph.
 *
 * Returns `tree` unchanged when `cluster` is absent or empty. Any static node with an ID emitted
 * by `cluster` (such as a mounted child expansion socket) is replaced by its cluster node view.
 */
function mergeClusterGraph(tree: TreeGraphView, cluster?: ClusterGraphView): TreeGraphView {
  if (cluster === undefined || (cluster.nodes.length === EMPTY && cluster.edges.length === EMPTY)) {
    return tree;
  }
  const replacedIds = new Set(cluster.nodes.map((node) => node.id));
  const nodes = [...tree.nodes.filter((node) => !replacedIds.has(node.id)), ...cluster.nodes];
  const collector: EdgeCollector = { edges: [], seen: new Set() };
  appendUniqueEdges(tree.edges, collector, replacedIds);
  appendUniqueEdges(cluster.edges, collector);
  return { ...tree, edges: collector.edges, nodes };
}

/**
 * The mounted `PoE` 1 cluster jewel child sockets. Every socket of the cluster graph is one: the
 * outer expansion sockets are in the static tree, and the static tree view leaves out the child
 * sockets that have no mounted cluster jewel.
 */
function clusterSocketIds(cluster?: ClusterGraphView): ReadonlySet<number> {
  return new Set(
    (cluster?.nodes ?? []).filter((node) => node.kind === "socket").map((node) => node.id),
  );
}

export { clusterSocketIds, mergeClusterGraph };
