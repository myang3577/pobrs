// Props, refs, and hook results are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, Game, TreeGraphView } from "../../backend/types";
import { MAIN_WEAPON_SET, acceptsTraceClick, traceEndsAt } from "../path/use-tree-path";
import type { useNodePath, useSocketPopover, useTraceRef } from "../path/use-tree-path";
import type { NodeChoices } from "../choices/tree-choice-edits";
import type { TreePointerOptions } from "./use-tree-pointer";
import { stepAllocMode } from "./alloc-mode-wheel";
import { useNodeChoices } from "../choices/use-node-choices";

type NodeClicks = Pick<
  TreePointerOptions,
  "onAltWheel" | "onNodeClick" | "onNodeContextMenu" | "onNodeWeaponSetClick"
>;

interface TracedChoiceProps {
  readonly allocated: readonly number[];
  readonly buildGeneration?: number | undefined;
  readonly hasBuild: boolean;
  readonly nodeChoices?: NodeChoices | undefined;
  readonly onAllocatePath?:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => unknown)
    | undefined;
  readonly onToggleNode: (nodeId: number, weaponSet: AllocMode) => unknown;
  readonly tree: TreeGraphView;
}

/**
 * The node choices. A node click allocates the Shift trace when the trace ends at the node, like
 * upstream, and follows the path to the node otherwise. The path of a node is the trace that ends
 * at it, so that a picker keeps the trace after the user leaves the tree
 * (`TreeTab:ModifyAttributePopup`).
 */
function useTracedChoices(
  props: TracedChoiceProps,
  path: ReturnType<typeof useNodePath> & { readonly allocMode: AllocMode },
  traceRef: ReturnType<typeof useTraceRef>,
): ReturnType<typeof useNodeChoices> {
  return useNodeChoices({
    allocMode: path.allocMode,
    allocated: props.allocated,
    allocatedSet: path.allocatedSet,
    buildGeneration: props.buildGeneration,
    choices: props.nodeChoices,
    hasBuild: props.hasBuild,
    onAllocatePath: props.onAllocatePath,
    onNodeClick: (nodeId, mode) => {
      const trace = traceRef.current;
      if (
        trace !== undefined &&
        traceEndsAt(trace, nodeId) &&
        props.onAllocatePath !== undefined &&
        path.globalBlock(nodeId, mode) === undefined
      ) {
        return props.onAllocatePath(trace, mode);
      }
      return path.handleNodeClick(nodeId, mode);
    },
    onUnallocate: (nodeId) => props.onToggleNode(nodeId, MAIN_WEAPON_SET),
    pathIn: (nodeId, mode) => {
      const trace = traceRef.current;
      if (trace !== undefined && traceEndsAt(trace, nodeId)) {
        return trace;
      }
      return path.pathIn(nodeId, mode);
    },
    pathTo: path.pathTo,
    tree: props.tree,
  });
}

interface NodeClickOptions {
  readonly allocMode: AllocMode;
  readonly onAllocMode: (mode: AllocMode) => void;
  readonly choices: ReturnType<typeof useNodeChoices>;
  readonly game: Game;
  readonly socketPopover: ReturnType<typeof useSocketPopover>;
  readonly traceRef: ReturnType<typeof useTraceRef>;
  readonly tree: TreeGraphView;
  readonly weaponSetCount: number;
}

/**
 * The allocation mode of one Ctrl+Shift click in `weaponSet`. Ascendancy nodes are always in the
 * main tree (`PassiveTreeView.lua` `clickAllocMode`).
 */
function weaponSetClickMode(tree: TreeGraphView, nodeId: number, weaponSet: AllocMode): AllocMode {
  if (tree.nodes.find((node) => node.id === nodeId)?.ascendancy === true) {
    return MAIN_WEAPON_SET;
  }
  return weaponSet;
}

/**
 * Ctrl+Shift-click goes through the node choices in a weapon set, which only `PoE` 2 has.
 * `undefined` in `PoE` 1, where Ctrl+Shift-click zooms.
 */
function weaponSetClickOf(options: NodeClickOptions): NodeClicks["onNodeWeaponSetClick"] {
  const { choices, game, socketPopover, traceRef, tree, weaponSetCount } = options;
  if (game !== "poe2") {
    return undefined;
  }
  return (nodeId, weaponSet) => {
    if (weaponSet > weaponSetCount) {
      return;
    }
    socketPopover.handleClose();
    if (acceptsTraceClick(traceRef.current, nodeId)) {
      choices.handleNodeClick(nodeId, weaponSetClickMode(tree, nodeId, weaponSet));
    }
  };
}

/**
 * Alt+wheel over the `PoE` 2 tree steps the allocation mode, like upstream `PassiveTreeView`.
 * `undefined` in `PoE` 1, where Alt+wheel zooms.
 */
function allocWheelOf(options: NodeClickOptions): NodeClicks["onAltWheel"] {
  const { allocMode, game, onAllocMode, weaponSetCount } = options;
  if (game !== "poe2") {
    return undefined;
  }
  return (step) => {
    onAllocMode(stepAllocMode(allocMode, step, weaponSetCount));
  };
}

/**
 * The node clicks of the canvas, and the Alt+wheel step of the allocation mode. A Shift trace
 * accepts only clicks on its end node.
 */
function useNodeClicks(options: NodeClickOptions): NodeClicks {
  const { allocMode, choices, socketPopover, traceRef } = options;
  return {
    onAltWheel: allocWheelOf(options),
    onNodeClick: (nodeId) => {
      socketPopover.handleClose();
      if (acceptsTraceClick(traceRef.current, nodeId)) {
        choices.handleNodeClick(nodeId, allocMode);
      }
    },
    onNodeContextMenu: (node, point, shift) =>
      !acceptsTraceClick(traceRef.current, node.id) ||
      choices.handleNodeContextMenu(node, shift) ||
      socketPopover.handleNodeContextMenu(node, point),
    onNodeWeaponSetClick: weaponSetClickOf(options),
  };
}

export { useNodeClicks, useTracedChoices };
