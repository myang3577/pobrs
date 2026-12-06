// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  AllocationCounts,
  Game,
  IpcClient,
  NodeDiffPreview,
  TreeGraphView,
} from "../backend/types";
import type { JSX, KeyboardEvent, RefObject } from "react";
import {
  MAIN_WEAPON_SET,
  countUnallocatedNodes,
  useAllocMode,
  useMasterySelection,
  useNodePath,
  usePathPreview,
  usePowerWithReport,
} from "./path/use-tree-path";
import { TREE_KEY_HELP, handleTreeKey, useTreeView } from "./toolbar/use-tree-view";
import { useCallback, useMemo, useRef } from "react";
import { useTreeDrawing, useTreeNodeRadii } from "./use-tree-drawing";
import type { TreeDrawing } from "./use-tree-drawing";
import { TreeOverlay } from "./overlay/TreeOverlay";
import { TreeToolbar } from "./toolbar/TreeToolbar";
import { useCanvasSize } from "./use-canvas-size";
import { useTreePointer } from "./use-tree-pointer";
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
  /** The radius of the jewel in each socket node, by node ID. Hovered sockets draw it as a ring. */
  readonly jewelRadii?: TreeDrawing["jewelRadii"] | undefined;
  /** The mounted `PoE` 1 cluster jewel child sockets. A hover on one draws no jewel rings. */
  readonly clusterSockets?: TreeDrawing["clusterSockets"] | undefined;
  /** Item and jewel annotations by node ID. They draw as halos and show in the tooltip. */
  readonly annotations?: TreeDrawing["annotations"];
  /** Nodes allocated for weapon set 1. They draw in the set 1 color. `PoE` 2 only. */
  readonly weaponSet1Nodes?: readonly number[] | undefined;
  /** Nodes allocated for weapon set 2. They draw in the set 2 color. `PoE` 2 only. */
  readonly weaponSet2Nodes?: readonly number[] | undefined;
  readonly hasBuild: boolean;
  readonly buildGeneration?: number | undefined;
  readonly buildRevision?: number | undefined;
  /** Called with the id of a node that the user clicks. */
  readonly onToggleNode: (nodeId: number, weaponSet: AllocMode) => unknown;
  readonly onAllocatePath?:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => unknown)
    | undefined;
  readonly onSetMasteryEffect?: ((nodeId: number, effectId: number | null) => void) | undefined;
  readonly onPreviewNode?:
    | ((nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onPreviewPath?:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  /** Calculates the power heatmap. Without it the tree has no power selector. */
  readonly computeNodePower?: IpcClient["computeNodePower"] | undefined;
  readonly specCompare?: TreeDrawing["specCompare"] | undefined;
}

interface TreeInteraction {
  readonly allocMode: AllocMode;
  readonly setAllocMode: (mode: AllocMode) => void;
  readonly controls: {
    readonly handleCenterOn: (node: { readonly x: number; readonly y: number }) => void;
    readonly handleFitAllocated: () => void;
    readonly handlePan: (dx: number, dy: number) => void;
    readonly handleReset: () => void;
    readonly handleZoomIn: () => void;
    readonly handleZoomOut: () => void;
  };
  readonly mastery: ReturnType<typeof useMasterySelection>;
  readonly pathLength: number;
  readonly pointer: ReturnType<typeof useTreePointer>;
  readonly power: ReturnType<typeof usePowerWithReport>["power"];
  readonly report: ReturnType<typeof usePowerWithReport>["report"];
  readonly preview: NodeDiffPreview | undefined;
  readonly search: ReturnType<typeof useTreeSearch>;
  readonly size: { readonly width: number; readonly height: number };
}

/** Search of the tree nodes, their allocation, timeless jewel changes, and cluster sockets. */
function useNodeSearch(
  props: TreeCanvasProps,
  allocated: ReadonlySet<number>,
  onSelect: TreeInteraction["controls"]["handleCenterOn"],
): ReturnType<typeof useTreeSearch> {
  const timeless = props.annotations?.timeless;
  const { clusterSockets } = props;
  return useTreeSearch(props.tree.nodes, { allocated, clusterSockets, onSelect, timeless });
}

function useTreeInteraction(
  props: TreeCanvasProps,
  stageRef: RefObject<HTMLDivElement | null>,
  canvasRef: RefObject<HTMLCanvasElement | null>,
): TreeInteraction {
  const {
    allocated,
    buildGeneration,
    buildRevision = DEFAULT_BUILD_REVISION,
    clusterSockets = NO_CLUSTER_SOCKETS,
    game,
    hasBuild,
    jewelRadii = NO_JEWEL_RADII,
    tree,
    weaponSet1Nodes = NO_NODES,
    weaponSet2Nodes = NO_NODES,
  } = props;
  const [allocMode, setSelectedAllocMode] = useAllocMode(game);
  const size = useCanvasSize(stageRef);
  const { fit, view, setView, ...controls } = useTreeView(tree.nodes, allocated, size);
  const { allocatedSet, handleNodeClick, pathTo } = useNodePath({
    allocMode,
    allocated,
    onAllocatePath: props.onAllocatePath,
    onToggleNode: props.onToggleNode,
    tree,
    weaponSet1: weaponSet1Nodes,
    weaponSet2: weaponSet2Nodes,
  });
  const search = useNodeSearch(props, allocatedSet, controls.handleCenterOn);
  const mastery = useMasterySelection({
    allocated,
    buildGeneration,
    hasBuild,
    onPathNodeClick: handleNodeClick,
    onToggleNode: (nodeId) => props.onToggleNode(nodeId, MAIN_WEAPON_SET),
    pathTo,
    tree,
  });
  const pointer = useTreePointer({
    canvasRef,
    fit,
    nodeRadii: useTreeNodeRadii(game, view.scale),
    nodes: tree.nodes,
    onNodeClick: mastery.handleCanvasNodeClick,
    setView,
    view,
  });
  const hoverId = pointer.hover?.node.id;
  const allocatedKey = useMemo(() => allocated.join(","), [allocated]);
  const revision = `${buildRevision}:${allocatedKey}:${allocMode}`;
  const { power, report } = usePowerWithReport(
    { allocMode, compute: props.computeNodePower, enabled: hasBuild, revision },
    { allocated: allocatedSet, buildGeneration, onCenter: controls.handleCenterOn, pathTo, tree },
  );
  const { path, preview, refund } = usePathPreview({
    allocMode,
    hasBuild,
    hoverId,
    hoverKind: pointer.hover?.node.kind,
    onPreviewNode: props.onPreviewNode,
    onPreviewPath: props.onPreviewPath,
    pathTo,
    revision,
  });
  useTreeDrawing(canvasRef, {
    allocated,
    annotations: props.annotations,
    clusterSockets,
    currentMatchId: search.currentId,
    focusedId: report.focusedId,
    game,
    hoverId,
    jewelRadii,
    matches: search.matches,
    path: report.previewPath ?? path,
    power: power.colors,
    refund,
    size,
    specCompare: props.specCompare,
    tree,
    view,
    weaponSet1: weaponSet1Nodes,
    weaponSet2: weaponSet2Nodes,
  });
  return {
    allocMode,
    controls,
    mastery,
    pathLength: countUnallocatedNodes(path, allocatedSet),
    pointer,
    power,
    preview,
    report,
    search,
    setAllocMode: setSelectedAllocMode,
    size,
  };
}

/**
 * Canvas with pan, zoom, search highlight, hover diff tooltip, and mastery effect selector. A
 * click allocates the path to a node, opens an allocated mastery's effect selector, or unallocates
 * an allocated node.
 */
function TreeCanvas(props: TreeCanvasProps): JSX.Element {
  const { tree, allocated, allocationCounts, masteryEffects = EMPTY_MASTERY_EFFECTS } = props;
  const stageRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const interaction = useTreeInteraction(props, stageRef, canvasRef);
  const { allocMode, controls, mastery, pathLength, pointer, power, preview, search, size } =
    interaction;
  const { report, setAllocMode } = interaction;
  const { handleClear } = search;
  const { handleCloseMastery } = mastery;
  const { clearFocus } = report;
  const handleKeyDown = useCallback(
    (event: KeyboardEvent<HTMLCanvasElement>) => {
      handleTreeKey(event, {
        onEscape: () => {
          handleClear();
          handleCloseMastery();
          clearFocus();
        },
        onFocusSearch: () => {
          searchRef.current?.focus();
        },
        onPan: controls.handlePan,
        onReset: controls.handleReset,
        onZoomIn: controls.handleZoomIn,
        onZoomOut: controls.handleZoomOut,
      });
    },
    [clearFocus, controls, handleClear, handleCloseMastery],
  );
  return (
    <div className="tree-tab">
      <TreeToolbar
        game={props.game}
        allocMode={allocMode}
        onAllocMode={setAllocMode}
        query={search.query}
        searchInputRef={searchRef}
        power={power.control}
        nodes={tree.nodes}
        allocated={allocated}
        allocationCounts={allocationCounts}
        weaponSet1Nodes={props.weaponSet1Nodes}
        weaponSet2Nodes={props.weaponSet2Nodes}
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
      <div ref={stageRef} className="tree-stage">
        <canvas
          ref={canvasRef}
          aria-label="Passive tree"
          aria-description={TREE_KEY_HELP}
          className="tree-canvas"
          tabIndex={0}
          title={TREE_KEY_HELP}
          onKeyDown={handleKeyDown}
          {...pointer.handlers}
        />
        <TreeOverlay
          hover={pointer.hover}
          containerSize={size}
          pathLength={pathLength}
          preview={preview}
          annotations={props.annotations}
          power={power.result}
          report={report.panel}
          masteryEffects={masteryEffects}
          selectedMastery={mastery.selectedMastery}
          onSetMasteryEffect={props.onSetMasteryEffect}
          onUnallocateMastery={mastery.handleUnallocateMastery}
          onCloseMastery={mastery.handleCloseMastery}
        />
      </div>
    </div>
  );
}

export { TreeCanvas };
export type { TreeCanvasProps };
