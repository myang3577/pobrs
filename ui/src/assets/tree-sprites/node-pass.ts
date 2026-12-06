// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FrameState, NodeArtInput } from "./node-art";
import type { TreeGraphView, TreeNodeView } from "../../backend/types";

/** What the art inputs of the nodes depend on. A part of the tree draw state. */
interface NodePassState {
  readonly graph: TreeGraphView;
  readonly allocated: ReadonlySet<number>;
  /** The unallocated nodes of the previewed path. */
  readonly path: ReadonlySet<number>;
  readonly hoverId: number | undefined;
  readonly clusterSockets: ReadonlySet<number>;
  readonly annotations?: { readonly anointed: ReadonlyMap<number, unknown> } | undefined;
  /** The item text of the jewel in each socket, by node ID. */
  readonly socketJewels?: ReadonlyMap<number, string> | undefined;
}

const neighborCache = new WeakMap<TreeGraphView["edges"], ReadonlyMap<number, readonly number[]>>();

function addNeighbor(neighbors: Map<number, number[]>, id: number, other: number): void {
  const list = neighbors.get(id);
  if (list === undefined) {
    neighbors.set(id, [other]);
  } else {
    list.push(other);
  }
}

function neighborsOf(graph: TreeGraphView): ReadonlyMap<number, readonly number[]> {
  let neighbors = neighborCache.get(graph.edges);
  if (neighbors === undefined) {
    const built = new Map<number, number[]>();
    for (const [from, to] of graph.edges) {
      addNeighbor(built, from, to);
      addNeighbor(built, to, from);
    }
    neighbors = built;
    neighborCache.set(graph.edges, neighbors);
  }
  return neighbors;
}

/** Whether an allocated node is next to the node. */
function isConnected(state: NodePassState, id: number): boolean {
  return (neighborsOf(state.graph).get(id) ?? []).some((other) => state.allocated.has(other));
}

/** Upstream draws a hovered node with its allocated frame, and path nodes as can-allocate. */
function frameState(state: NodePassState, id: number, allocated: boolean): FrameState {
  if (allocated || state.hoverId === id) {
    return "alloc";
  }
  if (state.path.has(id)) {
    return "path";
  }
  return "unalloc";
}

/** The art input of the node. Adjacency is only looked up for masteries. */
function nodeArtInput(state: NodePassState, node: TreeNodeView): NodeArtInput {
  const allocated = state.allocated.has(node.id);
  return {
    allocated,
    anointed: state.annotations?.anointed.has(node.id) ?? false,
    clusterSocket: state.clusterSockets.has(node.id),
    connected: node.kind === "mastery" && !allocated && isConnected(state, node.id),
    jewel: state.socketJewels?.get(node.id),
    node,
    state: frameState(state, node.id, allocated),
  };
}

export { nodeArtInput };
