// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { TREE_KEY_HELP, useTreeShortcuts } from "./toolbar/use-tree-view";
import type { TreeCanvasProps, TreeInteraction } from "./use-tree-interaction";
import { NodeChoicePickers } from "./choices/NodeChoicePickers";
import type { NodePowerResult } from "../backend/types";
import type { TreeDrawing } from "./use-tree-drawing";
import { TreeOverlay } from "./overlay/TreeOverlay";
import { TreeToolbar } from "./toolbar/TreeToolbar";
import { useRef } from "react";
import { useTreeDrawing } from "./use-tree-drawing";
import { useTreeInteraction } from "./use-tree-interaction";

const EMPTY_MASTERY_EFFECTS: Readonly<Record<string, number>> = {};
const EMPTY_WEAPON_SET_NODES: readonly [readonly number[], readonly number[], readonly number[]] = [
  [],
  [],
  [],
];
const NO_JEWEL_RADII: TreeDrawing["jewelRadii"] = new Map();
const NO_CLUSTER_SOCKETS: TreeDrawing["clusterSockets"] = new Set();

/** The heatmap result and the label of its stat, for the tooltip. */
function heatmapPower(
  power: TreeInteraction["power"],
): { readonly result: NodePowerResult; readonly label: string } | undefined {
  if (power.result === undefined) {
    return undefined;
  }
  return { label: power.label, result: power.result };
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
    hoverId: state.hover?.node.id,
    jewelRadii: props.jewelRadii ?? NO_JEWEL_RADII,
    matches: state.search.matches,
    path: state.report.previewPath ?? state.path,
    power: state.power.colors,
    refund: state.refund,
    size: state.size,
    specCompare: props.specCompare,
    tree: props.tree,
    view: state.controls.view,
    weaponSetNodes: props.weaponSetNodes ?? EMPTY_WEAPON_SET_NODES,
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
  const { choices, controls, report, search, socketPopover } = state;
  useCanvasDrawing(canvasRef, props, state);
  const handleKeyDown = useTreeShortcuts({
    hoveredNode: state.hover?.node,
    masteryEffects: props.masteryEffects ?? EMPTY_MASTERY_EFFECTS,
    onEscape: () => {
      search.handleClear();
      choices.handleClose();
      socketPopover.handleClose();
      report.clearFocus();
    },
    onFocusSearch: () => {
      searchRef.current?.focus();
    },
    onManageSpecs: props.onManageSpecs,
    onPan: controls.handlePan,
    onReset: controls.handleReset,
    onStepSpec: props.onStepSpec,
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
          hover={state.hover}
          containerSize={state.size}
          pathLength={state.pathLength}
          trace={state.trace}
          preview={state.preview}
          alone={state.alone}
          goldPerPoint={props.allocationCounts?.gold_per_point}
          notes={props.nodeChoices?.notes?.notes}
          annotations={props.annotations}
          jewelSockets={props.jewelSockets}
          jewelItems={props.jewelItems}
          comparedJewels={props.comparedJewels}
          power={heatmapPower(state.power)}
          report={report.panel}
          masteryEffects={props.masteryEffects ?? EMPTY_MASTERY_EFFECTS}
          selectedMastery={choices.mastery.selectedMastery}
          onSetMasteryEffect={props.onSetMasteryEffect}
          previewMasteryEffect={props.previewMasteryEffect}
          onUnallocateMastery={choices.mastery.handleUnallocateMastery}
          onCloseMastery={choices.mastery.handleCloseMastery}
          socketPopover={socketPopover.target}
          onSetTreeJewel={props.onSetTreeJewel}
          onCloseSocketPopover={socketPopover.handleClose}
        />
        <NodeChoicePickers choices={props.nodeChoices} state={choices} />
      </div>
      <TreeToolbar
        extras={props.toolbarExtras}
        searchOnly={props.searchOnlyToolbar}
        game={props.game}
        allocMode={state.allocMode}
        weaponSetCount={props.weaponSetCount}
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
