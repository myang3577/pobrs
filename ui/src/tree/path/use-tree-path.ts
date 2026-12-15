// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  Game,
  IpcClient,
  NodeDiffPreview,
  TreeGraphView,
  TreeNodeView,
} from "../../backend/types";
import { useCallback, useMemo, useState } from "react";
import type { GlobalNodeBlock } from "./global-nodes";
import { MAIN_WEAPON_SET } from "../../backend/ipc";
import type { PreviewAlone } from "./use-alone-preview";
import { adjacencyOf } from "./path-graph";
import { globalNodeBlock } from "./global-nodes";
import { isVariantPreview } from "../choices/variants/variant-visibility";
import { shortestPathToAllocated } from "./tree-path";
import { useAlonePreview } from "./use-alone-preview";
import { useNodeDiff } from "../overlay/use-node-diff";
import { usePowerWithReport } from "../overlay/power/use-power-report";

/** Counts only the unallocated nodes in a path, excluding already-allocated promoted nodes. */
function countUnallocatedNodes(path: readonly number[], allocated: ReadonlySet<number>): number {
  return path.filter((id) => !allocated.has(id)).length;
}

/** A path of this length or more needs `allocate_passive_nodes`. A shorter one is a toggle. */
const MIN_MULTI_NODE_PATH = 2;
const NONE = 0;
const NO_PATH: readonly number[] = [];

/** The path to a node. `undefined` when no valid path exists. */
type PathTo = (nodeId: number) => readonly number[] | undefined;

/** The path to a node in an allocation mode. `undefined` when no valid path exists. */
type PathIn = (nodeId: number, mode: AllocMode) => readonly number[] | undefined;

const EMPTY_WEAPON_SET_NODES: readonly [readonly number[], readonly number[], readonly number[]] = [
  [],
  [],
  [],
];
const SET1_INDEX = 0;
const SET2_INDEX = 1;
const SET3_INDEX = 2;

interface NodePathOptions {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly allocMode: AllocMode;
  readonly weaponSetNodes?:
    | readonly [readonly number[], readonly number[], readonly number[]]
    | undefined;
  readonly onToggleNode: (nodeId: number, weaponSet: AllocMode) => unknown;
  readonly onAllocatePath:
    | ((nodeIds: readonly number[], weaponSet: AllocMode) => unknown)
    | undefined;
}

interface NodePath {
  readonly allocatedSet: ReadonlySet<number>;
  /** The path to a node in the selected allocation mode. */
  readonly pathTo: PathTo;
  readonly pathIn: PathIn;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  /** Why a click on a global node in an allocation mode does nothing. `undefined` when it can. */
  readonly globalBlock: (nodeId: number, mode: AllocMode) => GlobalNodeBlock | undefined;
  /**
   * Allocates the path to a node in an allocation mode, or unallocates the node. An unreachable
   * node stays as it is.
   */
  readonly handleNodeClick: (nodeId: number, mode: AllocMode) => unknown;
}

/** The shortest path from the allocated nodes to a node, and the click that follows it. */
function useNodePath(options: NodePathOptions): NodePath {
  const {
    tree,
    allocated,
    allocMode,
    weaponSetNodes = EMPTY_WEAPON_SET_NODES,
    onToggleNode,
    onAllocatePath,
  } = options;
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  const sets = useMemo(
    () => ({
      set1: new Set(weaponSetNodes[SET1_INDEX]),
      set2: new Set(weaponSetNodes[SET2_INDEX]),
      set3: new Set(weaponSetNodes[SET3_INDEX]),
    }),
    [weaponSetNodes],
  );
  // No path crosses the edges of a variant preview, which a build cannot allocate.
  const edges = useMemo(() => {
    const previews = new Set(tree.nodes.filter(isVariantPreview).map((node) => node.id));
    if (previews.size === NONE) {
      return tree.edges;
    }
    return tree.edges.filter(([from, to]) => !previews.has(from) && !previews.has(to));
  }, [tree]);
  const pathIn = useCallback<PathIn>(
    (nodeId, mode) =>
      shortestPathToAllocated(nodeId, allocatedSet, tree.nodes, edges, { ...sets, mode }),
    [allocatedSet, edges, sets, tree],
  );
  const pathTo = useCallback<PathTo>((nodeId) => pathIn(nodeId, allocMode), [allocMode, pathIn]);
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree]);
  const globalBlock = useCallback(
    (nodeId: number, mode: AllocMode): GlobalNodeBlock | undefined => {
      const node = nodeById.get(nodeId);
      if (node === undefined) {
        return undefined;
      }
      return globalNodeBlock(node, {
        allocated: allocatedSet,
        mode,
        neighbors: adjacencyOf(edges).get(nodeId) ?? [],
        path: pathIn(nodeId, mode),
        sets,
      });
    },
    [allocatedSet, edges, nodeById, pathIn, sets],
  );
  const handleNodeClick = useCallback(
    (nodeId: number, mode: AllocMode): unknown => {
      const clicked = pathIn(nodeId, mode);
      if (clicked === undefined || globalBlock(nodeId, mode) !== undefined) {
        return undefined;
      }
      if (clicked.length >= MIN_MULTI_NODE_PATH && onAllocatePath !== undefined) {
        return onAllocatePath(clicked, mode);
      }
      return onToggleNode(nodeId, mode);
    },
    [globalBlock, onAllocatePath, onToggleNode, pathIn],
  );
  return { allocatedSet, globalBlock, handleNodeClick, nodeById, pathIn, pathTo };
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
  readonly previewNodeAlone: PreviewAlone | undefined;
}

interface PathPreview {
  /** Unallocated/promoted nodes of the hovered path. Empty for an allocated node. */
  readonly path: readonly number[];
  /** Node IDs that would be refunded when hovering an allocated node. */
  readonly refund: readonly number[];
  /** The stat change of the hovered node, after the debounce. */
  readonly preview: NodeDiffPreview | undefined;
  /** The stat change of the hovered node alone, without its path or dependent nodes. */
  readonly alone: NodeDiffPreview | undefined;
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
  const alone = useAlonePreview({ ...options, hoverKind, targetPath });
  return { alone, path, preview, refund };
}

/** The allocation mode and its setter. Only `PoE` 2 has weapon sets, so `PoE` 1 stays main. */
function useAllocMode(
  game: Game,
  weaponSetCount: number,
): readonly [AllocMode, (mode: AllocMode) => void] {
  const [selected, setSelected] = useState<AllocMode>(MAIN_WEAPON_SET);
  if (game !== "poe2") {
    return [MAIN_WEAPON_SET, setSelected];
  }
  if (selected > weaponSetCount) {
    return [MAIN_WEAPON_SET, setSelected];
  }
  return [selected, setSelected];
}

interface TreePreviewAndPowerOptions extends Omit<PathPreviewOptions, "revision"> {
  /** The path to the hovered node: the Shift trace when it ends there, else `pathTo`. */
  readonly pathToHover: PathTo;
  readonly allocated: readonly number[];
  readonly allocatedSet: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  readonly buildRevision: number;
  readonly computeNodePower: IpcClient["computeNodePower"] | undefined;
  readonly game: Game;
  readonly onCenter: (node: { readonly x: number; readonly y: number }) => void;
  readonly tree: TreeGraphView;
}

/** Coordinates hover path preview and power heatmap calculations for the passive tree canvas. */
function useTreePreviewAndPower(options: TreePreviewAndPowerOptions): {
  readonly path: readonly number[];
  readonly pathLength: number;
  readonly power: ReturnType<typeof usePowerWithReport>["power"];
  readonly preview: NodeDiffPreview | undefined;
  readonly alone: NodeDiffPreview | undefined;
  readonly refund: readonly number[];
  readonly report: ReturnType<typeof usePowerWithReport>["report"];
} {
  const { allocMode, allocated, allocatedSet, buildGeneration, buildRevision, hasBuild, tree } =
    options;
  const allocatedKey = useMemo(() => allocated.join(","), [allocated]);
  const revision = `${buildRevision}:${allocatedKey}:${allocMode}`;
  const { power, report } = usePowerWithReport(
    {
      allocMode,
      compute: options.computeNodePower,
      enabled: hasBuild,
      game: options.game,
      revision,
    },
    {
      allocated: allocatedSet,
      buildGeneration,
      onCenter: options.onCenter,
      pathTo: options.pathTo,
      tree,
    },
  );
  const { alone, path, preview, refund } = usePathPreview({
    allocMode,
    hasBuild,
    hoverId: options.hoverId,
    hoverKind: options.hoverKind,
    onPreviewNode: options.onPreviewNode,
    onPreviewPath: options.onPreviewPath,
    pathTo: options.pathToHover,
    previewNodeAlone: options.previewNodeAlone,
    revision,
  });
  return {
    alone,
    path,
    pathLength: countUnallocatedNodes(path, allocatedSet),
    power,
    preview,
    refund,
    report,
  };
}

export { countUnallocatedNodes, useAllocMode, useNodePath, useTreePreviewAndPower };
export type { NodePath };
export { MAIN_WEAPON_SET } from "../../backend/ipc";
export { useSocketPopover } from "../overlay/tools/use-socket-popover";
export { acceptsTraceClick, traceEndsAt, useTraceRef, useTracedHover } from "./use-trace-path";
export { usePowerReportToast } from "../toolbar/use-power-report-toast";
export { useNodeWarnings } from "./use-node-warnings";
