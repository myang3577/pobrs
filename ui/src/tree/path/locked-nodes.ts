// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeNodeView } from "../../backend/types";
import { useMemo } from "react";

/**
 * The `PoE` 2 node "The Unseen Path". While the pointer is on it unallocated, upstream shows the
 * Oracle nodes that it unlocks (`unseenPathHover`, `PassiveTreeView.lua`).
 */
const UNSEEN_PATH_ID = 5571;

const NO_LOCKED: ReadonlySet<number> = new Set();
const NONE = 0;

/** Whether the pointer is on the unallocated Unseen Path. */
function isUnseenPathHover(hoverId: number | undefined, allocated: ReadonlySet<number>): boolean {
  return hoverId === UNSEEN_PATH_ID && !allocated.has(UNSEEN_PATH_ID);
}

/**
 * Whether a node with the unlock constraint `unlockNodes` shows, as upstream
 * `checkUnlockConstraints`: all its unlock nodes are allocated, or the pointer is on the
 * unallocated Unseen Path that unlocks it first.
 */
function isUnlocked(
  unlockNodes: readonly number[] | undefined,
  allocated: ReadonlySet<number>,
  unseenPathHover: boolean,
): boolean {
  if (unlockNodes === undefined) {
    return true;
  }
  const [first] = unlockNodes;
  if (unseenPathHover && first === UNSEEN_PATH_ID) {
    return true;
  }
  return unlockNodes.every((id) => allocated.has(id));
}

/**
 * The nodes that upstream hides: their unlock constraint is unmet. Upstream draws no art, no
 * connector, and no search match for them.
 */
function lockedNodes(
  nodes: readonly TreeNodeView[],
  allocated: ReadonlySet<number>,
  unseenPathHover: boolean,
): ReadonlySet<number> {
  const locked = nodes
    .filter((node) => !isUnlocked(node.unlock_nodes, allocated, unseenPathHover))
    .map((node) => node.id);
  if (locked.length === NONE) {
    return NO_LOCKED;
  }
  return new Set(locked);
}

/**
 * The nodes that show, for hit tests and search. Upstream draws no node whose unlock constraint is
 * unmet, and its search skips them (`DoesNodeMatchSearchParams`).
 */
function useShownNodes(
  nodes: readonly TreeNodeView[],
  allocated: ReadonlySet<number>,
): readonly TreeNodeView[] {
  return useMemo(() => {
    const locked = lockedNodes(nodes, allocated, false);
    if (locked.size === NONE) {
      return nodes;
    }
    return nodes.filter((node) => !locked.has(node.id));
  }, [nodes, allocated]);
}

export { UNSEEN_PATH_ID, isUnlocked, isUnseenPathHover, lockedNodes, useShownNodes };
