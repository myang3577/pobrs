import type { NodeDiffPreview, TreeGraphView } from "../backend/types";
import type { JSX } from "react";
import { TreeCanvas } from "./TreeCanvas";

interface TreeTabProps {
  readonly tree: TreeGraphView | undefined;
  readonly allocated: readonly number[];
  readonly hasBuild: boolean;
  readonly onToggleNode: (nodeId: number) => void;
  readonly onPreviewNode?: ((nodeId: number) => Promise<NodeDiffPreview>) | undefined;
}

/** Interactive passive tree. A click on a node allocates or unallocates it. */
function TreeTab({
  tree,
  allocated,
  hasBuild,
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
          onToggleNode={onToggleNode}
          onPreviewNode={onPreviewNode}
        />
      )}
    </section>
  );
}

export { TreeTab };
