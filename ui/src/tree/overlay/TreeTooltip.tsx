// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { NodeDiffPreview, StatDelta } from "../../backend/types";
import { useLayoutEffect, useRef, useState } from "react";
import type { Hover } from "../use-tree-pointer";
import type { JSX } from "react";
import type { Size } from "../tree-geometry";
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

function formatNumber(value: number): string {
  let sign = "";
  if (value > 0) {
    sign = "+";
  }
  if (Number.isInteger(value)) {
    return `${sign}${value.toLocaleString("en-US")}`;
  }
  return `${sign}${value.toLocaleString("en-US", { maximumFractionDigits: 1 })}`;
}

function formatDelta(entry: StatDelta): string {
  if (entry.stat === "MovementSpeedMod") {
    return `${formatNumber(entry.delta * 100)}%`;
  }
  return formatNumber(entry.delta);
}

function deltaClass(entry: StatDelta): string {
  if (entry.delta > 0) {
    return "diff-pos";
  }
  return "diff-neg";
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
          {preview.deltas.map((entry) => (
            <div key={entry.stat} className={deltaClass(entry)}>
              {formatDelta(entry)} {entry.stat}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export { TreeTooltip };
