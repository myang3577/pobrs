// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and coordinates read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { ClusterGraphView, TreeGraphView, TreeNodeView } from "../../backend/types";
import { clusterSocketIds, mergeClusterGraph } from "./merge-cluster-graph";
import { describe, expect, it } from "vitest";

function makeNode(id: number, x: number, kind: TreeNodeView["kind"] = "normal"): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind,
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    x,
    y: 0,
  };
}

const BASE_TREE: TreeGraphView = {
  arcs: [],
  edges: [
    [1, 2491],
    [2491, 10_532],
  ],
  nodes: [makeNode(1, 0, "start"), makeNode(2491, 100, "socket"), makeNode(10_532, 999, "socket")],
  version: "3_30",
};

describe(mergeClusterGraph, () => {
  it("returns the base tree unchanged when cluster graph is absent or empty", () => {
    expect(mergeClusterGraph(BASE_TREE)).toBe(BASE_TREE);
    expect(mergeClusterGraph(BASE_TREE, { edges: [], nodes: [] })).toBe(BASE_TREE);
  });

  it("concatenates cluster nodes and edges and replaces overridden child sockets", () => {
    const cluster: ClusterGraphView = {
      edges: [
        [2491, 65_536],
        [65_536, 10_532],
        [2491, 65_536],
      ],
      nodes: [makeNode(65_536, 200, "normal"), makeNode(10_532, 300, "socket")],
    };
    const merged = mergeClusterGraph(BASE_TREE, cluster);
    expect(merged.nodes.map((node) => [node.id, node.x])).toStrictEqual([
      [1, 0],
      [2491, 100],
      [65_536, 200],
      [10_532, 300],
    ]);
    expect(merged.edges).toStrictEqual([
      [1, 2491],
      [2491, 65_536],
      [65_536, 10_532],
    ]);
  });
});

describe(clusterSocketIds, () => {
  it("lists the mounted child sockets of the cluster graph, with their static tree IDs", () => {
    const cluster: ClusterGraphView = {
      edges: [],
      nodes: [makeNode(65_536, 200, "normal"), makeNode(10_532, 300, "socket")],
    };
    expect([...clusterSocketIds(cluster)]).toStrictEqual([10_532]);
    expect(clusterSocketIds(cluster).has(2491)).toBe(false);
    expect(clusterSocketIds().size).toBe(0);
  });
});
