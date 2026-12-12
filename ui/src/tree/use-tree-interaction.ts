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
} from "../backend/types";
import {
  MAIN_WEAPON_SET,
  acceptsTraceClick,
  traceEndsAt,
  useAllocMode,
  useNodePath,
  useSocketPopover,
  useTraceRef,
  useTracedHover,
  useTreePreviewAndPower,
} from "./path/use-tree-path";
import type { ReactNode, RefObject } from "react";
import type { NodeChoices } from "./choices/tree-choice-edits";
import type { SpecStep } from "./toolbar/use-tree-view";
import type { TreeDrawing } from "./use-tree-drawing";
import type { TreePointerOptions } from "./pointer/use-tree-pointer";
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
  readonly onPreviewNode?:
    | ((nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onPreviewPath?:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  /** The stat change of the node alone, without its path or the nodes that depend on it. */
  readonly previewNodeAlone?:
    | ((nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  readonly computeNodePower?: IpcClient["computeNodePower"] | undefined;
  readonly specCompare?: TreeDrawing["specCompare"] | undefined;
  /** The choices that the nodes of the game offer. */
  readonly nodeChoices?: NodeChoices | undefined;
  /** Controls of the tab at the start of the bar under the tree. */
  readonly toolbarExtras?: ReactNode;
  /** Activates the previous (`-1`) or next (`1`) tree spec. Absent without specs. */
  readonly onStepSpec?: ((step: SpecStep) => void) | undefined;
  /** Opens the tree spec manager. Absent without specs. */
  readonly onManageSpecs?: (() => void) | undefined;
}

interface TreeInteraction {
  readonly allocMode: AllocMode;
  readonly choices: ReturnType<typeof useNodeChoices>;
  readonly handleAllocMode: (mode: AllocMode) => void;
  readonly controls: ReturnType<typeof useTreeView>;
  /** The hovered node, unless a Shift trace rejects it. */
  readonly hover: ReturnType<typeof useTreePointer>["hover"];
  readonly path: readonly number[];
  /** The nodes of the Shift trace. `undefined` when the user does not trace. */
  readonly trace: readonly number[] | undefined;
  readonly pathLength: number;
  readonly pointer: ReturnType<typeof useTreePointer>;
  readonly power: ReturnType<typeof useTreePreviewAndPower>["power"];
  readonly refund: readonly number[];
  readonly report: ReturnType<typeof useTreePreviewAndPower>["report"];
  readonly preview: NodeDiffPreview | undefined;
  /** The stat change of the hovered node alone. */
  readonly alone: NodeDiffPreview | undefined;
  readonly search: ReturnType<typeof useTreeSearch>;
  readonly size: { readonly width: number; readonly height: number };
  readonly socketPopover: ReturnType<typeof useSocketPopover>;
}

type WeaponSetClick = NonNullable<TreePointerOptions["onNodeWeaponSetClick"]>;

/** Ctrl+Shift-click allocates in a weapon set, which only `PoE` 2 has. */
function weaponSetClickOf(game: Game, click: WeaponSetClick): WeaponSetClick | undefined {
  if (game === "poe2") {
    return click;
  }
  return undefined;
}

/**
 * The node choices. A node click allocates the Shift trace when the trace ends at the node, like
 * upstream, and follows the path to the node otherwise.
 */
function useTracedChoices(
  props: TreeCanvasProps,
  path: ReturnType<typeof useNodePath> & { readonly allocMode: AllocMode },
  traceRef: ReturnType<typeof useTraceRef>,
): ReturnType<typeof useNodeChoices> {
  return useNodeChoices({
    allocated: props.allocated,
    allocatedSet: path.allocatedSet,
    buildGeneration: props.buildGeneration,
    choices: props.nodeChoices,
    hasBuild: props.hasBuild,
    onNodeClick: (nodeId) => {
      const trace = traceRef.current;
      if (trace !== undefined && traceEndsAt(trace, nodeId) && props.onAllocatePath !== undefined) {
        return props.onAllocatePath(trace, path.allocMode);
      }
      return path.handleNodeClick(nodeId);
    },
    onUnallocate: (nodeId) => props.onToggleNode(nodeId, MAIN_WEAPON_SET),
    pathTo: path.pathTo,
    tree: props.tree,
  });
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
  const nodePath = useNodePath({
    allocMode,
    allocated,
    onAllocatePath: props.onAllocatePath,
    onToggleNode: props.onToggleNode,
    tree,
    weaponSet1: props.weaponSet1Nodes ?? NO_NODES,
    weaponSet2: props.weaponSet2Nodes ?? NO_NODES,
  });
  const search = useTreeSearch(tree.nodes, {
    allocated: nodePath.allocatedSet,
    clusterSockets: props.clusterSockets ?? NO_CLUSTER_SOCKETS,
    onSelect: controls.handleCenterOn,
    timeless: props.annotations?.timeless,
  });
  const traceRef = useTraceRef();
  const choices = useTracedChoices(props, { allocMode, ...nodePath }, traceRef);
  const socketPopover = useSocketPopover({
    allocated: nodePath.allocatedSet,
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
      if (acceptsTraceClick(traceRef.current, nodeId)) {
        choices.handleNodeClick(nodeId);
      }
    },
    onNodeContextMenu: (node, point, shift) =>
      !acceptsTraceClick(traceRef.current, node.id) ||
      choices.handleNodeContextMenu(node, shift) ||
      socketPopover.handleNodeContextMenu(node, point),
    onNodeWeaponSetClick: weaponSetClickOf(game, (nodeId, weaponSet) => {
      socketPopover.handleClose();
      nodePath.handleNodeClickIn(nodeId, weaponSet);
    }),
    onViewportChange: socketPopover.handleClose,
    setView: controls.setView,
    skipHiddenClassStarts: hitOptions.skipHiddenClassStarts,
    view: controls.view,
  });
  const trace = useTracedHover({
    game,
    hover: pointer.hover,
    pathTo: nodePath.pathTo,
    traceRef,
    tree,
  });
  const { hover } = trace;
  const previewAndPower = useTreePreviewAndPower({
    allocMode,
    allocated,
    allocatedSet: nodePath.allocatedSet,
    buildGeneration,
    buildRevision: props.buildRevision ?? DEFAULT_BUILD_REVISION,
    computeNodePower: props.computeNodePower,
    hasBuild,
    hoverId: hover?.node.id,
    hoverKind: hover?.node.kind,
    onCenter: controls.handleCenterOn,
    onPreviewNode: props.onPreviewNode,
    onPreviewPath: props.onPreviewPath,
    pathTo: nodePath.pathTo,
    pathToHover: trace.pathToHover,
    previewNodeAlone: props.previewNodeAlone,
    tree,
  });
  return {
    ...previewAndPower,
    allocMode,
    choices,
    controls,
    handleAllocMode,
    hover,
    path: trace.nodes ?? previewAndPower.path,
    pointer,
    search,
    size,
    socketPopover,
    trace: trace.nodes,
  };
}

export { useTreeInteraction };
export type { TreeCanvasProps, TreeInteraction };
