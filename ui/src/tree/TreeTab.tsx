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
  allocationCounts,
  masteryEffects,
  hasBuild,
  buildGeneration,
  buildRevision,
  onToggleNode,
  onAllocatePath,
  onSetMasteryEffect,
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
          allocationCounts={allocationCounts}
          masteryEffects={masteryEffects}
          hasBuild={hasBuild}
          buildGeneration={buildGeneration}
          buildRevision={buildRevision}
          onToggleNode={onToggleNode}
          onAllocatePath={onAllocatePath}
          onSetMasteryEffect={onSetMasteryEffect}
          onPreviewNode={onPreviewNode}
          onPreviewPath={onPreviewPath}
        />
      )}
    </section>
  );
}

export { TreeTab };
