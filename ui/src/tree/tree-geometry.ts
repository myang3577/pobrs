// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { TreeArcView, TreeGraphView, TreeNodeKind, TreeNodeView } from "../backend/types";
import { nodesNear } from "./pointer/node-grid";

/** Maps tree units to screen pixels: `screen = world * scale + offset`. */
interface ViewTransform {
  readonly scale: number;
  readonly offsetX: number;
  readonly offsetY: number;
}

interface Size {
  readonly width: number;
  readonly height: number;
}

interface Point {
  readonly x: number;
  readonly y: number;
}

const MIN_SCALE = 0.01;
const MAX_SCALE = 2;
const FIT_MARGIN = 0.95;

/** Node radius in tree units. */
const NODE_RADIUS: Readonly<Record<TreeNodeKind, number>> = {
  keystone: 42,
  mastery: 28,
  normal: 18,
  notable: 30,
  socket: 30,
  start: 30,
};

/** Smallest pointer distance, in screen pixels, that selects a node. */
const MIN_GRAB_PX = 8;

function clampScale(scale: number): number {
  return Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale));
}

function boundsOf(nodes: readonly TreeNodeView[]): {
  maxX: number;
  maxY: number;
  minX: number;
  minY: number;
} {
  const xs = nodes.map((node) => node.x);
  const ys = nodes.map((node) => node.y);
  return {
    maxX: Math.max(...xs),
    maxY: Math.max(...ys),
    minX: Math.min(...xs),
    minY: Math.min(...ys),
  };
}

/** Returns the transform that centers all nodes in the canvas, with `padding` tree units around. */
function fitTransform(nodes: readonly TreeNodeView[], size: Size, padding = 0): ViewTransform {
  if (nodes.length === 0) {
    return { offsetX: size.width / 2, offsetY: size.height / 2, scale: 1 };
  }
  const box = boundsOf(nodes);
  const spanX = Math.max(box.maxX - box.minX + padding * 2, 1);
  const spanY = Math.max(box.maxY - box.minY + padding * 2, 1);
  const scale = clampScale(Math.min(size.width / spanX, size.height / spanY) * FIT_MARGIN);
  return {
    offsetX: size.width / 2 - ((box.minX + box.maxX) / 2) * scale,
    offsetY: size.height / 2 - ((box.minY + box.maxY) / 2) * scale,
    scale,
  };
}

/** Zooms by `factor` and keeps the world point under the screen `point` fixed. */
function zoomAt(view: ViewTransform, factor: number, point: Point): ViewTransform {
  const scale = clampScale(view.scale * factor);
  const ratio = scale / view.scale;
  return {
    offsetX: point.x - (point.x - view.offsetX) * ratio,
    offsetY: point.y - (point.y - view.offsetY) * ratio,
    scale,
  };
}

function panBy(view: ViewTransform, from: Point, to: Point): ViewTransform {
  return { ...view, offsetX: view.offsetX + to.x - from.x, offsetY: view.offsetY + to.y - from.y };
}

/** Pans so that `target` is at the center of the canvas. The zoom stays. */
function centerOn(view: ViewTransform, target: Point, size: Size): ViewTransform {
  return {
    ...view,
    offsetX: size.width / 2 - target.x * view.scale,
    offsetY: size.height / 2 - target.y * view.scale,
  };
}

/** The angles of an orbit arc, for `CanvasRenderingContext2D.arc`. */
interface ArcSweep {
  readonly startAngle: number;
  readonly endAngle: number;
  readonly anticlockwise: boolean;
}

/** The sweep from `from` to `to` around `center`, on the shorter side of the circle. */
function arcSweep(center: Point, from: Point, to: Point): ArcSweep {
  const startAngle = Math.atan2(from.y - center.y, from.x - center.x);
  const endAngle = Math.atan2(to.y - center.y, to.x - center.x);
  const turn = Math.PI * 2;
  // Wraps the difference into [-PI, PI), so that the sweep never exceeds half a circle.
  const delta = ((((endAngle - startAngle + Math.PI) % turn) + turn) % turn) - Math.PI;
  return { anticlockwise: delta < 0, endAngle: startAngle + delta, startAngle };
}

/** Ids of the edge ends are below this bound, so `from * bound + to` is a unique key. */
const ARC_KEY_BOUND = 1_000_000;

function arcKey(from: number, to: number): number {
  return Math.min(from, to) * ARC_KEY_BOUND + Math.max(from, to);
}

const arcIndexCache = new WeakMap<TreeGraphView, ReadonlyMap<number, TreeArcView>>();

/** The arcs of the graph by edge key. The index is built once for each graph. */
function arcIndex(graph: TreeGraphView): ReadonlyMap<number, TreeArcView> {
  let index = arcIndexCache.get(graph);
  if (index === undefined) {
    index = new Map((graph.arcs ?? []).map((arc) => [arcKey(arc.from, arc.to), arc]));
    arcIndexCache.set(graph, index);
  }
  return index;
}

/** Maps a tree point to the screen. */
function project(view: ViewTransform, node: Point): Point {
  return { x: node.x * view.scale + view.offsetX, y: node.y * view.scale + view.offsetY };
}

function reachOf(
  node: TreeNodeView,
  scale: number,
  nodeRadii: Readonly<Record<TreeNodeKind, number>> = NODE_RADIUS,
): number {
  return Math.max(nodeRadii[node.kind], MIN_GRAB_PX / scale);
}

interface FindNodeQuery {
  readonly view: ViewTransform;
  readonly point: Point;
  readonly nodeRadii?: Readonly<Record<TreeNodeKind, number>> | undefined;
  /** Skips hidden `PoE` 2 base class start nodes when sprite mode draws the center wheel. */
  readonly skipHiddenClassStarts?: boolean | undefined;
}

interface NearestNodeQuery {
  readonly world: Point;
  readonly scale: number;
  readonly nodeRadii: Readonly<Record<TreeNodeKind, number>>;
  readonly skipHiddenClassStarts: boolean;
}

function isHiddenClassStart(node: TreeNodeView, skipHiddenClassStarts: boolean): boolean {
  return skipHiddenClassStarts && node.kind === "start" && node.ascendancy_name === null;
}

/** The largest distance at which any node is grabbed, in tree units. */
function maxReachOf(query: NearestNodeQuery): number {
  return Math.max(...Object.values(query.nodeRadii), MIN_GRAB_PX / query.scale);
}

/** The distance to the node in tree units. Infinite when the node cannot be grabbed. */
function grabDistance(node: TreeNodeView | undefined, query: NearestNodeQuery): number {
  if (node === undefined || isHiddenClassStart(node, query.skipHiddenClassStarts)) {
    return Number.POSITIVE_INFINITY;
  }
  const distance = Math.hypot(node.x - query.world.x, node.y - query.world.y);
  if (distance > reachOf(node, query.scale, query.nodeRadii)) {
    return Number.POSITIVE_INFINITY;
  }
  return distance;
}

/**
 * The nearest node in reach. Of equally near nodes, the first in `nodes` wins. Only the nodes in
 * the grid cells near the point are read.
 */
function nearestNode(
  nodes: readonly TreeNodeView[],
  query: NearestNodeQuery,
): TreeNodeView | undefined {
  const candidates = nodesNear(nodes, query.world, maxReachOf(query)) ?? nodes.keys();
  let bestDistance = Number.POSITIVE_INFINITY;
  let bestIndex = -1;
  for (const index of candidates) {
    const distance = grabDistance(nodes[index], query);
    if (distance < bestDistance) {
      bestDistance = distance;
      bestIndex = index;
    }
  }
  return nodes[bestIndex];
}

/** Returns the node nearest to the screen point, if the point is on or near it. */
function findNodeAt(
  nodes: readonly TreeNodeView[],
  query: FindNodeQuery,
): TreeNodeView | undefined {
  const { view, point, nodeRadii = NODE_RADIUS, skipHiddenClassStarts = false } = query;
  return nearestNode(nodes, {
    nodeRadii,
    scale: view.scale,
    skipHiddenClassStarts,
    world: { x: (point.x - view.offsetX) / view.scale, y: (point.y - view.offsetY) / view.scale },
  });
}

const TOOLTIP_OFFSET = 14;
const TOOLTIP_PADDING = 8;

/** Clamps tooltip coordinates within the container bounding box so it never clips off-edge. */
function clampTooltipPosition(
  point: Point,
  tipSize: Size,
  containerSize: Size,
): { readonly left: number; readonly top: number } {
  const maxLeft = Math.max(TOOLTIP_PADDING, containerSize.width - tipSize.width - TOOLTIP_PADDING);
  const maxTop = Math.max(TOOLTIP_PADDING, containerSize.height - tipSize.height - TOOLTIP_PADDING);
  return {
    left: Math.min(maxLeft, Math.max(TOOLTIP_PADDING, point.x + TOOLTIP_OFFSET)),
    top: Math.min(maxTop, Math.max(TOOLTIP_PADDING, point.y + TOOLTIP_OFFSET)),
  };
}

/** The height that a tooltip can use in the container, inside the padding of the clamp. */
function tooltipMaxHeight(containerSize: Size): number {
  return containerSize.height - 2 * TOOLTIP_PADDING;
}

/** Whether a disc of the radius around the center is fully outside the canvas. */
function isOffscreen(center: Point, radius: number, size: Size): boolean {
  return (
    center.x < -radius ||
    center.y < -radius ||
    center.x > size.width + radius ||
    center.y > size.height + radius
  );
}

export {
  arcIndex,
  arcKey,
  arcSweep,
  centerOn,
  clampTooltipPosition,
  findNodeAt,
  fitTransform,
  isOffscreen,
  NODE_RADIUS,
  panBy,
  project,
  tooltipMaxHeight,
  zoomAt,
};
export type { Point, Size, ViewTransform };
