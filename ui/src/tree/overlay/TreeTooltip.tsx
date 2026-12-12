// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AnointedNode, TimelessNodeAnnotation } from "../../backend/tree-annotations";
import type { Dispatch, JSX, RefObject, SetStateAction } from "react";
import type {
  JewelItemView,
  MasteryEffectView,
  NodeDiffPreview,
  TreeNodeView,
} from "../../backend/types";
import type { Point, Size } from "../tree-geometry";
import { useLayoutEffect, useRef, useState } from "react";
import { ItemCard } from "../../tabs/items/card/ItemCard";
import type { NodePowerDetail } from "./power/PowerDetails";
import { OilRecipeChips } from "../../assets/ui-art/OilRecipeChips";
import { PassiveTooltipHeader } from "../../assets/ui-art/PassiveTooltipHeader";
import { PowerDetails } from "./power/PowerDetails";
import { StatDiffSection } from "../../shared/StatDiffSection";
import { TimelessDetails } from "./TimelessDetails";
import { clampTooltipPosition } from "../tree-geometry";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };
const SOCKET_JEWEL_CHANGE_TIP = "Right-click socket to change jewel · Hold Shift/Ctrl to hide";
const SOCKET_JEWEL_HIDE_TIP = "Hold Shift/Ctrl to hide";
const SOCKET_JEWEL_INSERT_TIP = "Right-click socket to insert jewel";

interface TooltipHover {
  readonly node: TreeNodeView;
  readonly point: Point;
}

interface TreeTooltipProps {
  readonly hover: TooltipHover;
  readonly containerSize: Size;
  /** Points of the path to the node. 0 for an allocated node. */
  readonly pathLength: number;
  readonly preview: NodeDiffPreview | undefined;
  /** Raw item text of the jewel socketed in the hovered allocated socket, if any. */
  readonly socketedJewel?: JewelItemView | undefined;
  /** Whether the hovered socket node is allocated on the active spec. */
  readonly isAllocatedSocket?: boolean | undefined;
  /** Whether right-clicking an allocated socket can assign or remove a jewel. */
  readonly canEditJewel?: boolean | undefined;
  readonly masteryEffectStats?: readonly string[] | undefined;
  /** Mastery effect IDs already allocated on other mastery nodes of the active spec. */
  readonly takenMasteryEffectIds?: readonly number[] | undefined;
  /** The item that allocates the node: an anoint or an instill. */
  readonly anointed?: AnointedNode | undefined;
  /** The change of a timeless jewel in range. */
  readonly timeless?: TimelessNodeAnnotation | undefined;
  /** The distance of an allocated socket to the class start. */
  readonly startDistance?: number | undefined;
  /** The power heatmap entry of a candidate node. */
  readonly power?: NodePowerDetail | undefined;
}

function pathLabel(length: number): string {
  if (length === 1) {
    return "Path: 1 point";
  }
  return `Path: ${length} points`;
}

function actionLabel(allocated: boolean): string {
  if (allocated) {
    return "Allocate";
  }
  return "Unallocate";
}

function renderLines(lines: readonly string[], prefix: string): readonly JSX.Element[] {
  return lines.map((line, index) => (
    // Stat, reminder, and flavour lines have no ID and can repeat; order is static per node.
    // oxlint-disable-next-line react/no-array-index-key
    <div key={`${prefix}:${index}:${line}`}>{line}</div>
  ));
}

function renderRecipeSection(recipe: readonly string[] | undefined): JSX.Element | undefined {
  if (recipe === undefined || recipe.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-tooltip-recipe" aria-label="Anoint recipe">
      <OilRecipeChips recipe={recipe} />
    </div>
  );
}

function renderTextSection(
  lines: readonly string[] | undefined,
  className: string,
): JSX.Element | undefined {
  if (lines === undefined || lines.length === 0) {
    return undefined;
  }
  return <div className={className}>{renderLines(lines, className)}</div>;
}

function renderMasterySection(
  stats: readonly string[] | undefined,
  effects: readonly MasteryEffectView[],
  takenEffectIds: readonly number[] | undefined,
): JSX.Element | undefined {
  if (stats !== undefined && stats.length > 0) {
    return (
      <div className="tree-diff">
        <div className="muted">Active mastery:</div>
        {renderLines(stats, "active")}
      </div>
    );
  }
  const available = effects.filter((effect) => takenEffectIds?.includes(effect.id) !== true);
  if (available.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-diff">
      <div className="muted">Available Mastery options:</div>
      {available.map((effect) => (
        <div key={effect.id} className="tree-mastery-option">
          {renderLines(effect.stats, String(effect.id))}
        </div>
      ))}
    </div>
  );
}

function renderStartDistance(distance: number | undefined): JSX.Element | undefined {
  if (distance === undefined || distance === 0) {
    return undefined;
  }
  return <div className="tree-path-length">Distance to start: {distance}</div>;
}

/** The allocation stat diff. Ctrl+D hides it. */
function renderPreviewSection(preview: NodeDiffPreview | undefined): JSX.Element | undefined {
  if (preview === undefined) {
    return undefined;
  }
  return (
    <StatDiffSection
      heading={actionLabel(preview.allocated)}
      deltas={preview.deltas}
      className="tree-diff"
    />
  );
}

function updateTooltipSize(
  element: HTMLDivElement,
  setTipSize: Dispatch<SetStateAction<Size>>,
): void {
  if (element.offsetWidth <= 0 || element.offsetHeight <= 0) {
    return;
  }
  const next = { height: element.offsetHeight, width: element.offsetWidth };
  setTipSize((prev) => {
    if (prev.width === next.width && prev.height === next.height) {
      return prev;
    }
    return next;
  });
}

function useTooltipSize(tipRef: RefObject<HTMLDivElement | null>, props: TreeTooltipProps): Size {
  const [tipSize, setTipSize] = useState<Size>(FALLBACK_TIP_SIZE);
  const isJewelCard = props.hover.node.kind === "socket" && props.socketedJewel !== undefined;
  useLayoutEffect(() => {
    const element = tipRef.current;
    if (element === null) {
      return;
    }
    updateTooltipSize(element, setTipSize);
  }, [
    tipRef,
    props.hover.node.id,
    props.pathLength,
    props.preview,
    props.socketedJewel,
    props.isAllocatedSocket,
    props.canEditJewel,
    props.masteryEffectStats,
    props.takenMasteryEffectIds,
    props.anointed,
    props.timeless,
    props.power,
  ]);
  useLayoutEffect(() => {
    const element = tipRef.current;
    if (element === null || typeof ResizeObserver === "undefined") {
      return (): void => {
        // ResizeObserver is unavailable or tooltip is unmounted.
      };
    }
    const observer = new ResizeObserver(() => {
      updateTooltipSize(element, setTipSize);
    });
    observer.observe(element);
    return (): void => {
      observer.disconnect();
    };
  }, [tipRef, isJewelCard]);
  return tipSize;
}

/** How the user changes the choice of the node. */
function nodeChoiceTip(node: TreeNodeView): string | undefined {
  if (node.choice === undefined || node.choice.kind === "class") {
    return undefined;
  }
  if (node.choice.kind === "attribute") {
    return "Right-click to change the attribute";
  }
  if (node.kind === "mastery") {
    return "Right-click to edit the runegraft";
  }
  return "Right-click to edit the tattoo";
}

function renderNodeBody(props: TreeTooltipProps): JSX.Element {
  const { hover, pathLength, preview, masteryEffectStats, takenMasteryEffectIds } = props;
  const { anointed, canEditJewel, isAllocatedSocket, timeless, power } = props;
  const choiceTip = nodeChoiceTip(hover.node);
  const showInsertTip =
    hover.node.kind === "socket" && isAllocatedSocket === true && canEditJewel === true;
  return (
    <div className="tree-tooltip-body">
      {renderLines(hover.node.stats, "stat")}
      {renderRecipeSection(hover.node.recipe)}
      {anointed !== undefined && (
        <div className="tree-annotation-source">Granted by: {anointed.source}</div>
      )}
      {timeless !== undefined && <TimelessDetails change={timeless} />}
      {hover.node.replaced !== true &&
        renderMasterySection(masteryEffectStats, hover.node.mastery_effects, takenMasteryEffectIds)}
      {renderTextSection(hover.node.reminder_text, "tree-tooltip-reminder")}
      {renderTextSection(hover.node.flavour_text, "tree-tooltip-flavour")}
      {renderStartDistance(props.startDistance)}
      {pathLength > 0 && <div className="tree-path-length">{pathLabel(pathLength)}</div>}
      {power !== undefined && <PowerDetails power={power} />}
      {renderPreviewSection(preview)}
      {showInsertTip && <div className="tree-tooltip-tip">{SOCKET_JEWEL_INSERT_TIP}</div>}
      {choiceTip !== undefined && <div className="tree-tooltip-tip">{choiceTip}</div>}
    </div>
  );
}

function socketJewelTip(canEditJewel: boolean | undefined): string {
  if (canEditJewel === true) {
    return SOCKET_JEWEL_CHANGE_TIP;
  }
  return SOCKET_JEWEL_HIDE_TIP;
}

/** Name, stat lines, path length, and debounced allocation stat diff of the hovered node. */
function TreeTooltip(props: TreeTooltipProps): JSX.Element {
  const { hover, containerSize, preview, socketedJewel, canEditJewel } = props;
  const { masteryEffectStats, timeless } = props;
  const tipRef = useRef<HTMLDivElement>(null);
  const tipSize = useTooltipSize(tipRef, props);
  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);
  const allocatedMastery = masteryEffectStats !== undefined && masteryEffectStats.length > 0;

  if (hover.node.kind === "socket" && socketedJewel !== undefined) {
    return (
      <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
        <div className="tree-tooltip-jewel">
          <ItemCard
            raw={socketedJewel.raw}
            itemId={socketedJewel.id}
            label={`Socketed jewel in ${hover.node.name}`}
          />
        </div>
        <div className="tree-tooltip-body">
          {timeless !== undefined && <TimelessDetails change={timeless} />}
          {renderStartDistance(props.startDistance)}
          {renderPreviewSection(preview)}
          <div className="tree-tooltip-tip">{socketJewelTip(canEditJewel)}</div>
        </div>
      </div>
    );
  }

  return (
    <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
      <PassiveTooltipHeader node={hover.node} allocatedMastery={allocatedMastery} />
      {renderNodeBody(props)}
    </div>
  );
}

export { TreeTooltip };
