// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { TreeNodeKind, TreeNodeView } from "../backend/types";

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

/** Returns the transform that centers all nodes in the canvas. */
function fitTransform(nodes: readonly TreeNodeView[], size: Size): ViewTransform {
  if (nodes.length === 0) {
    return { offsetX: size.width / 2, offsetY: size.height / 2, scale: 1 };
  }
  const box = boundsOf(nodes);
  const spanX = Math.max(box.maxX - box.minX, 1);
  const spanY = Math.max(box.maxY - box.minY, 1);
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

/** Maps a tree point to the screen. */
function project(view: ViewTransform, node: Point): Point {
  return { x: node.x * view.scale + view.offsetX, y: node.y * view.scale + view.offsetY };
}

function reachOf(node: TreeNodeView, scale: number): number {
  return Math.max(NODE_RADIUS[node.kind], MIN_GRAB_PX / scale);
}

function nearestNode(
  nodes: readonly TreeNodeView[],
  world: Point,
  scale: number,
): TreeNodeView | undefined {
  let bestDistance = Number.POSITIVE_INFINITY;
  let bestIndex = -1;
  for (const [index, node] of nodes.entries()) {
    const distance = Math.hypot(node.x - world.x, node.y - world.y);
    if (distance <= reachOf(node, scale) && distance < bestDistance) {
      bestDistance = distance;
      bestIndex = index;
    }
  }
  if (bestIndex < 0) {
    return undefined;
  }
  return nodes[bestIndex];
}

/** Returns the node nearest to the screen point, if the point is on or near it. */
function findNodeAt(
  nodes: readonly TreeNodeView[],
  view: ViewTransform,
  point: Point,
): TreeNodeView | undefined {
  return nearestNode(
    nodes,
    { x: (point.x - view.offsetX) / view.scale, y: (point.y - view.offsetY) / view.scale },
    view.scale,
  );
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

export {
  centerOn,
  clampTooltipPosition,
  findNodeAt,
  fitTransform,
  NODE_RADIUS,
  panBy,
  project,
  zoomAt,
};
export type { Point, Size, ViewTransform };
