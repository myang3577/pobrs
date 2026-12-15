// @vitest-environment jsdom

// Node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  UNSEEN_PATH_ID,
  isUnlocked,
  isUnseenPathHover,
  isUnseenPathTint,
  lockedNodes,
  shownHover,
  useShownNodes,
} from "./locked-nodes";
import { describe, expect, it } from "vitest";
import { renderHook } from "@testing-library/react";
import { treeNode } from "../../assets/tree-sprites/sprite-fixtures";

const ORACLE = treeNode(1, { unlock_nodes: [UNSEEN_PATH_ID] });
const BROTHERHOOD = treeNode(2, { unlock_nodes: [10_451] });
const FORESTS = treeNode(3, { unlock_nodes: [28_272, 1594] });
const FREE = treeNode(4);
const NODES = [ORACLE, BROTHERHOOD, FORESTS, FREE];

describe(isUnlocked, () => {
  it("needs every unlock node allocated", () => {
    expect(isUnlocked([28_272, 1594], new Set([28_272]), false)).toBe(false);
    expect(isUnlocked([28_272, 1594], new Set([28_272, 1594]), false)).toBe(true);
    expect(isUnlocked(undefined, new Set(), false)).toBe(true);
  });

  it("shows the nodes that the hovered Unseen Path unlocks first", () => {
    expect(isUnlocked([UNSEEN_PATH_ID], new Set(), true)).toBe(true);
    expect(isUnlocked([10_451], new Set(), true)).toBe(false);
  });
});

describe(isUnseenPathHover, () => {
  it("is true only while the pointer is on the unallocated Unseen Path", () => {
    expect(isUnseenPathHover(UNSEEN_PATH_ID, new Set())).toBe(true);
    expect(isUnseenPathHover(UNSEEN_PATH_ID, new Set([UNSEEN_PATH_ID]))).toBe(false);
    expect(isUnseenPathHover(10_451, new Set())).toBe(false);
  });
});

describe(isUnseenPathTint, () => {
  it("is true while the hovered Unseen Path has a path and no trace runs", () => {
    const path = [7, UNSEEN_PATH_ID];

    expect(isUnseenPathTint(true, { path, tracing: false })).toBe(true);
    expect(isUnseenPathTint(true, { path: [], tracing: false })).toBe(false);
    expect(isUnseenPathTint(true, { path, tracing: true })).toBe(false);
    expect(isUnseenPathTint(false, { path, tracing: false })).toBe(false);
  });
});

describe(lockedNodes, () => {
  it("lists the nodes whose unlock constraint is unmet", () => {
    expect([...lockedNodes(NODES, new Set([10_451]), false)]).toStrictEqual([1, 3]);
    expect([...lockedNodes(NODES, new Set([UNSEEN_PATH_ID, 10_451]), false)]).toStrictEqual([3]);
    expect([...lockedNodes(NODES, new Set(), true)]).toStrictEqual([2, 3]);
  });
});

function ids(nodes: readonly { readonly id: number }[]): readonly number[] {
  return nodes.map((node) => node.id);
}

describe(useShownNodes, () => {
  it("searches the shown nodes and keeps allocated locked nodes as hit targets", () => {
    // 1 is allocated with its constraint unmet, as in an imported build. 3 is locked.
    const allocated = new Set([1, 10_451]);
    const { result } = renderHook(() => useShownNodes(NODES, allocated));
    expect(ids(result.current.shown)).toStrictEqual([2, 4]);
    expect(ids(result.current.hitTargets)).toStrictEqual([1, 2, 4]);
    expect([...result.current.locked]).toStrictEqual([1, 3]);
  });
});

describe(shownHover, () => {
  it("shows no tooltip for a locked node", () => {
    const locked = new Set([1]);

    expect(shownHover({ node: ORACLE }, locked)).toBeUndefined();
    expect(shownHover({ node: FREE }, locked)).toStrictEqual({ node: FREE });
    expect(shownHover(undefined, locked)).toBeUndefined();
  });
});
