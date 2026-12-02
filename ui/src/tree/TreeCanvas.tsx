// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable eslint/max-statements */

import type { NodeDiffPreview, TreeGraphView } from "../backend/types";
import { centerOn, fitTransform } from "./tree-geometry";
import { useCallback, useMemo, useRef, useState } from "react";
import type { JSX } from "react";
import { TreeToolbar } from "./TreeToolbar";
import { TreeTooltip } from "./TreeTooltip";
import type { ViewTransform } from "./tree-geometry";
import { useCanvasSize } from "./use-canvas-size";
import { useNodeDiff } from "./use-node-diff";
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
  readonly onPreviewNode?: ((nodeId: number) => Promise<NodeDiffPreview>) | undefined;
}

/** Canvas with pan, zoom, search highlight, hover diff tooltip, and click to toggle a node. */
function TreeCanvas({
  tree,
  allocated,
  hasBuild,
  buildRevision = DEFAULT_BUILD_REVISION,
  onToggleNode,
  onPreviewNode,
}: TreeCanvasProps): JSX.Element {
  const stageRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const size = useCanvasSize(stageRef);
  const fit = useMemo(() => fitTransform(tree.nodes, size), [tree, size]);
  const [custom, setCustom] = useState<ViewTransform>();
  const view = custom ?? fit;
  const search = useTreeSearch(tree.nodes);
  const pointer = useTreePointer({
    canvasRef,
    fit,
    nodes: tree.nodes,
    onNodeClick: onToggleNode,
    setView: setCustom,
    view,
  });
  const allocatedKey = useMemo(() => allocated.join(","), [allocated]);
  const diffRevision = `${buildRevision}:${allocatedKey}`;
  const preview = useNodeDiff({
    canPreview: hasBuild,
    hoveredNodeId: pointer.hover?.node.id,
    onPreviewNode,
    revision: diffRevision,
  });
  useTreeDrawing(canvasRef, {
    allocated,
    currentMatchId: search.currentId,
    hoverId: pointer.hover?.node.id,
    matches: search.matches,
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
          <TreeTooltip hover={pointer.hover} containerSize={size} preview={preview} />
        )}
      </div>
    </div>
  );
}

export { TreeCanvas };
export type { TreeCanvasProps };
