// The hook joins the hooks of the tree canvas.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  AllocationCounts,
  Game,
  IpcClient,
  JewelItemView,
  NodeDiffPreview,
  TreeGraphView,
  TreeJewelSocketView,
  TreeNodeView,
} from "../backend/types";
import {
  MAIN_WEAPON_SET,
  useAllocMode,
  useNodePath,
  usePowerReportToast,
  useSocketPopover,
  useTreePreviewAndPower,
} from "./path/use-tree-path";
import type { ReactNode, RefObject } from "react";
import type { NodeChoices } from "./choices/tree-choice-edits";
import type { TreeDrawing } from "./use-tree-drawing";
import { useCanvasSize } from "./use-canvas-size";
import { useNodeChoices } from "./choices/use-node-choices";
import { useTreeHitOptions } from "./use-tree-drawing";
import { useTreePointer } from "./pointer/use-tree-pointer";
import { useTreeSearch } from "./search/use-tree-search";
import { useTreeView } from "./toolbar/use-tree-view";

const DEFAULT_BUILD_REVISION = 0;
const NO_NODES: readonly number[] = [];
const NO_CLUSTER_SOCKETS: TreeDrawing["clusterSockets"] = new Set();

interface TreeCanvasProps {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly allocationCounts?: AllocationCounts | undefined;
  readonly masteryEffects?: Readonly<Record<string, number>> | undefined;
  readonly game: Game;
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  /** The radius of the jewel in each socket node, by node ID. Hovered sockets draw it as a ring. */
  readonly jewelRadii?: TreeDrawing["jewelRadii"] | undefined;
  /** The mounted `PoE` 1 cluster jewel child sockets. A hover on one draws no jewel rings. */
  readonly clusterSockets?: TreeDrawing["clusterSockets"] | undefined;
  /** Item and jewel annotations by node ID. They draw as halos and show in the tooltip. */
  readonly annotations?: TreeDrawing["annotations"];
  readonly weaponSet1Nodes?: readonly number[] | undefined;
  readonly weaponSet2Nodes?: readonly number[] | undefined;
  readonly hasBuild: boolean;
  readonly buildGeneration?: number | undefined;
  readonly buildRevision?: number | undefined;
  readonly onToggleNode: (nodeId: number, weaponSet: AllocMode) => unknown;
  readonly onAllocatePath?:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => unknown)
    | undefined;
  readonly onSetMasteryEffect?: ((nodeId: number, effectId: number | null) => void) | undefined;
  readonly previewMasteryEffect?:
    | ((nodeId: number, effectId: number) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onSetTreeJewel?: ((nodeId: number, itemId: number | null) => void) | undefined;
  /**
   * Opens the editor of the build planner note of a node, on Shift + right-click
   * (`PassiveTreeView.lua:577`). Only `PoE` 2 nodes have one.
   */
  readonly onEditNodeNote?: ((node: TreeNodeView) => void) | undefined;
  readonly onPreviewNode?:
    | ((nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onPreviewPath?:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  readonly computeNodePower?: IpcClient["computeNodePower"] | undefined;
  readonly specCompare?: TreeDrawing["specCompare"] | undefined;
  /** The choices that the nodes of the game offer. */
  readonly nodeChoices?: NodeChoices | undefined;
  /** Controls of the tab at the start of the bar under the tree. */
  readonly toolbarExtras?: ReactNode;
}

interface TreeInteraction {
  readonly allocMode: AllocMode;
  readonly choices: ReturnType<typeof useNodeChoices>;
  readonly handleAllocMode: (mode: AllocMode) => void;
  readonly controls: ReturnType<typeof useTreeView>;
  readonly path: readonly number[];
  readonly pathLength: number;
  readonly pointer: ReturnType<typeof useTreePointer>;
  readonly power: ReturnType<typeof useTreePreviewAndPower>["power"];
  readonly refund: readonly number[];
  readonly report: ReturnType<typeof useTreePreviewAndPower>["report"];
  readonly preview: NodeDiffPreview | undefined;
  readonly search: ReturnType<typeof useTreeSearch>;
  readonly size: { readonly width: number; readonly height: number };
  readonly socketPopover: ReturnType<typeof useSocketPopover>;
}

function useTreeInteraction(
  props: TreeCanvasProps,
  stageRef: RefObject<HTMLDivElement | null>,
  canvasRef: RefObject<HTMLCanvasElement | null>,
): TreeInteraction {
  const { allocated, buildGeneration, game, hasBuild, tree } = props;
  const [allocMode, handleAllocMode] = useAllocMode(game);
  const size = useCanvasSize(stageRef);
  const controls = useTreeView(tree.nodes, allocated, size);
  const { allocatedSet, handleNodeClick, pathTo } = useNodePath({
    allocMode,
    allocated,
    onAllocatePath: props.onAllocatePath,
    onToggleNode: props.onToggleNode,
    tree,
    weaponSet1: props.weaponSet1Nodes ?? NO_NODES,
    weaponSet2: props.weaponSet2Nodes ?? NO_NODES,
  });
  const search = useTreeSearch(tree.nodes, {
    allocated: allocatedSet,
    clusterSockets: props.clusterSockets ?? NO_CLUSTER_SOCKETS,
    onSelect: controls.handleCenterOn,
    timeless: props.annotations?.timeless,
  });
  const choices = useNodeChoices({
    allocated,
    allocatedSet,
    buildGeneration,
    choices: props.nodeChoices,
    hasBuild,
    onNodeClick: handleNodeClick,
    onUnallocate: (nodeId) => props.onToggleNode(nodeId, MAIN_WEAPON_SET),
    pathTo,
    tree,
  });
  const socketPopover = useSocketPopover({
    allocated: allocatedSet,
    buildGeneration,
    enabled: props.onSetTreeJewel !== undefined,
  });
  const hitOptions = useTreeHitOptions(game);
  const pointer = useTreePointer({
    canvasRef,
    fit: controls.fit,
    nodeRadii: hitOptions.nodeRadii,
    nodes: tree.nodes,
    onNodeClick: (nodeId) => {
      socketPopover.handleClose();
      choices.handleNodeClick(nodeId);
    },
    onNodeContextMenu: (node, point, shiftKey) => {
      if (shiftKey && props.onEditNodeNote !== undefined) {
        props.onEditNodeNote(node);
        return true;
      }
      return (
        choices.handleNodeContextMenu(node) || socketPopover.handleNodeContextMenu(node, point)
      );
    },
    onViewportChange: socketPopover.handleClose,
    setView: controls.setView,
    skipHiddenClassStarts: hitOptions.skipHiddenClassStarts,
    view: controls.view,
  });
  const previewAndPower = useTreePreviewAndPower({
    allocMode,
    allocated,
    allocatedSet,
    buildGeneration,
    buildRevision: props.buildRevision ?? DEFAULT_BUILD_REVISION,
    computeNodePower: props.computeNodePower,
    hasBuild,
    hoverId: pointer.hover?.node.id,
    hoverKind: pointer.hover?.node.kind,
    onCenter: controls.handleCenterOn,
    onPreviewNode: props.onPreviewNode,
    onPreviewPath: props.onPreviewPath,
    pathTo,
    tree,
  });
  // Upstream PoE 2 shows no toast for the power report.
  usePowerReportToast(game === "poe1" && previewAndPower.power.loading);
  return {
    ...previewAndPower,
    allocMode,
    choices,
    controls,
    handleAllocMode,
    pointer,
    search,
    size,
    socketPopover,
  };
}

export { useTreeInteraction };
export type { TreeCanvasProps, TreeInteraction };
