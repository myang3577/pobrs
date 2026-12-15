// The `PoE` 2 rules of the global nodes in a weapon set (`PassiveTreeView.lua`
// `shouldBlockGlobalNodeAllocation`, `shouldBlockGlobalNodeDeallocation`, and
// `AddGlobalNodeWarningsToTooltip`).

// Node sets and maps are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, TreeNodeView } from "../../backend/types";
import type { WeaponSetNodes } from "../draw/weapon-sets";
import { weaponSetOf } from "../draw/weapon-sets";

/** Why a click on a global node does nothing, and how to allow it, as upstream says it. */
interface GlobalNodeBlock {
  readonly warning: string;
  readonly tip: string;
}

/** The allocation state around a node. */
interface GlobalNodeState {
  readonly allocated: ReadonlySet<number>;
  readonly sets: WeaponSetNodes;
  /** The allocation mode of the click, or the selected mode for the tooltip. */
  readonly mode: AllocMode;
  /** The path to the node, the node last. `undefined` when no path reaches it. */
  readonly path: readonly number[] | undefined;
  readonly neighbors: readonly number[];
}

const MAIN_TREE = 0;

/** Keystones and jewel sockets are global: their effect does not depend on the weapon set. */
function isGlobalNode(node: TreeNodeView): boolean {
  return node.kind === "keystone" || node.kind === "socket";
}

function globalNodeText(node: TreeNodeView): string {
  if (node.kind === "keystone") {
    return "keystones";
  }
  return "jewel sockets";
}

/** Whether a node of the path or a neighbor is allocated in a weapon set. */
function isConnectedToWeaponSet(node: TreeNodeView, state: GlobalNodeState): boolean {
  const before = (state.path ?? []).filter((id) => id !== node.id);
  return [...before, ...state.neighbors].some(
    (id) => state.allocated.has(id) && weaponSetOf(state.sets, id) !== undefined,
  );
}

function allocationBlock(node: TreeNodeView, state: GlobalNodeState): GlobalNodeBlock | undefined {
  const text = globalNodeText(node);
  if (state.mode > MAIN_TREE) {
    return {
      tip: `Tip: Switch to main tree (Alt+scroll) to allocate ${text}`,
      warning: `Cannot allocate ${text} while weapon set ${state.mode} is selected`,
    };
  }
  if (isConnectedToWeaponSet(node, state)) {
    return {
      tip: "Tip: Deallocate weapon set nodes in the connection path to allow allocation",
      warning: `Cannot allocate ${text} - connected to weapon set nodes`,
    };
  }
  return undefined;
}

/**
 * Why a click on `node` in `state.mode` does nothing: a global node is allocated and removed only
 * from the main tree, and not through the nodes of a weapon set. `undefined` when it can.
 */
function globalNodeBlock(node: TreeNodeView, state: GlobalNodeState): GlobalNodeBlock | undefined {
  if (!isGlobalNode(node)) {
    return undefined;
  }
  if (!state.allocated.has(node.id)) {
    if (state.path === undefined) {
      return undefined;
    }
    return allocationBlock(node, state);
  }
  if (weaponSetOf(state.sets, node.id) !== undefined || state.mode === MAIN_TREE) {
    return undefined;
  }
  const text = globalNodeText(node);
  return {
    tip: `Tip: Switch to main tree (Alt+scroll) to deallocate ${text}`,
    warning: `Cannot deallocate global ${text} from weapon set ${state.mode}`,
  };
}

/**
 * The names of the nodes that a path to `node` needs and the spec lacks
 * (`unlockConstraint.nodes` of upstream `PoE` 2).
 */
function missingUnlockNodes(
  node: TreeNodeView,
  allocated: ReadonlySet<number>,
  nodeById: ReadonlyMap<number, TreeNodeView>,
): readonly string[] {
  return (node.unlock_nodes ?? [])
    .filter((id) => !allocated.has(id))
    .flatMap((id) => nodeById.get(id)?.name ?? []);
}

export { globalNodeBlock, missingUnlockNodes };
export type { GlobalNodeBlock };
