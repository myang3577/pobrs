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
 * Whether upstream draws green the frames and connectors of the nodes that the hovered Unseen Path
 * unlocks: a path reaches it, and no Shift trace runs (`hoverDep`, `PassiveTreeView.lua`).
 */
function isUnseenPathTint(
  unseenPathHover: boolean,
  hover: { readonly path: readonly number[]; readonly tracing: boolean },
): boolean {
  return unseenPathHover && !hover.tracing && hover.path.includes(UNSEEN_PATH_ID);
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

/** What the drawing of the tree reads of the locked nodes and the hovered Unseen Path. */
interface LockedDrawState {
  readonly locked: ReadonlySet<number>;
  readonly unseenPathHover: boolean;
  readonly unseenPathTint: boolean;
}

/**
 * The locked nodes of the drawing. The Unseen Path hover shows the nodes that it unlocks, so it
 * draws the base layer again.
 */
function useLockedDrawState(
  nodes: readonly TreeNodeView[],
  allocated: ReadonlySet<number>,
  hover: {
    readonly hoverId: number | undefined;
    readonly path: readonly number[];
    readonly tracing: boolean;
  },
): LockedDrawState {
  const unseenPathHover = isUnseenPathHover(hover.hoverId, allocated);
  const unseenPathTint = isUnseenPathTint(unseenPathHover, hover);
  const locked = useMemo(
    () => lockedNodes(nodes, allocated, unseenPathHover),
    [nodes, allocated, unseenPathHover],
  );
  return { locked, unseenPathHover, unseenPathTint };
}

/** The nodes that a tree canvas shows, searches, and hit-tests. */
interface ShownNodes {
  /** The nodes whose unlock constraint is unmet. */
  readonly locked: ReadonlySet<number>;
  /**
   * The nodes that show, for search. Upstream draws no node whose unlock constraint is unmet, and
   * its search skips them (`DoesNodeMatchSearchParams`).
   */
  readonly shown: readonly TreeNodeView[];
  /**
   * The hit targets: the nodes that show and the allocated locked nodes. The hover test of
   * upstream skips no locked node, so a click removes an allocated one. An unallocated locked node
   * has no path, so upstream does nothing on its hover or click.
   */
  readonly hitTargets: readonly TreeNodeView[];
}

function useShownNodes(nodes: readonly TreeNodeView[], allocated: ReadonlySet<number>): ShownNodes {
  return useMemo(() => {
    const locked = lockedNodes(nodes, allocated, false);
    if (locked.size === NONE) {
      return { hitTargets: nodes, locked, shown: nodes };
    }
    return {
      hitTargets: nodes.filter((node) => !locked.has(node.id) || allocated.has(node.id)),
      locked,
      shown: nodes.filter((node) => !locked.has(node.id)),
    };
  }, [nodes, allocated]);
}

/** The hover, unless its node is locked: upstream shows no tooltip for a locked node. */
function shownHover<Hover extends { readonly node: { readonly id: number } }>(
  hover: Hover | undefined,
  locked: ReadonlySet<number>,
): Hover | undefined {
  if (hover === undefined || locked.has(hover.node.id)) {
    return undefined;
  }
  return hover;
}

export {
  shownHover,
  UNSEEN_PATH_ID,
  isUnlocked,
  isUnseenPathHover,
  isUnseenPathTint,
  lockedNodes,
  useLockedDrawState,
  useShownNodes,
};
export type { ShownNodes };
