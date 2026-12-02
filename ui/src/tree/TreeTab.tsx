import type { JSX } from "react";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./TreeCanvas";
import type { TreeGraphView } from "../backend/types";

interface TreeTabProps extends Omit<TreeCanvasProps, "tree"> {
  readonly tree: TreeGraphView | undefined;
}

/** Interactive passive tree. A click allocates the path to a node, or unallocates a node. */
function TreeTab({
  tree,
  allocated,
  hasBuild,
  buildRevision,
  onToggleNode,
  onAllocatePath,
  onPreviewNode,
  onPreviewPath,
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
          onAllocatePath={onAllocatePath}
          onPreviewNode={onPreviewNode}
          onPreviewPath={onPreviewPath}
        />
      )}
    </section>
  );
}

export { TreeTab };
