// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  Game,
  NodeDiffPreview,
  TreeGraphView,
  TreeNodeView,
} from "../../backend/types";
import { useCallback, useMemo, useState } from "react";
import { MAIN_WEAPON_SET } from "../../backend/ipc";
import { shortestPathToAllocated } from "./tree-path";
import { useNodeDiff } from "../overlay/use-node-diff";

/** Counts only the unallocated nodes in a path, excluding already-allocated promoted nodes. */
function countUnallocatedNodes(path: readonly number[], allocated: ReadonlySet<number>): number {
  return path.filter((id) => !allocated.has(id)).length;
}

/** A path of this length or more needs `allocate_passive_nodes`. A shorter one is a toggle. */
const MIN_MULTI_NODE_PATH = 2;
const NO_PATH: readonly number[] = [];

/** The path to a node. `undefined` when no valid path exists. */
type PathTo = (nodeId: number) => readonly number[] | undefined;

interface NodePathOptions {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly allocMode: AllocMode;
  readonly weaponSet1?: readonly number[] | undefined;
  readonly weaponSet2?: readonly number[] | undefined;
  readonly onToggleNode: (nodeId: number, weaponSet: AllocMode) => unknown;
  readonly onAllocatePath:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => unknown)
    | undefined;
}

interface NodePath {
  readonly allocatedSet: ReadonlySet<number>;
  readonly pathTo: PathTo;
  /** Allocates the path to a node, or unallocates the node. An unreachable node stays as it is. */
  readonly handleNodeClick: (nodeId: number) => unknown;
}

/** The shortest path from the allocated nodes to a node, and the click that follows it. */
function useNodePath(options: NodePathOptions): NodePath {
  const {
    tree,
    allocated,
    allocMode,
    weaponSet1 = NO_PATH,
    weaponSet2 = NO_PATH,
    onToggleNode,
    onAllocatePath,
  } = options;
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  const weaponSets = useMemo(
    () => ({ mode: allocMode, set1: new Set(weaponSet1), set2: new Set(weaponSet2) }),
    [allocMode, weaponSet1, weaponSet2],
  );
  const pathTo = useCallback<PathTo>(
    (nodeId) => shortestPathToAllocated(nodeId, allocatedSet, tree.nodes, tree.edges, weaponSets),
    [allocatedSet, tree, weaponSets],
  );
  const handleNodeClick = useCallback(
    (nodeId: number): unknown => {
      const clicked = pathTo(nodeId);
      if (clicked === undefined) {
        return undefined;
      }
      if (clicked.length >= MIN_MULTI_NODE_PATH && onAllocatePath !== undefined) {
        return onAllocatePath(clicked, allocMode);
      }
      return onToggleNode(nodeId, allocMode);
    },
    [allocMode, onAllocatePath, onToggleNode, pathTo],
  );
  return { allocatedSet, handleNodeClick, pathTo };
}

interface PathPreviewOptions {
  readonly pathTo: PathTo;
  readonly hoverId: number | undefined;
  readonly hoverKind?: TreeNodeView["kind"] | undefined;
  readonly allocMode: AllocMode;
  readonly hasBuild: boolean;
  readonly revision: string;
  readonly onPreviewNode:
    | ((nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onPreviewPath:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => Promise<NodeDiffPreview>)
    | undefined;
}

interface PathPreview {
  /** Unallocated/promoted nodes of the hovered path. Empty for an allocated node. */
  readonly path: readonly number[];
  /** Node IDs that would be refunded when hovering an allocated node. */
  readonly refund: readonly number[];
  /** The stat change of the hovered node, after the debounce. */
  readonly preview: NodeDiffPreview | undefined;
}

/** The path to the hovered node, the refund preview nodes, and the stat diff. */
function usePathPreview(options: PathPreviewOptions): PathPreview {
  const { allocMode, hoverId, hoverKind, onPreviewNode, onPreviewPath, pathTo } = options;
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
      return async () => onPreviewPath(targetPath, allocMode);
    }
    if (onPreviewNode === undefined) {
      return undefined;
    }
    return async () => onPreviewNode(hoverId, allocMode);
  }, [allocMode, hoverId, hoverKind, onPreviewNode, onPreviewPath, targetPath]);
  const preview = useNodeDiff({
    canPreview: options.hasBuild,
    hoveredNodeId: hoverId,
    load,
    revision: options.revision,
  });
  let refund = NO_PATH;
  if (preview !== undefined && !preview.allocated) {
    refund = preview.removed_nodes;
  }
  return { path, preview, refund };
}

/** The allocation mode and its setter. Only `PoE` 2 has weapon sets, so `PoE` 1 stays main. */
function useAllocMode(game: Game): readonly [AllocMode, (mode: AllocMode) => void] {
  const [selected, setSelected] = useState<AllocMode>(MAIN_WEAPON_SET);
  if (game === "poe2") {
    return [selected, setSelected];
  }
  return [MAIN_WEAPON_SET, setSelected];
}

export { countUnallocatedNodes, useAllocMode, useNodePath, usePathPreview };
export { MAIN_WEAPON_SET } from "../../backend/ipc";
export { useMasterySelection } from "../overlay/use-mastery-selection";
export { usePowerWithReport } from "../overlay/use-power-report";
