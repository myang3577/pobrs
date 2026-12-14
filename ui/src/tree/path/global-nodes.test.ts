// @vitest-environment jsdom

// Node IDs and weapon sets read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { AllocMode, TreeNodeView } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { globalNodeBlock, missingUnlockNodes } from "./global-nodes";
import { renderHook } from "@testing-library/react";
import { useNodePath } from "./use-tree-path";

function node(id: number, kind: TreeNodeView["kind"], name = `node ${id}`): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind,
    mastery_effects: [],
    name,
    stats: [],
    unsupported_lines: [],
    x: 0,
    y: 0,
  };
}

const KEYSTONE = node(10, "keystone");
const NO_SETS = { set1: new Set<number>(), set2: new Set<number>(), set3: new Set<number>() };
const SET1 = { ...NO_SETS, set1: new Set([3]) };

describe(globalNodeBlock, () => {
  it("blocks a global node in a weapon set, like upstream", () => {
    const state = {
      allocated: new Set([1]),
      mode: 1,
      neighbors: [1],
      path: [10],
      sets: NO_SETS,
    } as const;

    expect(globalNodeBlock(KEYSTONE, state)).toStrictEqual({
      tip: "Tip: Switch to main tree (Alt+scroll) to allocate keystones",
      warning: "Cannot allocate keystones while weapon set 1 is selected",
    });
    expect(globalNodeBlock(node(10, "notable"), state)).toBeUndefined();
    expect(globalNodeBlock(KEYSTONE, { ...state, path: undefined })).toBeUndefined();
  });

  it("blocks a global node next to the nodes of a weapon set", () => {
    const state = {
      allocated: new Set([1, 3]),
      mode: 0,
      neighbors: [3],
      path: [10],
      sets: SET1,
    } as const;

    expect(globalNodeBlock(node(10, "socket"), state)).toStrictEqual({
      tip: "Tip: Deallocate weapon set nodes in the connection path to allow allocation",
      warning: "Cannot allocate jewel sockets - connected to weapon set nodes",
    });
    expect(globalNodeBlock(KEYSTONE, { ...state, neighbors: [1] })).toBeUndefined();
  });

  it("keeps an allocated main global node from a weapon set", () => {
    const state = {
      allocated: new Set([10]),
      mode: 2,
      neighbors: [],
      path: [],
      sets: NO_SETS,
    } as const;

    expect(globalNodeBlock(KEYSTONE, state)).toStrictEqual({
      tip: "Tip: Switch to main tree (Alt+scroll) to deallocate keystones",
      warning: "Cannot deallocate global keystones from weapon set 2",
    });
    expect(globalNodeBlock(KEYSTONE, { ...state, mode: 0 })).toBeUndefined();
    expect(
      globalNodeBlock(KEYSTONE, { ...state, sets: { ...NO_SETS, set2: new Set([10]) } }),
    ).toBeUndefined();
  });
});

describe(missingUnlockNodes, () => {
  it("names the unlock nodes that the spec lacks", () => {
    const oracle = { ...node(20, "notable"), unlock_nodes: [5, 6, 99] };
    const nodeById = new Map([
      [5, node(5, "notable", "Rapid Gnaw")],
      [6, node(6, "notable", "Unseen Path")],
    ]);

    expect(missingUnlockNodes(oracle, new Set([5]), nodeById)).toStrictEqual(["Unseen Path"]);
    expect(missingUnlockNodes(node(21, "notable"), new Set(), nodeById)).toStrictEqual([]);
  });
});

describe("global node clicks", () => {
  it("allocate a keystone from the main tree only", () => {
    const onToggleNode = vi.fn<(nodeId: number, weaponSet: AllocMode) => unknown>();
    const tree = { edges: [[1, 10]] as const, nodes: [node(1, "start"), KEYSTONE], version: "0_4" };
    const { result } = renderHook(() =>
      useNodePath({ allocMode: 1, allocated: [1], onAllocatePath: undefined, onToggleNode, tree }),
    );

    result.current.handleNodeClick(10, 1);
    const inSet = onToggleNode.mock.calls.length;
    result.current.handleNodeClick(10, 0);

    // A path reaches the keystone in the weapon set, so only the rule stops the click.
    expect(result.current.pathIn(10, 1)).toStrictEqual([10]);
    expect([inSet, onToggleNode.mock.calls]).toStrictEqual([0, [[10, 0]]]);
  });
});
