// Canvas helpers take the context, the geometry, and the style.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Point } from "../tree-geometry";
import type { TreeNodeKind } from "../../backend/types";

/** Outer frame colors by node kind. */
const FRAME_COLORS: Readonly<Record<TreeNodeKind, string>> = {
  keystone: "#f0a09c",
  mastery: "#cdb4ee",
  normal: "#7a8190",
  notable: "#9cc7f2",
  socket: "#8fdca8",
  start: "#ffffff",
};

/** Below this radius in pixels a frame is not visible, so the node draws as a plain disc. */
const MIN_FRAME_RADIUS = 4;

interface NodeStyle {
  /** Color of the disc and of the inner parts. */
  readonly fill: string;
  /** Color of the frame around the disc. */
  readonly frame: string;
  /** Color of the gaps between the rings. It is the canvas background. */
  readonly gap: string;
}

interface Disc {
  readonly center: Point;
  readonly radius: number;
}

type NodePainter = (ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle) => void;

function fillDisc(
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

/** Fills a closed shape. Vertex `i` of `radii` is at angle `i` of a turn, from the top. */
function fillShape(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radii: readonly number[],
  color: string,
): void {
  ctx.beginPath();
  for (const [index, radius] of radii.entries()) {
    const angle = -Math.PI / 2 + (index * Math.PI * 2) / radii.length;
    // `lineTo` on an empty path starts the shape.
    ctx.lineTo(center.x + Math.cos(angle) * radius, center.y + Math.sin(angle) * radius);
  }
  ctx.closePath();
  ctx.fillStyle = color;
  ctx.fill();
}

function fillDiamond(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: number,
  color: string,
): void {
  fillShape(ctx, center, [radius, radius, radius, radius], color);
}

/** Alternating long and short vertices make a four-point star. */
function starRadii(radius: number): readonly number[] {
  return [0.9, 0.3, 0.9, 0.3, 0.9, 0.3, 0.9, 0.3].map((share) => radius * share);
}

/** The frames use fills only, so that a tree of thousands of nodes stays cheap to draw. */
function paintPlain(ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle): void {
  fillDisc(ctx, disc.center, disc.radius, style.fill);
}

/** Double ring: an outer frame ring, a gap, and the inner disc. */
function paintNotable(ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle): void {
  const { center, radius } = disc;
  fillDisc(ctx, center, radius, style.frame);
  fillDisc(ctx, center, radius * 0.78, style.gap);
  fillDisc(ctx, center, radius * 0.62, style.fill);
}

/** Large diamond frame around a disc. */
function paintKeystone(ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle): void {
  const { center, radius } = disc;
  fillDiamond(ctx, center, radius * 1.3, style.frame);
  fillDiamond(ctx, center, radius * 1.05, style.gap);
  fillDisc(ctx, center, radius * 0.7, style.fill);
}

/** Open ring with a small jewel dot, as an empty socket. */
function paintSocket(ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle): void {
  const { center, radius } = disc;
  fillDisc(ctx, center, radius, style.frame);
  fillDisc(ctx, center, radius * 0.68, style.gap);
  fillDisc(ctx, center, radius * 0.32, style.fill);
}

/** Disc with a four-point star emblem in the center. */
function paintMastery(ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle): void {
  const { center, radius } = disc;
  fillDisc(ctx, center, radius, style.fill);
  fillShape(ctx, center, starRadii(radius), style.frame);
}

/** Two rings around a center dot. */
function paintStart(ctx: CanvasRenderingContext2D, disc: Disc, style: NodeStyle): void {
  const { center, radius } = disc;
  fillDisc(ctx, center, radius, style.frame);
  fillDisc(ctx, center, radius * 0.82, style.gap);
  fillDisc(ctx, center, radius * 0.66, style.fill);
  fillDisc(ctx, center, radius * 0.4, style.gap);
  fillDisc(ctx, center, radius * 0.22, style.frame);
}

const NODE_PAINTERS: Readonly<Record<TreeNodeKind, NodePainter>> = {
  keystone: paintKeystone,
  mastery: paintMastery,
  normal: paintPlain,
  notable: paintNotable,
  socket: paintSocket,
  start: paintStart,
};

/** Paints the node as a disc with the frame of its kind. Small nodes paint as plain discs. */
function paintNodeFrame(
  ctx: CanvasRenderingContext2D,
  kind: TreeNodeKind,
  disc: Disc,
  style: NodeStyle,
): void {
  if (disc.radius < MIN_FRAME_RADIUS) {
    paintPlain(ctx, disc, style);
    return;
  }
  NODE_PAINTERS[kind](ctx, disc, style);
}

export { FRAME_COLORS, paintNodeFrame };
export type { NodeStyle };
