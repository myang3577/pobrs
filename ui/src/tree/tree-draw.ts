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
  match: "#4ad8e8",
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

interface DrawState {
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  readonly matches: ReadonlySet<number>;
  readonly hoverId: number | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

function addSegment(path: Path2D, from: Point, to: Point): void {
  path.moveTo(from.x, from.y);
  path.lineTo(to.x, to.y);
}

function pickPath(paths: { lit: Path2D; plain: Path2D }, lit: boolean): Path2D {
  if (lit) {
    return paths.lit;
  }
  return paths.plain;
}

/** Splits the edges into the ones between allocated nodes and the rest. */
function collectEdges(state: DrawState): { lit: Path2D; plain: Path2D } {
  const paths = { lit: new Path2D(), plain: new Path2D() };
  for (const [from, to] of state.graph.edges) {
    const start = state.nodeById.get(from);
    const end = state.nodeById.get(to);
    if (start !== undefined && end !== undefined) {
      const bothAllocated = state.allocated.has(from) && state.allocated.has(to);
      const path = pickPath(paths, bothAllocated);
      addSegment(path, project(state.view, start), project(state.view, end));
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
  if (state.allocated.has(node.id)) {
    fillNode(ctx, center, radius * ALLOCATED_GROWTH, COLORS.allocatedNode);
  } else {
    fillNode(ctx, center, radius, KIND_COLORS[node.kind]);
  }
  if (state.matches.has(node.id)) {
    ring(ctx, center, radius + 4, COLORS.match);
  }
  if (state.hoverId === node.id) {
    ring(ctx, center, radius + 3, COLORS.hover);
  }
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
  for (const node of state.graph.nodes) {
    drawNode(ctx, state, node);
  }
}

export { drawTree };
