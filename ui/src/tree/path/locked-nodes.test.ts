// Node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { UNSEEN_PATH_ID, isUnlocked, isUnseenPathHover, lockedNodes } from "./locked-nodes";
import { describe, expect, it } from "vitest";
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

describe(lockedNodes, () => {
  it("lists the nodes whose unlock constraint is unmet", () => {
    expect([...lockedNodes(NODES, new Set([10_451]), false)]).toStrictEqual([1, 3]);
    expect([...lockedNodes(NODES, new Set([UNSEEN_PATH_ID, 10_451]), false)]).toStrictEqual([3]);
    expect([...lockedNodes(NODES, new Set(), true)]).toStrictEqual([2, 3]);
  });
});
