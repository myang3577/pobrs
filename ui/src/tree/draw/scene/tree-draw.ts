// Canvas helpers take context/geometry/style, magic numbers, and mutable canvas types.
/* oxlint-disable eslint/max-params, eslint/no-magic-numbers */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { FRAME_COLORS, paintNodeFrame } from "../node-frames";
import { NODE_RADIUS, isOffscreen, project } from "../../tree-geometry";
import { NO_ANNOTATIONS, drawAnnotations, drawClassStartPath } from "../annotations";
import { NO_WEAPON_SETS, weaponSetOf, weaponSetStyle } from "../weapon-sets";
import type { TreeNodeKind, TreeNodeView } from "../../../backend/types";
import { activeAscendancies, ascendancyLabels, drawAscendancyLabels } from "../ascendancy-labels";
import {
  beginTreeFrame,
  drawJewelLayer,
  drawSpriteNodeOf,
} from "../../../assets/tree-sprites/sprite-pass";
import { drawPowerFocus, drawPowerRings } from "../node-power";
import { drawRefundNodes, drawSpecCompare } from "../refund";
import type { AnnotationDrawState } from "../annotations";
import type { NodeStyle } from "../node-frames";
import type { Point } from "../../tree-geometry";
import type { SpecCompareOverlay } from "../refund";
import type { SpritePassState } from "../../../assets/tree-sprites/sprite-pass";

import { drawTreeEdges } from "../../../assets/tree-sprites/connectors/connector-pass";

const COLORS = {
  allocatedEdge: "#e8b84a",
  allocatedNode: "#ffd870",
  background: "#101216",
  edge: "#3a3f4b",
  hover: "#ffffff",
  match: "#ffb000",
  matchCurrent: "#ff5a36",
  path: "#4fd8eb",
} as const;

const KIND_COLORS: Readonly<Record<TreeNodeKind, string>> = {
  keystone: "#d9534f",
  mastery: "#9b6bd1",
  normal: "#7a8190",
  notable: "#4a90d9",
  socket: "#4cae6a",
  start: "#c8cdd6",
};

const MIN_DRAW_RADIUS = 1.5;
const ALLOCATED_GROWTH = 1.2;
/** Smallest radius of a search ring, so matches stay visible when the tree is zoomed out. */
const MIN_MATCH_RING_RADIUS = 7;
const MATCH_RING_GAP = 4;
const MATCH_GLOW = 10;

interface DrawState extends AnnotationDrawState, SpritePassState {
  readonly matches: ReadonlySet<number>;
  readonly currentMatchId?: number | undefined;
  /** The first node of the path. It is next to an allocated node. */
  readonly pathStart: number | undefined;
  /** Allocated nodes that will be refunded if the hovered node is unallocated. */
  readonly refund?: ReadonlySet<number> | undefined;
  /** Nodes differing between the active spec and a compared spec. */
  readonly specCompare?: SpecCompareOverlay | undefined;
  /** The power heatmap ring color of each candidate node. */
  readonly power?: ReadonlyMap<number, string> | undefined;
  /** The node that a power report row focused. */
  readonly focusedId?: number | undefined;
}

function ring(ctx: CanvasRenderingContext2D, center: Point, radius: number, color: string): void {
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
  ctx.strokeStyle = color;
  ctx.lineWidth = 2;
  ctx.stroke();
}

function nodeStyle(state: DrawState, node: TreeNodeView): NodeStyle {
  const gap = COLORS.background;
  if (state.path.has(node.id)) {
    return { fill: COLORS.path, frame: COLORS.path, gap };
  }
  const set = weaponSetOf(state.weaponSets ?? NO_WEAPON_SETS, node.id);
  if (set !== undefined && state.allocated.has(node.id)) {
    return weaponSetStyle(set, gap);
  }
  if (state.allocated.has(node.id)) {
    return { fill: COLORS.allocatedNode, frame: COLORS.allocatedEdge, gap };
  }
  return { fill: KIND_COLORS[node.kind], frame: FRAME_COLORS[node.kind], gap };
}

function paintNode(
  ctx: CanvasRenderingContext2D,
  state: DrawState,
  node: TreeNodeView,
  disc: { center: Point; radius: number },
): void {
  const { center, radius } = disc;
  let drawn = radius;
  if (state.path.has(node.id) || state.allocated.has(node.id)) {
    drawn *= ALLOCATED_GROWTH;
  }
  paintNodeFrame(ctx, node.kind, { center, radius: drawn }, nodeStyle(state, node));
  if (state.path.has(node.id)) {
    ring(ctx, center, radius + 3, COLORS.path);
  }
  if (state.hoverId === node.id) {
    ring(ctx, center, radius + 3, COLORS.hover);
  }
}

function drawMatchRing(ctx: CanvasRenderingContext2D, state: DrawState, node: TreeNodeView): void {
  const center = project(state.view, node);
  const radius = Math.max(
    MIN_MATCH_RING_RADIUS,
    (state.nodeRadii ?? NODE_RADIUS)[node.kind] * state.view.scale + MATCH_RING_GAP,
  );
  if (isOffscreen(center, radius, state.size)) {
    return;
  }
  ctx.shadowColor = COLORS.match;
  ring(ctx, center, radius, COLORS.match);
  if (node.id === state.currentMatchId) {
    ring(ctx, center, radius + MATCH_RING_GAP, COLORS.matchCurrent);
  }
}

/** Rings of the search matches. They draw above all nodes. */
function drawMatches(ctx: CanvasRenderingContext2D, state: DrawState): void {
  ctx.save();
  ctx.shadowBlur = MATCH_GLOW;
  for (const id of state.matches) {
    const node = state.nodeById.get(id);
    if (node !== undefined && state.locked?.has(id) !== true) {
      drawMatchRing(ctx, state, node);
    }
  }
  ctx.restore();
}

function drawNode(ctx: CanvasRenderingContext2D, state: DrawState, node: TreeNodeView): void {
  if (drawSpriteNodeOf(ctx, state, node, COLORS)) {
    return;
  }
  const center = project(state.view, node);
  const radius = Math.max(MIN_DRAW_RADIUS, NODE_RADIUS[node.kind] * state.view.scale);
  if (!isOffscreen(center, radius, state.size)) {
    paintNode(ctx, state, node, { center, radius });
  }
}

/** Draws the edges, the class start path, and the ascendancy labels under the nodes. */
function drawBackdrop(ctx: CanvasRenderingContext2D, state: DrawState): void {
  drawTreeEdges(ctx, state, COLORS);
  drawClassStartPath(ctx, state, (state.annotations ?? NO_ANNOTATIONS).classStartNodes);
  const active = activeAscendancies(state.allocated, state.nodeById);
  drawAscendancyLabels(ctx, ascendancyLabels(state.graph.nodes, active), state.view, state.size);
}

/** The marks of the build: the annotations, the power rings, and the spec comparison. */
function drawBuildMarks(ctx: CanvasRenderingContext2D, state: DrawState): void {
  drawAnnotations(ctx, state);
  drawPowerRings(ctx, state);
  drawSpecCompare(ctx, state);
}

function drawNodes(ctx: CanvasRenderingContext2D, state: DrawState): void {
  for (const node of state.graph.nodes) {
    if (state.locked?.has(node.id) !== true) {
      drawNode(ctx, state, node);
    }
  }
}

/** Draws the tree without the jewel rings and the marks of refund, search, and focus. */
function drawTreeBody(ctx: CanvasRenderingContext2D, drawn: DrawState): DrawState {
  const state = beginTreeFrame(ctx, drawn, COLORS.background);
  drawBackdrop(ctx, state);
  drawNodes(ctx, state);
  drawBuildMarks(ctx, state);
  return state;
}

/** Draws the tree. The context origin is the top-left corner of the canvas, in CSS pixels. */
function drawTree(ctx: CanvasRenderingContext2D, drawn: DrawState): void {
  const state = drawTreeBody(ctx, drawn);
  drawJewelLayer(ctx, state);
  drawRefundNodes(ctx, state);
  drawMatches(ctx, state);
  drawPowerFocus(ctx, state);
}

export { COLORS, drawMatches, drawNode, drawTree, drawTreeBody };
export type { DrawState };
