// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AnointedNode, TimelessNodeAnnotation } from "../../backend/tree-annotations";
import type { JSX, RefObject } from "react";
import type { MasteryEffectView, NodeDiffPreview, TreeNodeView } from "../../backend/types";
import type { Point, Size } from "../tree-geometry";
import { useLayoutEffect, useRef, useState } from "react";
import { ItemCard } from "../../tabs/items/card/ItemCard";
import type { NodePowerDetail } from "./PowerDetails";
import { OilRecipeChips } from "../../assets/ui-art/OilRecipeChips";
import { PassiveTooltipHeader } from "../../assets/ui-art/PassiveTooltipHeader";
import { PowerDetails } from "./PowerDetails";
import { StatDeltaList } from "../../stats/StatDeltaList";
import { TimelessDetails } from "./TimelessDetails";
import { clampTooltipPosition } from "../tree-geometry";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };
const SOCKET_JEWEL_TIP = "Right-click socket to change jewel · Hold Shift/Ctrl to hide";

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
  readonly socketedJewelRaw?: string | undefined;
  readonly masteryEffectStats?: readonly string[] | undefined;
  /** Mastery effect IDs already allocated on other mastery nodes of the active spec. */
  readonly takenMasteryEffectIds?: readonly number[] | undefined;
  /** The item that allocates the node: an anoint or an instill. */
  readonly anointed?: AnointedNode | undefined;
  /** The change of a timeless jewel in range. */
  readonly timeless?: TimelessNodeAnnotation | undefined;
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

function renderPreviewSection(preview: NodeDiffPreview | undefined): JSX.Element | undefined {
  if (preview === undefined || preview.deltas.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-diff">
      <div className="muted">{actionLabel(preview.allocated)}:</div>
      <StatDeltaList deltas={preview.deltas} />
    </div>
  );
}

function useTooltipSize(tipRef: RefObject<HTMLDivElement | null>, props: TreeTooltipProps): Size {
  const [tipSize, setTipSize] = useState<Size>(FALLBACK_TIP_SIZE);
  useLayoutEffect(() => {
    const element = tipRef.current;
    if (element === null || element.offsetWidth <= 0 || element.offsetHeight <= 0) {
      return;
    }
    const next = { height: element.offsetHeight, width: element.offsetWidth };
    setTipSize((prev) => {
      if (prev.width === next.width && prev.height === next.height) {
        return prev;
      }
      return next;
    });
  }, [
    tipRef,
    props.hover.node.id,
    props.pathLength,
    props.preview,
    props.socketedJewelRaw,
    props.masteryEffectStats,
    props.takenMasteryEffectIds,
    props.anointed,
    props.timeless,
    props.power,
  ]);
  return tipSize;
}

function renderNodeBody(props: TreeTooltipProps): JSX.Element {
  const { hover, pathLength, preview, masteryEffectStats, takenMasteryEffectIds } = props;
  const { anointed, timeless, power } = props;
  return (
    <div className="tree-tooltip-body">
      {renderLines(hover.node.stats, "stat")}
      {renderRecipeSection(hover.node.recipe)}
      {anointed !== undefined && (
        <div className="tree-annotation-source">Granted by: {anointed.source}</div>
      )}
      {timeless !== undefined && <TimelessDetails change={timeless} />}
      {renderMasterySection(masteryEffectStats, hover.node.mastery_effects, takenMasteryEffectIds)}
      {renderTextSection(hover.node.reminder_text, "tree-tooltip-reminder")}
      {renderTextSection(hover.node.flavour_text, "tree-tooltip-flavour")}
      {pathLength > 0 && <div className="tree-path-length">{pathLabel(pathLength)}</div>}
      {power !== undefined && <PowerDetails power={power} />}
      {renderPreviewSection(preview)}
    </div>
  );
}

/** Name, stat lines, path length, and debounced allocation stat diff of the hovered node. */
function TreeTooltip(props: TreeTooltipProps): JSX.Element {
  const { hover, containerSize, preview, socketedJewelRaw, masteryEffectStats, timeless } = props;
  const tipRef = useRef<HTMLDivElement>(null);
  const tipSize = useTooltipSize(tipRef, props);
  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);
  const allocatedMastery = masteryEffectStats !== undefined && masteryEffectStats.length > 0;

  if (hover.node.kind === "socket" && socketedJewelRaw !== undefined) {
    return (
      <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
        <div className="tree-tooltip-jewel">
          <ItemCard raw={socketedJewelRaw} label={`Socketed jewel in ${hover.node.name}`} />
        </div>
        <div className="tree-tooltip-body">
          {timeless !== undefined && <TimelessDetails change={timeless} />}
          {renderPreviewSection(preview)}
          <div className="tree-tooltip-tip">{SOCKET_JEWEL_TIP}</div>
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
