// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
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
import type { JSX, ReactNode, RefObject } from "react";
import {
  MAIN_WEAPON_SET,
  useAllocMode,
  useMasterySelection,
  useNodePath,
  useSocketPopover,
  useTreePreviewAndPower,
} from "./path/use-tree-path";
import { TREE_KEY_HELP, useTreeShortcuts, useTreeView } from "./toolbar/use-tree-view";
import { useTreeDrawing, useTreeHitOptions } from "./use-tree-drawing";
import type { TreeDrawing } from "./use-tree-drawing";
import { TreeOverlay } from "./overlay/TreeOverlay";
import { TreeToolbar } from "./toolbar/TreeToolbar";
import { useCanvasSize } from "./use-canvas-size";
import { useRef } from "react";
import { useTreePointer } from "./pointer/use-tree-pointer";
import { useTreeSearch } from "./use-tree-search";

const DEFAULT_BUILD_REVISION = 0;
const EMPTY_MASTERY_EFFECTS: Readonly<Record<string, number>> = {};
const NO_NODES: readonly number[] = [];
const NO_JEWEL_RADII: TreeDrawing["jewelRadii"] = new Map();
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
  readonly computeNodePower?: IpcClient["computeNodePower"] | undefined;
  readonly specCompare?: TreeDrawing["specCompare"] | undefined;
  /** Controls of the tab at the start of the bar under the tree. */
  readonly toolbarExtras?: ReactNode;
}

interface TreeInteraction {
  readonly allocMode: AllocMode;
  readonly handleAllocMode: (mode: AllocMode) => void;
  readonly controls: ReturnType<typeof useTreeView>;
  readonly mastery: ReturnType<typeof useMasterySelection>;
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
  const mastery = useMasterySelection({
    allocated,
    buildGeneration,
    hasBuild,
    onPathNodeClick: handleNodeClick,
    onToggleNode: (nodeId) => props.onToggleNode(nodeId, MAIN_WEAPON_SET),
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
      mastery.handleCanvasNodeClick(nodeId);
    },
    onNodeContextMenu: socketPopover.handleNodeContextMenu,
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
  return {
    ...previewAndPower,
    allocMode,
    controls,
    handleAllocMode,
    mastery,
    pointer,
    search,
    size,
    socketPopover,
  };
}

function useCanvasDrawing(
  canvasRef: RefObject<HTMLCanvasElement | null>,
  props: TreeCanvasProps,
  state: TreeInteraction,
): void {
  useTreeDrawing(canvasRef, {
    allocated: props.allocated,
    annotations: props.annotations,
    clusterSockets: props.clusterSockets ?? NO_CLUSTER_SOCKETS,
    currentMatchId: state.search.currentId,
    focusedId: state.report.focusedId,
    game: props.game,
    hoverId: state.pointer.hover?.node.id,
    jewelRadii: props.jewelRadii ?? NO_JEWEL_RADII,
    matches: state.search.matches,
    path: state.report.previewPath ?? state.path,
    power: state.power.colors,
    refund: state.refund,
    size: state.size,
    specCompare: props.specCompare,
    tree: props.tree,
    view: state.controls.view,
    weaponSet1: props.weaponSet1Nodes ?? NO_NODES,
    weaponSet2: props.weaponSet2Nodes ?? NO_NODES,
  });
}

/**
 * Canvas with pan, zoom, search highlight, hover diff tooltip, mastery selector, and socket jewel
 * picker.
 */
function TreeCanvas(props: TreeCanvasProps): JSX.Element {
  const stageRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const state = useTreeInteraction(props, stageRef, canvasRef);
  const { controls, mastery, report, search, socketPopover } = state;
  useCanvasDrawing(canvasRef, props, state);
  const handleKeyDown = useTreeShortcuts({
    hoveredNode: state.pointer.hover?.node,
    masteryEffects: props.masteryEffects ?? EMPTY_MASTERY_EFFECTS,
    onEscape: () => {
      search.handleClear();
      mastery.handleCloseMastery();
      socketPopover.handleClose();
      report.clearFocus();
    },
    onFocusSearch: () => {
      searchRef.current?.focus();
    },
    onPan: controls.handlePan,
    onReset: controls.handleReset,
    onTogglePower: state.power.togglePower,
    onZoomIn: controls.handleZoomIn,
    onZoomOut: controls.handleZoomOut,
    timeless: props.annotations?.timeless,
  });
  return (
    <div className="tree-tab">
      <div ref={stageRef} className="tree-stage">
        <canvas
          ref={canvasRef}
          aria-label="Passive tree"
          aria-description={TREE_KEY_HELP}
          className="tree-canvas"
          tabIndex={0}
          title={TREE_KEY_HELP}
          onKeyDown={handleKeyDown}
          {...state.pointer.handlers}
        />
        <TreeOverlay
          hover={state.pointer.hover}
          containerSize={state.size}
          pathLength={state.pathLength}
          preview={state.preview}
          annotations={props.annotations}
          jewelSockets={props.jewelSockets}
          jewelItems={props.jewelItems}
          power={state.power.result}
          report={report.panel}
          masteryEffects={props.masteryEffects ?? EMPTY_MASTERY_EFFECTS}
          selectedMastery={mastery.selectedMastery}
          onSetMasteryEffect={props.onSetMasteryEffect}
          previewMasteryEffect={props.previewMasteryEffect}
          onUnallocateMastery={mastery.handleUnallocateMastery}
          onCloseMastery={mastery.handleCloseMastery}
          socketPopover={socketPopover.target}
          onSetTreeJewel={props.onSetTreeJewel}
          onCloseSocketPopover={socketPopover.handleClose}
        />
      </div>
      <TreeToolbar
        extras={props.toolbarExtras}
        game={props.game}
        allocMode={state.allocMode}
        onAllocMode={state.handleAllocMode}
        query={search.query}
        searchInputRef={searchRef}
        power={state.power.control}
        nodes={props.tree.nodes}
        allocated={props.allocated}
        allocationCounts={props.allocationCounts}
        matchCount={search.matches.size}
        onQuery={search.handleQuery}
        onClear={search.handleClear}
        onNext={search.handleNext}
        onPrev={search.handlePrev}
        onReset={controls.handleReset}
        onFitAllocated={controls.handleFitAllocated}
        onZoomIn={controls.handleZoomIn}
        onZoomOut={controls.handleZoomOut}
      />
    </div>
  );
}

export { TreeCanvas };
export type { TreeCanvasProps };
