import type { JSX } from "react";
import type { TimelessNodeAnnotation } from "../../../backend/tree-annotations";

const NO_STATS = 0;

function timelessStatsLabel(replaced: boolean): string {
  if (replaced) {
    return "Replaced stats:";
  }
  return "Added stats:";
}

/** The timeless jewel, the changed name, and the replaced or added stats of a node. */
function TimelessDetails({ change }: { readonly change: TimelessNodeAnnotation }): JSX.Element {
  return (
    <div className="tree-diff tree-annotation-timeless">
      <div className="muted">Timeless jewel: {change.jewel_name}</div>
      {change.display_name !== change.original_name && <div>Becomes: {change.display_name}</div>}
      <div className="muted">{timelessStatsLabel(change.replaced)}</div>
      {change.stats.length === NO_STATS && <div>None</div>}
      {change.stats.map((line, index) => (
        // Stat lines have no ID and can repeat. The list does not change order.
        // oxlint-disable-next-line react/no-array-index-key
        <div key={`${index}:${line}`}>{line}</div>
      ))}
    </div>
  );
}

export { TimelessDetails };
