import type { JSX } from "react";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeGraphView } from "../backend/types";

interface TreeTabProps {
  readonly tree: TreeGraphView | undefined;
  readonly allocated: readonly number[];
  readonly onToggleNode: (nodeId: number) => void;
}

/** Interactive passive tree. A click on a node allocates or unallocates it. */
function TreeTab({ tree, allocated, onToggleNode }: TreeTabProps): JSX.Element {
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
          onToggleNode={onToggleNode}
        />
      )}
    </section>
  );
}

export { TreeTab };
