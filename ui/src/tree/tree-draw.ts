// Canvas helpers take the context, the geometry, and the style.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE_RADIUS, project } from "./tree-geometry";
import type { Point, Size, ViewTransform } from "./tree-geometry";
import type { TreeGraphView, TreeNodeKind, TreeNodeView } from "../backend/types";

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

interface DrawState {
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  readonly matches: ReadonlySet<number>;
  readonly currentMatchId?: number | undefined;
  readonly hoverId: number | undefined;
  /** The unallocated nodes of the previewed path. */
  readonly path: ReadonlySet<number>;
  /** The first node of the path. It is next to an allocated node. */
  readonly pathStart: number | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

function addSegment(path: Path2D, from: Point, to: Point): void {
  path.moveTo(from.x, from.y);
  path.lineTo(to.x, to.y);
}

interface EdgePaths {
  readonly lit: Path2D;
  readonly plain: Path2D;
  readonly preview: Path2D;
}

/** The edge that joins the path to the allocated nodes. Other edges of the start do not count. */
function joinsPathStart(state: DrawState, from: number, to: number): boolean {
  const { allocated, pathStart } = state;
  return (
    pathStart !== undefined &&
    ((from === pathStart && allocated.has(to)) || (to === pathStart && allocated.has(from)))
  );
}

function edgeKind(state: DrawState, from: number, to: number, joined: boolean): keyof EdgePaths {
  if (
    (state.path.has(from) && state.path.has(to)) ||
    (!joined && joinsPathStart(state, from, to))
  ) {
    return "preview";
  }
  if (state.allocated.has(from) && state.allocated.has(to)) {
    return "lit";
  }
  return "plain";
}

/** Splits the edges into the ones of the path preview, between allocated nodes, and the rest. */
function collectEdges(state: DrawState): EdgePaths {
  const paths = { lit: new Path2D(), plain: new Path2D(), preview: new Path2D() };
  let joined = false;
  for (const [from, to] of state.graph.edges) {
    const start = state.nodeById.get(from);
    const end = state.nodeById.get(to);
    if (start !== undefined && end !== undefined) {
      const kind = edgeKind(state, from, to, joined);
      joined ||= joinsPathStart(state, from, to);
      addSegment(paths[kind], project(state.view, start), project(state.view, end));
    }
  }
  return paths;
}

function strokePath(
  ctx: CanvasRenderingContext2D,
  path: Path2D,
  color: string,
  width: number,
): void {
  ctx.lineWidth = width;
  ctx.strokeStyle = color;
  ctx.stroke(path);
}

function ring(ctx: CanvasRenderingContext2D, center: Point, radius: number, color: string): void {
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
  ctx.strokeStyle = color;
  ctx.lineWidth = 2;
  ctx.stroke();
}

function isOffscreen(center: Point, radius: number, size: Size): boolean {
  return (
    center.x < -radius ||
    center.y < -radius ||
    center.x > size.width + radius ||
    center.y > size.height + radius
  );
}

function fillNode(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: number,
  color: string,
): void {
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
  ctx.fillStyle = color;
  ctx.fill();
}

function paintNode(
  ctx: CanvasRenderingContext2D,
  state: DrawState,
  node: TreeNodeView,
  disc: { center: Point; radius: number },
): void {
  const { center, radius } = disc;
  if (state.path.has(node.id)) {
    fillNode(ctx, center, radius * ALLOCATED_GROWTH, COLORS.path);
    ring(ctx, center, radius + 3, COLORS.path);
  } else if (state.allocated.has(node.id)) {
    fillNode(ctx, center, radius * ALLOCATED_GROWTH, COLORS.allocatedNode);
  } else {
    fillNode(ctx, center, radius, KIND_COLORS[node.kind]);
  }
  if (state.hoverId === node.id) {
    ring(ctx, center, radius + 3, COLORS.hover);
  }
}

/** The ring of a search match, at a minimum size and with a glow. */
function drawMatchRing(ctx: CanvasRenderingContext2D, state: DrawState, node: TreeNodeView): void {
  const center = project(state.view, node);
  const radius = Math.max(
    MIN_MATCH_RING_RADIUS,
    NODE_RADIUS[node.kind] * state.view.scale + MATCH_RING_GAP,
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
    if (node !== undefined) {
      drawMatchRing(ctx, state, node);
    }
  }
  ctx.restore();
}

function drawNode(ctx: CanvasRenderingContext2D, state: DrawState, node: TreeNodeView): void {
  const center = project(state.view, node);
  const radius = Math.max(MIN_DRAW_RADIUS, NODE_RADIUS[node.kind] * state.view.scale);
  if (isOffscreen(center, radius, state.size)) {
    return;
  }
  paintNode(ctx, state, node, { center, radius });
}

/** Draws the tree. The context origin is the top-left corner of the canvas, in CSS pixels. */
function drawTree(ctx: CanvasRenderingContext2D, state: DrawState): void {
  ctx.fillStyle = COLORS.background;
  ctx.fillRect(0, 0, state.size.width, state.size.height);
  const edges = collectEdges(state);
  strokePath(ctx, edges.plain, COLORS.edge, 1);
  strokePath(ctx, edges.lit, COLORS.allocatedEdge, 2.5);
  strokePath(ctx, edges.preview, COLORS.path, 3);
  for (const node of state.graph.nodes) {
    drawNode(ctx, state, node);
  }
  drawMatches(ctx, state);
}

export { COLORS, drawTree };
