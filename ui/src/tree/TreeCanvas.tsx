// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { TREE_KEY_HELP, useTreeShortcuts } from "./toolbar/use-tree-view";
import type { TreeCanvasProps, TreeInteraction } from "./use-tree-interaction";
import { AllocModeBand } from "./overlay/AllocModeBand";
import { NodeChoicePickers } from "./choices/NodeChoicePickers";
import { PowerReportPanel } from "./overlay/power/PowerReportPanel";
import type { TreeDrawing } from "./use-tree-drawing";
import { TreeOverlay } from "./overlay/TreeOverlay";
import { TreeToolbar } from "./toolbar/TreeToolbar";
import type { TreeToolbarProps } from "./toolbar/TreeToolbar";
import { useRef } from "react";
import { useTreeDrawing } from "./use-tree-drawing";
import { useTreeInteraction } from "./use-tree-interaction";

interface TreeCanvasViewProps extends TreeCanvasProps {
  /** The controls of the tab in the bar under the tree, around the search. */
  readonly barControls?: TreeToolbarProps["controls"];
  /** Renders only the search input in the footer, as in Compare Tree. */
  readonly searchOnlyToolbar?: boolean | undefined;
}

const EMPTY_MASTERY_EFFECTS: Readonly<Record<string, number>> = {};
const EMPTY_WEAPON_SET_NODES: readonly [readonly number[], readonly number[], readonly number[]] = [
  [],
  [],
  [],
];
const NO_JEWEL_RADII: TreeDrawing["jewelRadii"] = new Map();
const NO_CLUSTER_SOCKETS: TreeDrawing["clusterSockets"] = new Set();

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
    tracing: state.trace !== undefined,
    tree: props.tree,
    view: state.controls.view,
    weaponSetNodes: props.weaponSetNodes ?? EMPTY_WEAPON_SET_NODES,
  });
}

/**
 * Canvas with pan, zoom, search highlight, hover diff tooltip, mastery selector, and socket jewel
 * picker. Like upstream `TreeTab`, the bar is under the tree and the power report drawer under
 * the bar.
 */
function TreeCanvas(props: TreeCanvasViewProps): JSX.Element {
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
          onKeyDown={handleKeyDown}
          {...state.pointer.handlers}
        />
        <TreeOverlay
          hover={state.tooltipHover}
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
          comparedMasteries={props.specCompare?.comparedMasteries}
          warnings={state.warnings}
          masteryEffects={props.masteryEffects ?? EMPTY_MASTERY_EFFECTS}
          selectedMastery={choices.mastery.selectedMastery}
          onSelectMasteryEffect={choices.mastery.handleSelectEffect}
          previewMasteryEffect={props.previewMasteryEffect}
          onCloseMastery={choices.mastery.handleCloseMastery}
          socketPopover={socketPopover.target}
          onSetTreeJewel={props.onSetTreeJewel}
          onCloseSocketPopover={socketPopover.handleClose}
        />
        <NodeChoicePickers choices={props.nodeChoices} state={choices} />
        <AllocModeBand allocMode={state.allocMode} />
      </div>
      <TreeToolbar
        controls={props.barControls}
        searchOnly={props.searchOnlyToolbar}
        query={search.query}
        searchInputRef={searchRef}
        power={state.power.control}
        onQuery={search.handleQuery}
        onNext={search.handleNext}
        onPrev={search.handlePrev}
      />
      {report.panel !== undefined && <PowerReportPanel report={report.panel} />}
    </div>
  );
}

export { TreeCanvas };
