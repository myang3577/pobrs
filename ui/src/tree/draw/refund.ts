// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE_RADIUS, isOffscreen, project } from "../tree-geometry";
import type { Size, ViewTransform } from "../tree-geometry";
import type { TreeGraphView, TreeNodeView } from "../../backend/types";

const REFUND_COLOR = "#ff4d4f";
const REFUND_EDGE_WIDTH = 3;
const REFUND_RING_GAP = 4;
const REFUND_RING_WIDTH = 2.5;
const MIN_DRAW_RADIUS = 1.5;

interface RefundDrawState {
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  readonly refund?: ReadonlySet<number> | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

function addRefundEdge(
  path: Path2D,
  state: RefundDrawState,
  edge: readonly [number, number],
): boolean {
  const fromNode = state.nodeById.get(edge[0]);
  const toNode = state.nodeById.get(edge[1]);
  if (fromNode !== undefined && toNode !== undefined) {
    const start = project(state.view, fromNode);
    const finish = project(state.view, toNode);
    path.moveTo(start.x, start.y);
    path.lineTo(finish.x, finish.y);
    return true;
  }
  return false;
}

function collectRefundEdges(
  state: RefundDrawState,
  refund: ReadonlySet<number>,
): Path2D | undefined {
  const path = new Path2D();
  let hasEdge = false;
  for (const edge of state.graph.edges) {
    const [from, to] = edge;
    const relevant =
      (refund.has(from) || refund.has(to)) && state.allocated.has(from) && state.allocated.has(to);
    if (relevant && addRefundEdge(path, state, edge)) {
      hasEdge = true;
    }
  }
  if (!hasEdge) {
    return undefined;
  }
  return path;
}

function drawRefundEdges(
  ctx: CanvasRenderingContext2D,
  state: RefundDrawState,
  refund: ReadonlySet<number>,
): void {
  const path = collectRefundEdges(state, refund);
  if (path === undefined) {
    return;
  }
  ctx.save();
  ctx.strokeStyle = REFUND_COLOR;
  ctx.lineWidth = REFUND_EDGE_WIDTH;
  ctx.stroke(path);
  ctx.restore();
}

function drawRefundRing(
  ctx: CanvasRenderingContext2D,
  state: RefundDrawState,
  node: TreeNodeView,
): void {
  const center = project(state.view, node);
  const radius = Math.max(MIN_DRAW_RADIUS, NODE_RADIUS[node.kind] * state.view.scale);
  if (!isOffscreen(center, radius + REFUND_RING_GAP, state.size)) {
    ctx.beginPath();
    ctx.arc(center.x, center.y, radius + REFUND_RING_GAP, 0, Math.PI * 2);
    ctx.stroke();
  }
}

function drawRefundRings(
  ctx: CanvasRenderingContext2D,
  state: RefundDrawState,
  refund: ReadonlySet<number>,
): void {
  ctx.save();
  ctx.strokeStyle = REFUND_COLOR;
  ctx.lineWidth = REFUND_RING_WIDTH;
  for (const id of refund) {
    const node = state.nodeById.get(id);
    if (node !== undefined) {
      drawRefundRing(ctx, state, node);
    }
  }
  ctx.restore();
}

/** Highlights every allocated node and branch edge that would be refunded on click. */
function drawRefundNodes(ctx: CanvasRenderingContext2D, state: RefundDrawState): void {
  const { refund } = state;
  if (refund !== undefined && refund.size > 0) {
    drawRefundEdges(ctx, state, refund);
    drawRefundRings(ctx, state, refund);
  }
}

export { REFUND_COLOR, drawRefundNodes };
