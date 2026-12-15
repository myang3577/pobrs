// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE_RADIUS, isOffscreen, project } from "../tree-geometry";
import type { Size, ViewTransform } from "../tree-geometry";
import type { TreeGraphView, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { edgesTouching } from "./edges/edge-index";
import { isCrossAscendancyEdge } from "./edges/edge-cull";

/** Pre-indexed sets of added, removed, and moved node IDs drawn on the passive tree canvas. */
interface SpecCompareOverlay {
  readonly addedNodes: ReadonlySet<number>;
  readonly removedNodes: ReadonlySet<number>;
  /** Nodes that both specs allocate, in different weapon sets. */
  readonly movedNodes: ReadonlySet<number>;
  /** Nodes that both specs allocate, with another mastery effect or another jewel. */
  readonly changedNodes: ReadonlySet<number>;
  /**
   * The mastery effect of the compared spec by node, where it allocates another effect or a
   * mastery that the active spec lacks. Node tooltips show it.
   */
  readonly comparedMasteries: ReadonlyMap<number, number>;
}

const REFUND_COLOR = "#ff4d4f";
const REFUND_EDGE_WIDTH = 3;
const REFUND_RING_GAP = 4;
const REFUND_RING_WIDTH = 2.5;
const MIN_DRAW_RADIUS = 1.5;

const COMPARE_COLORS = {
  added: "#3fd07a",
  changed: "#2f6bff",
  moved: "#4f8dff",
  removed: "#f97316",
} as const;
const COMPARE_RING_GAP = 6;
const COMPARE_MIN_RADIUS = 8;
const COMPARE_RING_WIDTH = 2.5;
const COMPARE_ADDED_DASH: readonly number[] = [5, 3];
const COMPARE_REMOVED_DASH: readonly number[] = [];
const COMPARE_MOVED_DASH: readonly number[] = [2, 3];
const COMPARE_CHANGED_DASH: readonly number[] = [];

interface RefundDrawState {
  /** Ring radii by node kind, in tree units. `NODE_RADIUS` when absent; larger for sprites. */
  readonly nodeRadii?: Readonly<Record<TreeNodeKind, number>> | undefined;
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  /** The nodes whose unlock constraint is unmet. Upstream draws no frame or connector for them. */
  readonly locked?: ReadonlySet<number> | undefined;
  readonly refund?: ReadonlySet<number> | undefined;
  readonly specCompare?: SpecCompareOverlay | undefined;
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
  if (fromNode !== undefined && toNode !== undefined && !isCrossAscendancyEdge(fromNode, toNode)) {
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
  for (const edge of edgesTouching(state.graph, refund)) {
    const [from, to] = edge;
    const relevant =
      state.allocated.has(from) &&
      state.allocated.has(to) &&
      state.locked?.has(from) !== true &&
      state.locked?.has(to) !== true;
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
  const radius = Math.max(
    MIN_DRAW_RADIUS,
    (state.nodeRadii ?? NODE_RADIUS)[node.kind] * state.view.scale,
  );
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
    if (node !== undefined && state.locked?.has(id) !== true) {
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

interface CompareRingGroup {
  readonly ids: ReadonlySet<number>;
  readonly color: string;
  readonly dash: readonly number[];
}

function drawCompareNode(
  ctx: CanvasRenderingContext2D,
  state: Pick<RefundDrawState, "nodeById" | "nodeRadii" | "size" | "view">,
  id: number,
): void {
  const node = state.nodeById.get(id);
  if (node === undefined) {
    return;
  }
  const center = project(state.view, node);
  const radius = Math.max(
    COMPARE_MIN_RADIUS,
    (state.nodeRadii ?? NODE_RADIUS)[node.kind] * state.view.scale + COMPARE_RING_GAP,
  );
  if (!isOffscreen(center, radius, state.size)) {
    ctx.beginPath();
    ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
    ctx.stroke();
  }
}

function drawCompareGroup(
  ctx: CanvasRenderingContext2D,
  state: Pick<RefundDrawState, "nodeById" | "nodeRadii" | "size" | "view">,
  group: CompareRingGroup,
): void {
  if (group.ids.size === 0) {
    return;
  }
  ctx.save();
  ctx.strokeStyle = group.color;
  ctx.lineWidth = COMPARE_RING_WIDTH;
  ctx.setLineDash([...group.dash]);
  for (const id of group.ids) {
    drawCompareNode(ctx, state, id);
  }
  ctx.restore();
}

/** Highlights nodes differing between the active spec and a compared spec or build. */
function drawSpecCompare(
  ctx: CanvasRenderingContext2D,
  state: Pick<RefundDrawState, "nodeById" | "nodeRadii" | "size" | "specCompare" | "view">,
): void {
  const { specCompare } = state;
  if (specCompare === undefined) {
    return;
  }
  drawCompareGroup(ctx, state, {
    color: COMPARE_COLORS.added,
    dash: COMPARE_ADDED_DASH,
    ids: specCompare.addedNodes,
  });
  drawCompareGroup(ctx, state, {
    color: COMPARE_COLORS.removed,
    dash: COMPARE_REMOVED_DASH,
    ids: specCompare.removedNodes,
  });
  drawCompareGroup(ctx, state, {
    color: COMPARE_COLORS.moved,
    dash: COMPARE_MOVED_DASH,
    ids: specCompare.movedNodes,
  });
  // Upstream draws a node blue when both allocate it with another mastery effect or jewel.
  drawCompareGroup(ctx, state, {
    color: COMPARE_COLORS.changed,
    dash: COMPARE_CHANGED_DASH,
    ids: specCompare.changedNodes,
  });
}

export { COMPARE_COLORS, REFUND_COLOR, drawRefundNodes, drawSpecCompare };
export type { SpecCompareOverlay };
