// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, TreeGraphView } from "../backend/types";
import type { Size, ViewTransform } from "./tree-geometry";
import { useEffect, useMemo } from "react";
import type { JewelRadius } from "./draw/jewel-radius";
import type { RefObject } from "react";
import type { SpecCompareOverlay } from "./draw/refund";
import type { TreeAnnotationIndex } from "./draw/annotations";
import { drawTree } from "./draw/tree-draw";

interface TreeDrawing {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly matches: ReadonlySet<number>;
  readonly currentMatchId: number | undefined;
  /** The node that a power report row focused. */
  readonly focusedId?: number | undefined;
  readonly hoverId: number | undefined;
  readonly game: Game;
  readonly jewelRadii: ReadonlyMap<number, JewelRadius>;
  /** The mounted `PoE` 1 cluster jewel child sockets. */
  readonly clusterSockets: ReadonlySet<number>;
  readonly annotations?: TreeAnnotationIndex | undefined;
  /** The unallocated nodes of the previewed path, from the allocated side to the target. */
  readonly path: readonly number[];
  /** Allocated nodes that would be refunded on hovering an allocated node. */
  readonly refund?: readonly number[] | undefined;
  /** Nodes differing between the active spec and a compared spec. */
  readonly specCompare?: SpecCompareOverlay | undefined;
  /** The power heatmap ring color of each candidate node. */
  readonly power?: ReadonlyMap<number, string> | undefined;
  readonly weaponSet1: readonly number[];
  readonly weaponSet2: readonly number[];
  readonly view: ViewTransform;
  readonly size: Size;
}

/** Redraws the canvas when the tree, view, hover, or search result changes. */
function useTreeDrawing(
  canvasRef: RefObject<HTMLCanvasElement | null>,
  drawing: TreeDrawing,
): void {
  const { tree, allocated, matches, currentMatchId, hoverId, game, jewelRadii, path, view, size } =
    drawing;
  const {
    annotations,
    clusterSockets,
    weaponSet1,
    weaponSet2,
    refund,
    power,
    focusedId,
    specCompare,
  } = drawing;
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree]);
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  const pathSet = useMemo(() => new Set(path), [path]);
  const refundSet = useMemo(() => new Set(refund), [refund]);
  const weaponSets = useMemo(
    () => ({ set1: new Set(weaponSet1), set2: new Set(weaponSet2) }),
    [weaponSet1, weaponSet2],
  );
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (canvas === null || ctx === null || ctx === undefined) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    canvas.width = size.width * ratio;
    canvas.height = size.height * ratio;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    drawTree(ctx, {
      allocated: allocatedSet,
      annotations,
      clusterSockets,
      currentMatchId,
      focusedId,
      game,
      graph: tree,
      hoverId,
      jewelRadii,
      matches,
      nodeById,
      path: pathSet,
      pathStart: path[0],
      power,
      refund: refundSet,
      size,
      specCompare,
      view,
      weaponSets,
    });
  }, [
    annotations,
    canvasRef,
    clusterSockets,
    tree,
    nodeById,
    allocatedSet,
    matches,
    currentMatchId,
    focusedId,
    hoverId,
    game,
    jewelRadii,
    path,
    pathSet,
    power,
    refundSet,
    specCompare,
    weaponSets,
    view,
    size,
  ]);
}

export { useTreeDrawing };
export type { TreeDrawing };
