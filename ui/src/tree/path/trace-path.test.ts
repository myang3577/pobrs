// Node IDs of the test graph read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { EMPTY_TRACE, stepTrace } from "./trace-path";
import type { Trace, TraceGraph } from "./trace-path";
import { describe, expect, it } from "vitest";
import type { TreeNodeKind } from "../../backend/types";

// Allocated 1. Chain 1-2-3-4, a side branch 2-5-4, and the mastery 6 next to 3 and 7.
const LINKS: readonly (readonly [number, number])[] = [
  [1, 2],
  [2, 3],
  [3, 4],
  [2, 5],
  [5, 4],
  [3, 6],
  [6, 7],
];

const PATHS: ReadonlyMap<number, readonly number[]> = new Map([
  [1, []],
  [2, [2]],
  [3, [2, 3]],
  [4, [2, 3, 4]],
  [5, [2, 5]],
  [6, [2, 3, 6]],
  // Another allocated node is next to 7.
  [7, [7]],
]);

function adjacency(): ReadonlyMap<number, readonly number[]> {
  const map = new Map<number, number[]>();
  for (const [from, to] of LINKS) {
    map.set(from, [...(map.get(from) ?? []), to]);
    map.set(to, [...(map.get(to) ?? []), from]);
  }
  return map;
}

const GRAPH: TraceGraph = {
  adjacency: adjacency(),
  kinds: new Map<number, TreeNodeKind>([[6, "mastery"]]),
  pathTo: (nodeId) => PATHS.get(nodeId),
};

function hoverAll(ids: readonly (number | undefined)[]): Trace {
  let trace = EMPTY_TRACE;
  for (const id of ids) {
    trace = stepTrace(trace, id, GRAPH);
  }
  return trace;
}

describe(stepTrace, () => {
  it("starts with the shortest path to the first hovered node", () => {
    expect(hoverAll([3]).nodes).toStrictEqual([2, 3]);
    // An allocated node has no path, so the next hover starts the trace.
    expect(hoverAll([1, 5]).nodes).toStrictEqual([2, 5]);
  });

  it("adds a node next to the last traced node, so the trace can take a longer route", () => {
    const trace = hoverAll([5, 4, 3]);

    expect(trace.nodes).toStrictEqual([2, 5, 4, 3]);
    expect(trace.rejected).toBe(false);
  });

  it("moves a traced node to the end when the user hovers it again from a neighbour", () => {
    expect(hoverAll([3, 4, 5, 2]).nodes).toStrictEqual([3, 4, 5, 2]);
  });

  it("rejects a node that is not next to the last traced node, and keeps the trace", () => {
    const trace = hoverAll([2, 4]);

    expect(trace.nodes).toStrictEqual([2]);
    expect(trace.rejected).toBe(true);
    expect(stepTrace(trace, undefined, GRAPH).rejected).toBe(false);
  });

  it("ends the trace at a mastery and rejects unreachable nodes", () => {
    expect(hoverAll([3, 6, 7]).nodes).toStrictEqual([2, 3, 6]);
    expect(hoverAll([3, 6, 7]).rejected).toBe(true);
    expect(hoverAll([9]).rejected).toBe(true);
  });
});
