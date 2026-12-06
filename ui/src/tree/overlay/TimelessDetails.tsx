import type { JSX } from "react";
import type { TimelessNodeAnnotation } from "../../backend/tree-annotations";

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
      {change.stats.map((line) => (
        <div key={line}>{line}</div>
      ))}
    </div>
  );
}

export { TimelessDetails };
