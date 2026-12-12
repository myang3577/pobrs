// Ring gaps, widths, and the badge angle read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AnointedNode,
  PassiveTreeAnnotations,
  ThresholdAttribute,
  TimelessNodeAnnotation,
} from "../../backend/tree-annotations";
import type { Game, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { NODE_RADIUS, isOffscreen, project } from "../tree-geometry";
import type { Point, Size, ViewTransform } from "../tree-geometry";
import { CLASS_START_COLOR } from "./class-start-path";

/**
 * Amber marks `PoE` 1 anoints and teal marks `PoE` 2 instills. A dashed purple ring with a gold
 * badge marks a node that a timeless jewel changes.
 */
const ANNOTATION_COLORS = {
  anointed: "#ff9f1c",
  classStartPath: CLASS_START_COLOR,
  instilled: "#2ec4b6",
  radiusNode: "rgba(232, 184, 74, 0.9)",
  timeless: "#a55eea",
  timelessBadge: "#f5c542",
} as const;

const HALO_GAP = 5;
const HALO_WIDTH = 2.5;
const HALO_GLOW = 8;
const CLASS_START_GAP = 3;
const TIMELESS_GAP = 9;
const TIMELESS_DASH: readonly number[] = [3, 3];
const BADGE_RADIUS = 3;
const RADIUS_NODE_GAP = 2;
const MIN_DRAW_RADIUS = 1.5;

/** The annotations of the active tree by node ID. */
interface TreeAnnotationIndex {
  readonly anointed: ReadonlyMap<number, AnointedNode>;
  readonly timeless: ReadonlyMap<number, TimelessNodeAnnotation>;
  /** The nodes in the radius of the jewel in each socket, by socket node ID. */
  readonly radiusNodes: ReadonlyMap<number, readonly number[]>;
  /** The nodes between the Split Personality sockets and the class start. */
  readonly classStartNodes: ReadonlySet<number>;
  /** The distance of each allocated socket to the class start, by socket node ID. */
  readonly startDistance: ReadonlyMap<number, number>;
  /** The threshold jewel attributes that each socket supports, by socket node ID. */
  readonly thresholds: ReadonlyMap<number, readonly ThresholdAttribute[]>;
}

const NO_ANNOTATIONS: TreeAnnotationIndex = {
  anointed: new Map(),
  classStartNodes: new Set(),
  radiusNodes: new Map(),
  startDistance: new Map(),
  thresholds: new Map(),
  timeless: new Map(),
};

function indexAnnotations(annotations?: PassiveTreeAnnotations): TreeAnnotationIndex {
  if (annotations === undefined) {
    return NO_ANNOTATIONS;
  }
  return {
    anointed: new Map(annotations.anointed_nodes.map((node) => [node.node_id, node])),
    classStartNodes: new Set(
      annotations.class_start_paths
        .filter((path) => path.scales_jewel)
        .flatMap((path) => path.nodes),
    ),
    radiusNodes: new Map(
      annotations.jewel_radii.map((jewel) => [jewel.socket_id, jewel.affected_nodes]),
    ),
    startDistance: new Map(
      annotations.class_start_paths.map((path) => [path.socket_id, path.distance]),
    ),
    thresholds: new Map(
      annotations.threshold_sockets.map((socket) => [socket.socket_id, socket.attributes]),
    ),
    timeless: new Map(annotations.timeless_nodes.map((node) => [node.node_id, node])),
  };
}

/** The halo color of nodes that items allocate: anointed in `PoE` 1, instilled in `PoE` 2. */
function allocatedByItemColor(game: Game): string {
  if (game === "poe2") {
    return ANNOTATION_COLORS.instilled;
  }
  return ANNOTATION_COLORS.anointed;
}

interface AnnotationDrawState {
  /** Ring radii by node kind, in tree units. `NODE_RADIUS` when absent; larger for sprites. */
  readonly nodeRadii?: Readonly<Record<TreeNodeKind, number>> | undefined;
  readonly game: Game;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly hoverId: number | undefined;
  readonly annotations?: TreeAnnotationIndex | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

interface Halo {
  readonly center: Point;
  readonly radius: number;
}

/** The ring `gap` pixels outside the node. Undefined when the node or ring is off the canvas. */
function haloOf(state: AnnotationDrawState, nodeId: number, gap: number): Halo | undefined {
  const node = state.nodeById.get(nodeId);
  if (node === undefined) {
    return undefined;
  }
  const center = project(state.view, node);
  const radius =
    Math.max(MIN_DRAW_RADIUS, (state.nodeRadii ?? NODE_RADIUS)[node.kind] * state.view.scale) + gap;
  if (isOffscreen(center, radius, state.size)) {
    return undefined;
  }
  return { center, radius };
}

function strokeHalo(ctx: CanvasRenderingContext2D, halo: Halo, color: string): void {
  ctx.strokeStyle = color;
  ctx.beginPath();
  ctx.arc(halo.center.x, halo.center.y, halo.radius, 0, Math.PI * 2);
  ctx.stroke();
}

/** Outlines the nodes in the radius of the hovered jewel socket. */
function drawRadiusNodes(
  ctx: CanvasRenderingContext2D,
  state: AnnotationDrawState,
  index: TreeAnnotationIndex,
): void {
  if (state.hoverId === undefined) {
    return;
  }
  ctx.lineWidth = 1.5;
  for (const id of index.radiusNodes.get(state.hoverId) ?? []) {
    const halo = haloOf(state, id, RADIUS_NODE_GAP);
    if (halo !== undefined) {
      strokeHalo(ctx, halo, ANNOTATION_COLORS.radiusNode);
    }
  }
}

/** A ring around each node between a Split Personality socket and the class start. */
function drawClassStartNodes(
  ctx: CanvasRenderingContext2D,
  state: AnnotationDrawState,
  index: TreeAnnotationIndex,
): void {
  ctx.save();
  ctx.lineWidth = HALO_WIDTH;
  for (const id of index.classStartNodes) {
    const halo = haloOf(state, id, CLASS_START_GAP);
    if (halo !== undefined) {
      strokeHalo(ctx, halo, ANNOTATION_COLORS.classStartPath);
    }
  }
  ctx.restore();
}

/** A glowing halo around each node that an item allocates, allocated or not. */
function drawAllocatedByItem(
  ctx: CanvasRenderingContext2D,
  state: AnnotationDrawState,
  index: TreeAnnotationIndex,
): void {
  const color = allocatedByItemColor(state.game);
  ctx.save();
  ctx.lineWidth = HALO_WIDTH;
  ctx.shadowColor = color;
  ctx.shadowBlur = HALO_GLOW;
  for (const id of index.anointed.keys()) {
    const halo = haloOf(state, id, HALO_GAP);
    if (halo !== undefined) {
      strokeHalo(ctx, halo, color);
    }
  }
  ctx.restore();
}

function drawTimelessMark(ctx: CanvasRenderingContext2D, halo: Halo): void {
  ctx.setLineDash(TIMELESS_DASH);
  strokeHalo(ctx, halo, ANNOTATION_COLORS.timeless);
  ctx.setLineDash([]);
  const offset = halo.radius * Math.SQRT1_2;
  ctx.beginPath();
  ctx.arc(halo.center.x + offset, halo.center.y - offset, BADGE_RADIUS, 0, Math.PI * 2);
  ctx.fillStyle = ANNOTATION_COLORS.timelessBadge;
  ctx.fill();
}

/** A dashed ring and a badge at its upper right on each node that a timeless jewel changes. */
function drawTimeless(
  ctx: CanvasRenderingContext2D,
  state: AnnotationDrawState,
  index: TreeAnnotationIndex,
): void {
  ctx.save();
  ctx.lineWidth = 1.5;
  for (const id of index.timeless.keys()) {
    const halo = haloOf(state, id, TIMELESS_GAP);
    if (halo !== undefined) {
      drawTimelessMark(ctx, halo);
    }
  }
  ctx.restore();
}

/** Outlines the nodes in the radius of the hovered jewel socket, if any. */
function drawHoverAnnotations(ctx: CanvasRenderingContext2D, state: AnnotationDrawState): void {
  const index = state.annotations;
  if (index === undefined || state.hoverId === undefined) {
    return;
  }
  ctx.save();
  drawRadiusNodes(ctx, state, index);
  ctx.restore();
}

/** Draws the item and jewel annotations above the nodes. */
function drawAnnotations(ctx: CanvasRenderingContext2D, state: AnnotationDrawState): void {
  const index = state.annotations;
  if (index === undefined) {
    return;
  }
  drawHoverAnnotations(ctx, state);
  drawClassStartNodes(ctx, state, index);
  drawAllocatedByItem(ctx, state, index);
  drawTimeless(ctx, state, index);
}

export {
  ANNOTATION_COLORS,
  NO_ANNOTATIONS,
  drawAnnotations,
  drawHoverAnnotations,
  indexAnnotations,
};
export { drawClassStartPath } from "./class-start-path";
export type { AnnotationDrawState, TreeAnnotationIndex };
