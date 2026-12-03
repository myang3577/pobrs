// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable eslint/max-statements */

import type { NodeDiffPreview, TreeGraphView } from "../backend/types";
import { centerOn, fitTransform } from "./tree-geometry";
import { useCallback, useMemo, useRef, useState } from "react";
import { useNodePath, usePathPreview } from "./path/use-tree-path";
import type { JSX } from "react";
import { TreeToolbar } from "./TreeToolbar";
import { TreeTooltip } from "./TreeTooltip";
import type { ViewTransform } from "./tree-geometry";
import { useCanvasSize } from "./use-canvas-size";
import { useTreeDrawing } from "./use-tree-drawing";
import { useTreePointer } from "./use-tree-pointer";
import { useTreeSearch } from "./use-tree-search";

const DEFAULT_BUILD_REVISION = 0;

interface TreeCanvasProps {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly hasBuild: boolean;
  readonly buildRevision?: number | undefined;
  /** Called with the id of a node that the user clicks. */
  readonly onToggleNode: (nodeId: number) => void;
  /** Called with the unallocated nodes of the path to an unallocated node, when it has several. */
  readonly onAllocatePath?: ((nodeIds: readonly number[]) => void) | undefined;
  readonly onPreviewNode?: ((nodeId: number) => Promise<NodeDiffPreview>) | undefined;
  readonly onPreviewPath?: ((nodeIds: readonly number[]) => Promise<NodeDiffPreview>) | undefined;
}

/**
 * Canvas with pan, zoom, search highlight, and hover diff tooltip. A hover on an unallocated node
 * shows the shortest path to the allocated nodes. A click allocates the path, or unallocates an
 * allocated node.
 */
function TreeCanvas({
  tree,
  allocated,
  hasBuild,
  buildRevision = DEFAULT_BUILD_REVISION,
  onToggleNode,
  onAllocatePath,
  onPreviewNode,
  onPreviewPath,
}: TreeCanvasProps): JSX.Element {
  const stageRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const size = useCanvasSize(stageRef);
  const fit = useMemo(() => fitTransform(tree.nodes, size), [tree, size]);
  const [custom, setCustom] = useState<ViewTransform>();
  const view = custom ?? fit;
  const search = useTreeSearch(tree.nodes);
  const { handleNodeClick, pathTo } = useNodePath({
    allocated,
    onAllocatePath,
    onToggleNode,
    tree,
  });
  const pointer = useTreePointer({
    canvasRef,
    fit,
    nodes: tree.nodes,
    onNodeClick: handleNodeClick,
    setView: setCustom,
    view,
  });
  const hoverId = pointer.hover?.node.id;
  const allocatedKey = useMemo(() => allocated.join(","), [allocated]);
  const { path, preview } = usePathPreview({
    hasBuild,
    hoverId,
    onPreviewNode,
    onPreviewPath,
    pathTo,
    revision: `${buildRevision}:${allocatedKey}`,
  });
  useTreeDrawing(canvasRef, {
    allocated,
    currentMatchId: search.currentId,
    hoverId,
    matches: search.matches,
    path,
    size,
    tree,
    view,
  });
  const { handleNext } = search;
  const handleCenterNext = useCallback(() => {
    const target = handleNext();
    if (target !== undefined) {
      setCustom(centerOn(view, target, size));
    }
  }, [handleNext, view, size]);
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
        onClear={search.handleClear}
        onNext={handleCenterNext}
        onReset={handleReset}
      />
      <div ref={stageRef} className="tree-stage">
        <canvas
          ref={canvasRef}
          aria-label="Passive tree"
          className="tree-canvas"
          {...pointer.handlers}
        />
        {pointer.hover !== undefined && (
          <TreeTooltip
            hover={pointer.hover}
            containerSize={size}
            pathLength={path.length}
            preview={preview}
          />
        )}
      </div>
    </div>
  );
}

export { TreeCanvas };
export type { TreeCanvasProps };
