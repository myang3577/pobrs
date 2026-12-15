// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, TreeGraphView } from "../backend/types";
import type { Size, ViewTransform } from "./tree-geometry";
import { TreeArtContext, useTreeSprites } from "../assets/tree-sprites/tree-art";
import { resizeBackingStore, useTreeFrameDrawer } from "./draw/scene/canvas-layers";
import { ringClock, useRingTurns } from "./draw/scene/ring-animation";
import { useCallback, useContext, useEffect, useMemo, useRef } from "react";
import type { DrawState } from "./draw/scene/canvas-layers";
import type { RefObject } from "react";
import type { SocketRadius } from "./draw/radius/jewel-radius";
import type { SpecCompareOverlay } from "./draw/refund";
import type { TreeAnnotationIndex } from "./draw/annotations";
import { useLockedDrawState } from "./path/locked-nodes";

interface TreeDrawing {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly matches: ReadonlySet<number>;
  readonly currentMatchId: number | undefined;
  /** The node that a power report row focused. */
  readonly focusedId?: number | undefined;
  readonly hoverId: number | undefined;
  readonly game: Game;
  readonly jewelRadii: ReadonlyMap<number, SocketRadius>;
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
  /** The user traces a path with Shift. Upstream then marks no node that the hover unlocks. */
  readonly tracing?: boolean | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

type TreeFrame = Parameters<ReturnType<typeof useTreeFrameDrawer>>[1];

/** The last frame that the canvas drew, which the ring animation draws again. */
interface LastFrame {
  readonly ctx: CanvasRenderingContext2D;
  readonly frame: TreeFrame;
}

/** The frame at the current time of the rings. Its base layer stays. */
function withRingClock(frame: TreeFrame): TreeFrame {
  return { ...frame, state: { ...frame.state, ringClock: ringClock() } };
}

/** The draw state without hover, path, refund, search, and focus. A new state redraws the base. */
type BaseDrawState = Omit<
  DrawState,
  | "currentMatchId"
  | "focusedId"
  | "hoverId"
  | "matches"
  | "path"
  | "pathStart"
  | "refund"
  | "ringClock"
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
  const { locked, unseenPathHover, unseenPathTint } = useLockedDrawState(tree.nodes, allocatedSet, {
    hoverId: drawing.hoverId,
    path: drawing.path,
    tracing: drawing.tracing === true,
  });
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
      locked,
      nodeById,
      power,
      // A loaded sheet changes the version, so the tree redraws with its art.
      sheetVersion,
      size,
      socketJewels,
      specCompare,
      sprites,
      unseenPathHover,
      unseenPathTint,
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
      locked,
      nodeById,
      power,
      sheetVersion,
      size,
      socketJewels,
      specCompare,
      sprites,
      unseenPathHover,
      unseenPathTint,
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
  const lastFrame = useRef<LastFrame | undefined>(undefined);
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (canvas === null || ctx === null || ctx === undefined) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    resizeBackingStore(canvas, base.size, ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    const frame = {
      base,
      ratio,
      state: {
        ...base,
        currentMatchId,
        focusedId,
        hoverId,
        matches,
        path: pathSet,
        pathStart: path[0],
        refund: refundSet,
        ringClock: ringClock(),
      },
    };
    lastFrame.current = { ctx, frame };
    drawFrame(ctx, frame);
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
  const turnRings = useCallback(() => {
    const last = lastFrame.current;
    if (last !== undefined) {
      drawFrame(last.ctx, withRingClock(last.frame));
    }
  }, [drawFrame]);
  useRingTurns(base, turnRings);
}

export { useTreeDrawing };
export { useTreeHitOptions } from "../assets/tree-sprites/tree-art";
export type { TreeDrawing };
