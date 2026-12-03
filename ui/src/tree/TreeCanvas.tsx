import { useCallback, useMemo, useRef, useState } from "react";
import type { JSX } from "react";
import type { TreeGraphView } from "../backend/types";
import { TreeToolbar } from "./TreeToolbar";
import { TreeTooltip } from "./TreeTooltip";
import type { ViewTransform } from "./tree-geometry";
import { fitTransform } from "./tree-geometry";
import { useCanvasSize } from "./use-canvas-size";
import { useTreeDrawing } from "./use-tree-drawing";
import { useTreePointer } from "./use-tree-pointer";
import { useTreeSearch } from "./use-tree-search";

interface TreeCanvasProps {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  /** Called with the id of a node that the user clicks. */
  readonly onToggleNode: (nodeId: number) => void;
}

/** Canvas with pan, zoom, search highlight, hover tooltip, and click to toggle a node. */
function TreeCanvas({ tree, allocated, onToggleNode }: TreeCanvasProps): JSX.Element {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const size = useCanvasSize(canvasRef);
  const fit = useMemo(() => fitTransform(tree.nodes, size), [tree, size]);
  const [custom, setCustom] = useState<ViewTransform>();
  const view = custom ?? fit;
  const search = useTreeSearch(tree.nodes);
  const pointer = useTreePointer({
    nodes: tree.nodes,
    onNodeClick: onToggleNode,
    setView: setCustom,
    view,
  });
  useTreeDrawing(canvasRef, {
    allocated,
    hoverId: pointer.hover?.node.id,
    matches: search.matches,
    size,
    tree,
    view,
  });
  const handleReset = useCallback(() => {
    setCustom(undefined);
  }, []);
  return (
    <div className="tree-tab">
      <TreeToolbar
        query={search.query}
        nodeCount={tree.nodes.length}
        allocatedCount={allocated.length}
        matchCount={search.matches.size}
        onQuery={search.handleQuery}
        onReset={handleReset}
      />
      <div className="tree-stage">
        <canvas
          ref={canvasRef}
          aria-label="Passive tree"
          className="tree-canvas"
          {...pointer.handlers}
        />
        {pointer.hover !== undefined && <TreeTooltip hover={pointer.hover} />}
      </div>
    </div>
  );
}

export { TreeCanvas };
