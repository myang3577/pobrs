// Indexes, zero, one, and geometry or format values read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { NodeDiffPreview, TreeGraphView, TreeNodeView } from "../../backend/types";
import { useCallback, useMemo } from "react";
import { shortestPathToAllocated } from "./tree-path";
import { useNodeDiff } from "../overlay/use-node-diff";

/** A path of this length or more needs `allocate_passive_nodes`. A shorter one is a toggle. */
const MIN_MULTI_NODE_PATH = 2;
const NO_PATH: readonly number[] = [];

/** The path to a node. `undefined` when no valid path exists. */
type PathTo = (nodeId: number) => readonly number[] | undefined;

interface NodePathOptions {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly onToggleNode: (nodeId: number) => unknown;
  readonly onAllocatePath: ((nodeIds: readonly number[]) => unknown) | undefined;
}

interface NodePath {
  readonly pathTo: PathTo;
  /** Allocates the path to a node, or unallocates the node. An unreachable node stays as it is. */
  readonly handleNodeClick: (nodeId: number) => unknown;
}

/** The shortest path from the allocated nodes to a node, and the click that follows it. */
function useNodePath(options: NodePathOptions): NodePath {
  const { tree, allocated, onToggleNode, onAllocatePath } = options;
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  const pathTo = useCallback<PathTo>(
    (nodeId) => shortestPathToAllocated(nodeId, allocatedSet, tree.nodes, tree.edges),
    [allocatedSet, tree],
  );
  const handleNodeClick = useCallback(
    (nodeId: number): unknown => {
      const clicked = pathTo(nodeId);
      if (clicked === undefined) {
        return undefined;
      }
      if (clicked.length >= MIN_MULTI_NODE_PATH && onAllocatePath !== undefined) {
        return onAllocatePath(clicked);
      }
      return onToggleNode(nodeId);
    },
    [onAllocatePath, onToggleNode, pathTo],
  );
  return { handleNodeClick, pathTo };
}

interface PathPreviewOptions {
  readonly pathTo: PathTo;
  readonly hoverId: number | undefined;
  readonly hoverKind?: TreeNodeView["kind"] | undefined;
  readonly hasBuild: boolean;
  readonly revision: string;
  readonly onPreviewNode: ((nodeId: number) => Promise<NodeDiffPreview>) | undefined;
  readonly onPreviewPath: ((nodeIds: readonly number[]) => Promise<NodeDiffPreview>) | undefined;
}

interface PathPreview {
  /** The unallocated nodes of the path to the hovered node. Empty for an allocated node. */
  readonly path: readonly number[];
  /** The stat change of the hovered node, after the debounce. */
  readonly preview: NodeDiffPreview | undefined;
}

/** The path to the hovered node and the stat change of allocating it. */
function usePathPreview(options: PathPreviewOptions): PathPreview {
  const { hoverId, hoverKind, onPreviewNode, onPreviewPath, pathTo } = options;
  const targetPath = useMemo((): readonly number[] | undefined => {
    if (hoverId === undefined) {
      return undefined;
    }
    return pathTo(hoverId);
  }, [hoverId, pathTo]);
  const path = targetPath ?? NO_PATH;
  const load = useMemo((): (() => Promise<NodeDiffPreview>) | undefined => {
    // Skip unreachable nodes and allocated masteries (clicking opens the effect panel).
    if (hoverId === undefined || targetPath === undefined) {
      return undefined;
    }
    if (targetPath.length === NO_PATH.length && hoverKind === "mastery") {
      return undefined;
    }
    if (targetPath.length >= MIN_MULTI_NODE_PATH && onPreviewPath !== undefined) {
      return async () => onPreviewPath(targetPath);
    }
    if (onPreviewNode === undefined) {
      return undefined;
    }
    return async () => onPreviewNode(hoverId);
  }, [hoverId, hoverKind, onPreviewNode, onPreviewPath, targetPath]);
  const preview = useNodeDiff({
    canPreview: options.hasBuild,
    hoveredNodeId: hoverId,
    load,
    revision: options.revision,
  });
  return { path, preview };
}

export { useNodePath, usePathPreview };
export { useMasterySelection } from "../overlay/use-mastery-selection";
