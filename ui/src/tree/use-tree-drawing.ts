// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest, TreeGraphView } from "../backend/types";
import type { Size, ViewTransform } from "./tree-geometry";
import { resizeBackingStore, useTreeFrameDrawer } from "./draw/scene/canvas-layers";
import { useContext, useEffect, useMemo, useSyncExternalStore } from "react";
import type { DrawState } from "./draw/scene/canvas-layers";
import type { JewelRadius } from "./draw/jewel-radius";
import type { RefObject } from "react";
import type { SpecCompareOverlay } from "./draw/refund";
import type { TreeAnnotationIndex } from "./draw/annotations";
import { TreeArtContext } from "../assets/tree-sprites/tree-art";
import type { TreeSprites } from "../assets/tree-sprites/sprite-art";
import { spriteSheets } from "../assets/sprite-sheets";
import { treeSpritesFor } from "../assets/tree-sprites/sprite-art";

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
  readonly weaponSetNodes: readonly [readonly number[], readonly number[], readonly number[]];
  readonly view: ViewTransform;
  readonly size: Size;
}

/**
 * The sprites of the game and of the version of the tree, and a version that changes when a sheet
 * finishes loading, so the tree redraws with the new art. A tree version without exported art
 * draws plain shapes.
 */
function useTreeSprites(
  game: Game,
  treeVersion: string,
  art: {
    readonly manifest: GameAssetManifest | undefined;
    readonly assetVersion: string | undefined;
  },
): { readonly sprites: TreeSprites | undefined; readonly sheetVersion: number } {
  const sheetVersion = useSyncExternalStore(spriteSheets.subscribe, spriteSheets.version);
  const { assetVersion, manifest } = art;
  const sprites = useMemo(
    (): TreeSprites | undefined =>
      treeSpritesFor(game, manifest, treeVersion, (path) =>
        spriteSheets.get(game, path, assetVersion),
      ),
    [assetVersion, game, manifest, treeVersion],
  );
  return { sheetVersion, sprites };
}

/** The draw state without hover, path, refund, search, and focus. A new state redraws the base. */
type BaseDrawState = Omit<
  DrawState,
  "currentMatchId" | "focusedId" | "hoverId" | "matches" | "path" | "pathStart" | "refund"
>;

/** The base draw state. Its identity changes only when the base layer must draw again. */
function useBaseDrawState(drawing: TreeDrawing): BaseDrawState {
  const { tree, allocated, game, jewelRadii, view, size, weaponSetNodes } = drawing;
  const { annotations, clusterSockets, power, specCompare } = drawing;
  const treeArt = useContext(TreeArtContext);
  const { ascendancyName, className, socketJewels } = treeArt;
  const { sprites, sheetVersion } = useTreeSprites(game, tree.version, treeArt);
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree]);
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  const weaponSets = useMemo(
    () => ({
      set1: new Set(weaponSetNodes[0]),
      set2: new Set(weaponSetNodes[1]),
      set3: new Set(weaponSetNodes[2]),
    }),
    [weaponSetNodes],
  );
  return useMemo(
    () => ({
      allocated: allocatedSet,
      annotations,
      ascendancyName,
      className,
      clusterSockets,
      game,
      graph: tree,
      jewelRadii,
      nodeById,
      power,
      // A loaded sheet changes the version, so the tree redraws with its art.
      sheetVersion,
      size,
      socketJewels,
      specCompare,
      sprites,
      view,
      weaponSets,
    }),
    [
      allocatedSet,
      annotations,
      ascendancyName,
      className,
      clusterSockets,
      game,
      tree,
      jewelRadii,
      nodeById,
      power,
      sheetVersion,
      size,
      socketJewels,
      specCompare,
      sprites,
      view,
      weaponSets,
    ],
  );
}

/**
 * Redraws the canvas when the tree, view, hover, or search result changes. The tree without the
 * hover, path, refund, search, and focus marks is cached on an offscreen layer, so a hover only
 * copies the layer and draws the marks.
 */
function useTreeDrawing(
  canvasRef: RefObject<HTMLCanvasElement | null>,
  drawing: TreeDrawing,
): void {
  const { matches, currentMatchId, focusedId, hoverId, path, refund } = drawing;
  const base = useBaseDrawState(drawing);
  const drawFrame = useTreeFrameDrawer();
  const pathSet = useMemo(() => new Set(path), [path]);
  const refundSet = useMemo(() => new Set(refund), [refund]);
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (canvas === null || ctx === null || ctx === undefined) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    resizeBackingStore(canvas, base.size, ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    const state = {
      ...base,
      currentMatchId,
      focusedId,
      hoverId,
      matches,
      path: pathSet,
      pathStart: path[0],
      refund: refundSet,
    };
    drawFrame(ctx, { base, ratio, state });
  }, [
    base,
    canvasRef,
    currentMatchId,
    focusedId,
    drawFrame,
    hoverId,
    matches,
    path,
    pathSet,
    refundSet,
  ]);
}

export { useTreeDrawing };
export { useTreeHitOptions } from "../assets/tree-sprites/tree-art";
export type { TreeDrawing };
