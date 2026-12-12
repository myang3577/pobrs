// The last index of a list reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// A trace is an ordered list of node IDs, and its steps are plain list edits.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeNodeKind } from "../../backend/types";

/** The path that the user traces while Shift is down, like upstream `PassiveTreeView.lua`. */
interface Trace {
  /** Nodes from the allocated tree to the last traced node. Empty before the first hover. */
  readonly nodes: readonly number[];
  /** The hovered node. `undefined` when the pointer is not over a node. */
  readonly hoverId: number | undefined;
  /** Whether the hovered node is not part of the trace, so it shows no tooltip or path. */
  readonly rejected: boolean;
}

/** What the trace needs to know about the tree. */
interface TraceGraph {
  /** The shortest path from the allocated nodes to a node. `undefined` when none exists. */
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  readonly adjacency: ReadonlyMap<number, readonly number[]>;
  readonly kinds: ReadonlyMap<number, TreeNodeKind>;
}

const EMPTY_TRACE: Trace = { hoverId: undefined, nodes: [], rejected: false };

function withLast(nodes: readonly number[], nodeId: number): readonly number[] {
  return [...nodes.filter((id) => id !== nodeId), nodeId];
}

/** Whether a hover on `nodeId` can join the end of the trace after `last`. */
function canFollow(
  trace: { readonly nodes: readonly number[]; readonly last: number },
  nodeId: number,
  graph: TraceGraph,
): boolean {
  const { last, nodes } = trace;
  if (!(graph.adjacency.get(nodeId) ?? []).includes(last)) {
    return false;
  }
  return nodes.includes(nodeId) || graph.kinds.get(last) !== "mastery";
}

/** The nodes after a hover on `nodeId`, or `undefined` when the hover does not extend the trace. */
function nextNodes(
  nodes: readonly number[],
  nodeId: number,
  graph: TraceGraph,
): readonly number[] | undefined {
  const path = graph.pathTo(nodeId);
  const last = nodes.at(-1);
  if (path === undefined || last === undefined) {
    return path;
  }
  if (last === nodeId) {
    return nodes;
  }
  if (!canFollow({ last, nodes }, nodeId, graph)) {
    return undefined;
  }
  return withLast(nodes, nodeId);
}

/**
 * The trace after the pointer moves to `hoverId`. The first hover starts the trace with the path
 * to the node. Later, a node next to the last traced node joins the end of the trace; other nodes
 * are rejected. A traced mastery ends the trace.
 */
function stepTrace(trace: Trace, hoverId: number | undefined, graph: TraceGraph): Trace {
  if (hoverId === undefined) {
    return { ...trace, hoverId, rejected: false };
  }
  const nodes = nextNodes(trace.nodes, hoverId, graph);
  if (nodes === undefined) {
    return { ...trace, hoverId, rejected: true };
  }
  return { hoverId, nodes, rejected: false };
}

export { EMPTY_TRACE, stepTrace };
export type { Trace, TraceGraph };
