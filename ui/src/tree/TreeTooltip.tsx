// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { NodeDiffPreview, StatDelta } from "../backend/types";
import { useLayoutEffect, useRef, useState } from "react";
import type { Hover } from "./use-tree-pointer";
import type { JSX } from "react";
import type { Size } from "./tree-geometry";
import { clampTooltipPosition } from "./tree-geometry";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };

interface TreeTooltipProps {
  readonly hover: Hover;
  readonly containerSize: Size;
  readonly preview: NodeDiffPreview | undefined;
}

function formatDelta(delta: number): string {
  let sign = "";
  if (delta > 0) {
    sign = "+";
  }
  if (Number.isInteger(delta)) {
    return `${sign}${delta.toLocaleString("en-US")}`;
  }
  return `${sign}${delta.toLocaleString("en-US", { maximumFractionDigits: 1 })}`;
}

function deltaClass(entry: StatDelta): string {
  if (entry.delta > 0) {
    return "diff-pos";
  }
  return "diff-neg";
}

function actionLabel(allocated: boolean): string {
  if (allocated) {
    return "Allocate";
  }
  return "Unallocate";
}

/** Name, stat lines, and debounced allocation stat diff of the hovered node. */
function TreeTooltip({ hover, containerSize, preview }: TreeTooltipProps): JSX.Element {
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
  }, [hover.node.id, preview]);

  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);

  return (
    <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
      <strong>{hover.node.name}</strong>
      <span className="muted"> {hover.node.kind}</span>
      {hover.node.stats.map((line) => (
        <div key={line}>{line}</div>
      ))}
      {preview !== undefined && preview.deltas.length > 0 && (
        <div className="tree-diff">
          <div className="muted">{actionLabel(preview.allocated)}:</div>
          {preview.deltas.map((entry) => (
            <div key={entry.stat} className={deltaClass(entry)}>
              {formatDelta(entry.delta)} {entry.stat}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export { TreeTooltip };
