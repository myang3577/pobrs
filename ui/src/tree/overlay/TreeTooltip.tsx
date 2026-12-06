// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { AnointedNode, TimelessNodeAnnotation } from "../../backend/tree-annotations";
import type { MasteryEffectView, NodeDiffPreview } from "../../backend/types";
import { useLayoutEffect, useRef, useState } from "react";
import type { Hover } from "../use-tree-pointer";
import type { JSX } from "react";
import type { NodePowerDetail } from "./PowerDetails";
import { OilRecipeChips } from "../../assets/ui-art/OilRecipeChips";
import { PassiveTooltipHeader } from "../../assets/ui-art/PassiveTooltipHeader";
import { PowerDetails } from "./PowerDetails";
import type { Size } from "../tree-geometry";
import { StatDeltaList } from "../../stats/StatDeltaList";
import { TimelessDetails } from "./TimelessDetails";
import { clampTooltipPosition } from "../tree-geometry";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };

interface TreeTooltipProps {
  readonly hover: Hover;
  readonly containerSize: Size;
  /** Points of the path to the node. 0 for an allocated node. */
  readonly pathLength: number;
  readonly preview: NodeDiffPreview | undefined;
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

function renderMasterySection(
  stats: readonly string[] | undefined,
  effects: readonly MasteryEffectView[],
  takenEffectIds: readonly number[] | undefined,
): JSX.Element | undefined {
  if (stats !== undefined && stats.length > 0) {
    return (
      <div className="tree-diff">
        <div className="muted">Active mastery:</div>
        {stats.map((line) => (
          <div key={line}>{line}</div>
        ))}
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
          {effect.stats.map((line) => (
            <div key={`${effect.id}:${line}`}>{line}</div>
          ))}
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

/** Name, stat lines, path length, and debounced allocation stat diff of the hovered node. */
function TreeTooltip({
  hover,
  containerSize,
  pathLength,
  preview,
  masteryEffectStats,
  takenMasteryEffectIds,
  anointed,
  timeless,
  power,
}: TreeTooltipProps): JSX.Element {
  const tipRef = useRef<HTMLDivElement>(null);
  const [tipSize, setTipSize] = useState<Size>(FALLBACK_TIP_SIZE);

  useLayoutEffect(() => {
    const element = tipRef.current;
    if (element !== null && element.offsetWidth > 0 && element.offsetHeight > 0) {
      const next = { height: element.offsetHeight, width: element.offsetWidth };
      setTipSize((prev) => {
        if (prev.width === next.width && prev.height === next.height) {
          return prev;
        }
        return next;
      });
    }
  }, [
    hover.node.id,
    pathLength,
    preview,
    masteryEffectStats,
    takenMasteryEffectIds,
    anointed,
    timeless,
    power,
  ]);

  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);
  const allocatedMastery = masteryEffectStats !== undefined && masteryEffectStats.length > 0;

  return (
    <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
      <PassiveTooltipHeader node={hover.node} allocatedMastery={allocatedMastery} />
      <div className="tree-tooltip-body">
        {hover.node.stats.map((line) => (
          <div key={line}>{line}</div>
        ))}
        {renderRecipeSection(hover.node.recipe)}
        {anointed !== undefined && (
          <div className="tree-annotation-source">Granted by: {anointed.source}</div>
        )}
        {timeless !== undefined && <TimelessDetails change={timeless} />}
        {renderMasterySection(
          masteryEffectStats,
          hover.node.mastery_effects,
          takenMasteryEffectIds,
        )}
        {pathLength > 0 && <div className="tree-path-length">{pathLabel(pathLength)}</div>}
        {power !== undefined && <PowerDetails power={power} />}
        {renderPreviewSection(preview)}
      </div>
    </div>
  );
}

export { TreeTooltip };
