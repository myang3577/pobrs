// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { AnointedNode, TimelessNodeAnnotation } from "../../backend/tree-annotations";
import { useLayoutEffect, useRef, useState } from "react";
import type { Hover } from "../use-tree-pointer";
import type { JSX } from "react";
import type { NodeDiffPreview } from "../../backend/types";
import type { NodePowerDetail } from "./PowerDetails";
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

/** Name, stat lines, path length, and debounced allocation stat diff of the hovered node. */
function TreeTooltip({
  hover,
  containerSize,
  pathLength,
  preview,
  masteryEffectStats,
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
  }, [hover.node.id, pathLength, preview, anointed, timeless, power]);

  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);

  return (
    <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
      <strong>{hover.node.name}</strong>
      <span className="muted"> {hover.node.kind}</span>
      {hover.node.stats.map((line) => (
        <div key={line}>{line}</div>
      ))}
      {anointed !== undefined && (
        <div className="tree-annotation-source">Granted by: {anointed.source}</div>
      )}
      {timeless !== undefined && <TimelessDetails change={timeless} />}
      {masteryEffectStats !== undefined && masteryEffectStats.length > 0 && (
        <div className="tree-diff">
          <div className="muted">Active mastery:</div>
          {masteryEffectStats.map((line) => (
            <div key={line}>{line}</div>
          ))}
        </div>
      )}
      {pathLength > 0 && <div className="tree-path-length">{pathLabel(pathLength)}</div>}
      {power !== undefined && <PowerDetails power={power} />}
      {preview !== undefined && preview.deltas.length > 0 && (
        <div className="tree-diff">
          <div className="muted">{actionLabel(preview.allocated)}:</div>
          <StatDeltaList deltas={preview.deltas} />
        </div>
      )}
    </div>
  );
}

export { TreeTooltip };
