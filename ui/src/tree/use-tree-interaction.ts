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
import type { SavedTreeViewProps, SpecStep } from "./toolbar/use-tree-view";
import {
  useAllocMode,
  useNodePath,
  useNodeWarnings,
  usePowerReportToast,
  useSocketPopover,
  useTraceRef,
  useTracedHover,
  useTreePreviewAndPower,
} from "./path/use-tree-path";
import { useNodeClicks, useTracedChoices } from "./pointer/use-node-clicks";
import { useSavedTreeView, useTreeView } from "./toolbar/use-tree-view";
import type { NodeChoices } from "./choices/tree-choice-edits";
import type { RefObject } from "react";
import type { TreeDrawing } from "./use-tree-drawing";
import { useCanvasSize } from "./use-canvas-size";
import { useTreeHitOptions } from "./use-tree-drawing";
import { useTreePointer } from "./pointer/use-tree-pointer";
import { useTreeSearch } from "./search/use-tree-search";

const DEFAULT_BUILD_REVISION = 0;
const DEFAULT_WEAPON_SET_COUNT = 2;
const NO_CLUSTER_SOCKETS: TreeDrawing["clusterSockets"] = new Set();

interface TreeCanvasProps {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly allocationCounts?: AllocationCounts | undefined;
  readonly masteryEffects?: Readonly<Record<string, number>> | undefined;
  readonly game: Game;
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  /** The jewel sockets and jewels of a compared build. Their tooltips show its jewels. */
  readonly comparedJewels?:
    | {
        readonly sockets: readonly TreeJewelSocketView[];
        readonly items: readonly JewelItemView[];
      }
    | undefined;
  /** The radius of the jewel in each socket node, by node ID. Hovered sockets draw it as a ring. */
  readonly jewelRadii?: TreeDrawing["jewelRadii"] | undefined;
  /** The mounted `PoE` 1 cluster jewel child sockets. A hover on one draws no jewel rings. */
  readonly clusterSockets?: TreeDrawing["clusterSockets"] | undefined;
  /** Item and jewel annotations by node ID. They draw as halos and show in the tooltip. */
  readonly annotations?: TreeDrawing["annotations"];
  readonly weaponSetNodes?:
    | readonly [readonly number[], readonly number[], readonly number[]]
    | undefined;
  readonly weaponSetCount?: number | undefined;
  /** Controlled passive allocation mode (`PoE` 2). Falls back to local state when omitted. */
  readonly allocMode?: AllocMode | undefined;
  readonly onAllocMode?: ((mode: AllocMode) => void) | undefined;
  readonly hasBuild: boolean;
  /** The tree view of the build, which a save writes. */
  readonly savedView?: SavedTreeViewProps | undefined;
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
  /** Activates the previous (`-1`) or next (`1`) tree spec. Absent without specs. */
  readonly onStepSpec?: ((step: SpecStep) => void) | undefined;
  /** Opens the tree spec manager. Absent without specs. */
  readonly onManageSpecs?: (() => void) | undefined;
}

interface TreeInteraction {
  readonly allocMode: AllocMode;
  readonly choices: ReturnType<typeof useTracedChoices>;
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
  /** The `PoE` 2 weapon set and unlock lines of the hovered node. */
  readonly warnings: ReturnType<typeof useNodeWarnings>;
}

function useTreeNavigation(
  props: TreeCanvasProps,
  view: {
    readonly allocatedSet: ReadonlySet<number>;
    readonly controls: ReturnType<typeof useTreeView>;
    readonly size: { readonly width: number; readonly height: number };
  },
): ReturnType<typeof useTreeSearch> {
  const search = useTreeSearch(props.tree.nodes, {
    allocated: view.allocatedSet,
    clusterSockets: props.clusterSockets ?? NO_CLUSTER_SOCKETS,
    initialQuery: props.savedView?.state.search,
    onSelect: view.controls.handleCenterOn,
    timeless: props.annotations?.timeless,
  });
  useSavedTreeView({
    generation: props.buildGeneration,
    nodes: props.tree.nodes,
    query: search.query,
    saved: props.savedView,
    setQuery: search.handleQuery,
    setView: view.controls.setView,
    size: view.size,
    view: view.controls.view,
  });
  return search;
}

function useTreeInteraction(
  props: TreeCanvasProps,
  stageRef: RefObject<HTMLDivElement | null>,
  canvasRef: RefObject<HTMLCanvasElement | null>,
): TreeInteraction {
  const { allocated, buildGeneration, game, hasBuild, tree } = props;
  const weaponSetCount = props.weaponSetCount ?? DEFAULT_WEAPON_SET_COUNT;
  const [localAllocMode, setLocalAllocMode] = useAllocMode(game, weaponSetCount);
  const allocMode = props.allocMode ?? localAllocMode;
  const handleAllocMode = props.onAllocMode ?? setLocalAllocMode;
  const size = useCanvasSize(stageRef);
  const controls = useTreeView(tree.nodes, size);
  const nodePath = useNodePath({
    allocMode,
    allocated,
    onAllocatePath: props.onAllocatePath,
    onToggleNode: props.onToggleNode,
    tree,
    weaponSetNodes: props.weaponSetNodes,
  });
  const search = useTreeNavigation(props, {
    allocatedSet: nodePath.allocatedSet,
    controls,
    size,
  });
  const traceRef = useTraceRef();
  const choices = useTracedChoices(props, { allocMode, ...nodePath }, traceRef);
  const socketPopover = useSocketPopover({
    allocated: nodePath.allocatedSet,
    buildGeneration,
    enabled: props.onSetTreeJewel !== undefined,
  });
  const nodeClicks = useNodeClicks({
    allocMode,
    choices,
    game,
    onAllocMode: handleAllocMode,
    socketPopover,
    traceRef,
    tree,
    weaponSetCount,
  });
  const hitOptions = useTreeHitOptions(game);
  const pointer = useTreePointer({
    canvasRef,
    fit: controls.fit,
    nodeRadii: hitOptions.nodeRadii,
    nodes: tree.nodes,
    ...nodeClicks,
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
    game,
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
  const warnings = useNodeWarnings(hover?.node, nodePath, allocMode);
  // Upstream PoE 2 shows no toast for the power report.
  usePowerReportToast(game === "poe1" && previewAndPower.power.loading);
  return {
    ...previewAndPower,
    allocMode,
    choices,
    controls,
    hover,
    path: trace.nodes ?? previewAndPower.path,
    pointer,
    search,
    size,
    socketPopover,
    trace: trace.nodes,
    warnings,
  };
}

export { useTreeInteraction };
export type { TreeCanvasProps, TreeInteraction };
