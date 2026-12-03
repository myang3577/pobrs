import type { JSX } from "react";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./TreeCanvas";
import type { TreeGraphView } from "../backend/types";

interface TreeTabProps extends Omit<TreeCanvasProps, "tree"> {
  readonly tree: TreeGraphView | undefined;
}

/** Interactive passive tree. A click on a node allocates or unallocates it. */
function TreeTab({
  tree,
  allocated,
  hasBuild,
  buildRevision,
  onToggleNode,
  onPreviewNode,
}: TreeTabProps): JSX.Element {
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
          hasBuild={hasBuild}
          buildRevision={buildRevision}
          onToggleNode={onToggleNode}
          onPreviewNode={onPreviewNode}
        />
      )}
    </section>
  );
}

export { TreeTab };
