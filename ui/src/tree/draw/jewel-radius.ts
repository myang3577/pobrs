// Canvas helpers take the context, the geometry, and the style.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JewelItemView, TreeJewelSocketView, TreeNodeView } from "../../backend/types";
import type { Point, Size, ViewTransform } from "../tree-geometry";
import { isOffscreen, project } from "../tree-geometry";

/** Radius of the jewel sizes, in tree units. */
const LARGE_RADIUS = 1500;

const JEWEL_RADII: Readonly<Record<string, number>> = {
  Large: LARGE_RADIUS,
  Medium: 1200,
  Small: 800,
  "Very Large": 1800,
};

/** The ring of a hovered socket whose jewel radius is not known. */
const DEFAULT_HOVER_RADIUS = LARGE_RADIUS;

const RADIUS_LINE = /^Radius:\s*(?<size>Small|Medium|Large|Very Large)\s*$/mu;

const RING_COLORS = {
  hover: "rgba(255, 255, 255, 0.85)",
  hoverFill: "rgba(255, 255, 255, 0.07)",
  socketed: "rgba(232, 184, 74, 0.75)",
  socketedFill: "rgba(232, 184, 74, 0.05)",
} as const;

interface JewelRing {
  readonly nodeId: number;
  /** Radius in tree units. */
  readonly radius: number;
  readonly hovered: boolean;
}

/** The radius of a jewel from its item text. Undefined when the text has no known radius. */
function jewelRadiusOf(raw: string): number | undefined {
  const size = RADIUS_LINE.exec(raw)?.groups?.["size"];
  if (size === undefined) {
    return undefined;
  }
  return JEWEL_RADII[size];
}

/** The radius of the jewel in each socket, by socket node ID. Sockets without one are left out. */
function socketRadii(
  sockets: readonly TreeJewelSocketView[],
  items: readonly JewelItemView[],
): ReadonlyMap<number, number> {
  const radii = new Map<number, number>();
  for (const socket of sockets) {
    const raw = items.find((item) => item.id === socket.item_id)?.raw;
    const radius = jewelRadiusOf(raw ?? "");
    if (radius !== undefined) {
      radii.set(socket.node_id, radius);
    }
  }
  return radii;
}

/**
 * The rings to draw: one for each socket with a radius jewel, and one for the hovered socket. The
 * hovered socket shows its jewel radius, or Large when it has none.
 */
function jewelRings(
  nodeById: ReadonlyMap<number, TreeNodeView>,
  radii: ReadonlyMap<number, number>,
  hoverId: number | undefined,
): readonly JewelRing[] {
  const rings: JewelRing[] = [];
  for (const [nodeId, radius] of radii) {
    rings.push({ hovered: nodeId === hoverId, nodeId, radius });
  }
  if (hoverId !== undefined && nodeById.get(hoverId)?.kind === "socket" && !radii.has(hoverId)) {
    rings.push({ hovered: true, nodeId: hoverId, radius: DEFAULT_HOVER_RADIUS });
  }
  return rings;
}

function ringStyle(hovered: boolean): { readonly fill: string; readonly stroke: string } {
  if (hovered) {
    return { fill: RING_COLORS.hoverFill, stroke: RING_COLORS.hover };
  }
  return { fill: RING_COLORS.socketedFill, stroke: RING_COLORS.socketed };
}

function drawRing(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: number,
  hovered: boolean,
): void {
  const style = ringStyle(hovered);
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
  ctx.fillStyle = style.fill;
  ctx.strokeStyle = style.stroke;
  ctx.fill();
  ctx.stroke();
}

/** Draws the rings under the nodes. Rings that are out of reach of the canvas are skipped. */
function drawJewelRings(
  ctx: CanvasRenderingContext2D,
  rings: readonly JewelRing[],
  nodeById: ReadonlyMap<number, TreeNodeView>,
  view: ViewTransform,
  size: Size,
): void {
  ctx.save();
  ctx.lineWidth = 1.5;
  for (const ring of rings) {
    const node = nodeById.get(ring.nodeId);
    const radius = ring.radius * view.scale;
    if (node !== undefined) {
      const center = project(view, node);
      if (!isOffscreen(center, radius, size)) {
        drawRing(ctx, center, radius, ring.hovered);
      }
    }
  }
  ctx.restore();
}

export { DEFAULT_HOVER_RADIUS, drawJewelRings, jewelRadiusOf, jewelRings, socketRadii };
