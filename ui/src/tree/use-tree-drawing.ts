// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest, TreeGraphView } from "../backend/types";
import type { Size, ViewTransform } from "./tree-geometry";
import { useContext, useEffect, useMemo, useSyncExternalStore } from "react";
import type { JewelRadius } from "./draw/jewel-radius";
import type { RefObject } from "react";
import type { SpecCompareOverlay } from "./draw/refund";
import type { TreeAnnotationIndex } from "./draw/annotations";
import { TreeArtContext } from "../assets/tree-sprites/tree-art";
import type { TreeSprites } from "../assets/tree-sprites/sprite-art";
import { drawTree } from "./draw/tree-draw";
import { spriteSheets } from "../assets/sprite-sheets";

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

/**
 * The sprites of the game, and a version that changes when a sheet finishes loading, so the tree
 * redraws with the new art.
 */
function useTreeSprites(
  game: Game,
  manifest: GameAssetManifest | undefined,
  version: string | undefined,
): { readonly sprites: TreeSprites | undefined; readonly sheetVersion: number } {
  const sheetVersion = useSyncExternalStore(spriteSheets.subscribe, spriteSheets.version);
  const sprites = useMemo((): TreeSprites | undefined => {
    if (manifest?.game !== game) {
      return undefined;
    }
    return { game, image: (path) => spriteSheets.get(game, path, version), manifest };
  }, [game, manifest, version]);
  return { sheetVersion, sprites };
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
  const { ascendancyName, assetVersion, className, manifest, socketJewels } =
    useContext(TreeArtContext);
  const { sprites, sheetVersion } = useTreeSprites(game, manifest, assetVersion);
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
      ascendancyName,
      className,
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
      socketJewels,
      specCompare,
      sprites,
      view,
      weaponSets,
    });
  }, [
    annotations,
    ascendancyName,
    canvasRef,
    className,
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
    // A loaded sheet changes the version, so the tree redraws with its art.
    sheetVersion,
    socketJewels,
    sprites,
  ]);
}

export { useTreeDrawing };
export { useTreeHitOptions } from "../assets/tree-sprites/tree-art";
export type { TreeDrawing };
