// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Node IDs, path lengths, and candidate limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { StatMap, TreeGraphView, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { demoBuild, demoTree } from "../../backend/mock-demo";
import { describe, expect, it } from "vitest";
import { mockNodePower } from "../../backend/mock-build/passive";
import { powerCandidatePaths } from "./power-candidates";

function node(id: number, kind: TreeNodeKind): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind,
    mastery_effects: [],
    name: `${kind} ${id}`,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x: 0,
    y: 0,
  };
}

function tree(
  nodes: readonly TreeNodeView[],
  edges: readonly (readonly [number, number])[],
): TreeGraphView {
  return { edges, nodes, version: "test" };
}

/** `count` consecutive IDs from `first`. */
function range(first: number, count: number): number[] {
  return [...Array.from({ length: count }).keys()].map((index) => first + index);
}

/** Edges between consecutive IDs. */
function chain(ids: readonly number[]): (readonly [number, number])[] {
  return ids.slice(1).map((id, index): readonly [number, number] => [ids[index] ?? id, id]);
}

function mainRequest(graph: TreeGraphView): Parameters<typeof powerCandidatePaths>[0] {
  return { allocated: [1], set1: [], set2: [], tree: graph, weaponSet: 0 };
}

describe("power candidate paths", () => {
  it("routes Set 1 paths around an unallocated jewel socket", () => {
    // 1 (start) - 2 (Set 1) - 3 (socket) - 4 (notable), and 2 - 5 - 6 - 4 around the socket.
    const graph = tree(
      [
        node(1, "start"),
        node(2, "normal"),
        node(3, "socket"),
        node(4, "notable"),
        node(5, "normal"),
        node(6, "normal"),
      ],
      [
        [1, 2],
        [2, 3],
        [3, 4],
        [2, 5],
        [5, 6],
        [6, 4],
      ],
    );
    const request = { allocated: [1, 2], set1: [2], set2: [], tree: graph };

    expect(powerCandidatePaths({ ...request, weaponSet: 1 })).toStrictEqual([[5, 6, 4]]);
    expect(powerCandidatePaths({ ...request, weaponSet: 0 })).toStrictEqual([]);
  });

  it("does not cross an unallocated keystone in Set 1", () => {
    // 1 (start) - 2 (keystone) - 3 (notable).
    const graph = tree(
      [node(1, "start"), node(2, "keystone"), node(3, "notable")],
      [
        [1, 2],
        [2, 3],
      ],
    );
    const request = mainRequest(graph);

    expect(powerCandidatePaths({ ...request, weaponSet: 1 })).toStrictEqual([[2]]);
    expect(powerCandidatePaths(request)).toStrictEqual([[2], [2, 3]]);
  });

  it("keeps the nearest candidates up to the candidate limit", () => {
    // 1 (start) - 2 - 3 (notable), and 256 notables next to the start.
    const near = range(1000, 256);
    const graph = tree(
      [
        node(1, "start"),
        node(2, "normal"),
        node(3, "notable"),
        ...near.map((id) => node(id, "notable")),
      ],
      [[1, 2], [2, 3], ...near.map((id): readonly [number, number] => [1, id])],
    );

    const paths = powerCandidatePaths(mainRequest(graph));

    expect(paths).toHaveLength(256);
    expect(paths.every((path) => path.length === 1)).toBe(true);
  });

  it("excludes candidates past the path point limit", () => {
    // A notable 11 points away, and a notable 10 points away.
    const far = [1, ...range(2, 10), 12];
    const near = [1, ...range(13, 9), 22];
    const graph = tree(
      [
        node(1, "start"),
        node(12, "notable"),
        node(22, "notable"),
        ...[...range(2, 10), ...range(13, 9)].map((id) => node(id, "normal")),
      ],
      [...chain(far), ...chain(near)],
    );

    expect(powerCandidatePaths(mainRequest(graph))).toStrictEqual([near.slice(1)]);
  });

  it("starts from each known allocated node once, in ascending order", () => {
    // 1 (start) - 3 (notable), and 2 - 4 (notable). 99 is not in the tree.
    const graph = tree(
      [node(1, "start"), node(2, "normal"), node(3, "notable"), node(4, "notable")],
      [
        [1, 3],
        [2, 4],
      ],
    );
    const request = { allocated: [2, 99, 1, 2, 1], set1: [], set2: [], tree: graph };

    expect(powerCandidatePaths({ ...request, weaponSet: 0 })).toStrictEqual([[3], [4]]);
  });
});

/** The combined DPS entries of the mock backend with `before` and `after` stats. */
function combinedDpsEntries(before: StatMap, after: StatMap): unknown {
  const build = { ...demoBuild("poe1", true), stats: before };
  const context = { evaluate: () => after, tree: demoTree("poe1"), weaponSet: 0 } as const;
  return mockNodePower(build, "combined_dps", context).entries;
}

describe("mock node power", () => {
  it("reads candidates only from the combined DPS key that the baseline resolved", () => {
    // Keystone 6 is the only candidate of the demo build.
    const fallback = combinedDpsEntries({ TotalDPS: 100 }, { CombinedDPS: 500, TotalDPS: 110 });
    const primary = combinedDpsEntries({ CombinedDPS: 200, TotalDPS: 100 }, { TotalDPS: 110 });
    expect([fallback, primary]).toStrictEqual([[{ delta: 10, node_id: 6, points: 2 }], []]);
  });

  it("does not fall back when the baseline combined DPS is not finite", () => {
    const entries = combinedDpsEntries({ CombinedDPS: null, TotalDPS: 100 }, { TotalDPS: 110 });
    expect(entries).toStrictEqual([]);
  });
});
