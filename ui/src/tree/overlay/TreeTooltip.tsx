// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { useLayoutEffect, useRef, useState } from "react";
import type { Hover } from "../use-tree-pointer";
import type { JSX } from "react";
import type { NodeDiffPreview } from "../../backend/types";
import type { Size } from "../tree-geometry";
import { StatDeltaList } from "../../stats/StatDeltaList";
import { clampTooltipPosition } from "../tree-geometry";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };

interface TreeTooltipProps {
  readonly hover: Hover;
  readonly containerSize: Size;
  /** Points of the path to the node. 0 for an allocated node. */
  readonly pathLength: number;
  readonly preview: NodeDiffPreview | undefined;
  readonly masteryEffectStats?: readonly string[] | undefined;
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
  }, [hover.node.id, pathLength, preview]);

  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);

  return (
    <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
      <strong>{hover.node.name}</strong>
      <span className="muted"> {hover.node.kind}</span>
      {hover.node.stats.map((line) => (
        <div key={line}>{line}</div>
      ))}
      {masteryEffectStats !== undefined && masteryEffectStats.length > 0 && (
        <div className="tree-diff">
          <div className="muted">Active mastery:</div>
          {masteryEffectStats.map((line) => (
            <div key={line}>{line}</div>
          ))}
        </div>
      )}
      {pathLength > 0 && <div className="tree-path-length">{pathLabel(pathLength)}</div>}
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
