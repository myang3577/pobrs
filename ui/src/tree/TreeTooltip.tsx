// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { Hover } from "./use-tree-pointer";
import type { JSX } from "react";

const OFFSET = 14;

/** Name and stat lines of the hovered node. */
function TreeTooltip({ hover }: { readonly hover: Hover }): JSX.Element {
  return (
    <div
      className="tree-tooltip"
      role="tooltip"
      style={{ left: hover.point.x + OFFSET, top: hover.point.y + OFFSET }}
    >
      <strong>{hover.node.name}</strong>
      <span className="muted"> {hover.node.kind}</span>
      {hover.node.stats.map((line) => (
        <div key={line}>{line}</div>
      ))}
    </div>
  );
}

export { TreeTooltip };
