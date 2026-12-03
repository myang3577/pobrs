import type { JSX } from "react";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeGraphView } from "../backend/types";

interface TreeTabProps {
  readonly tree: TreeGraphView | undefined;
  readonly allocated: readonly number[];
}

/** Interactive passive tree viewer. */
function TreeTab({ tree, allocated }: TreeTabProps): JSX.Element {
  return (
    <section aria-label="Tree" className="tab-panel">
      {tree === undefined && (
        <p className="muted">
          Load game data for the active game (Import tab) to view its passive tree.
        </p>
      )}
      {tree !== undefined && (
        <TreeCanvas
          key={`${tree.version}:${tree.nodes.length}`}
          tree={tree}
          allocated={allocated}
        />
      )}
    </section>
  );
}

export { TreeTab };
