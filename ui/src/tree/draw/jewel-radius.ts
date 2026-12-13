// Canvas helpers take the context, the geometry, and the style.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, JewelItemView, TreeJewelSocketView, TreeNodeView } from "../../backend/types";
import type { Point, Size, ViewTransform } from "../tree-geometry";
import { isOffscreen, project } from "../tree-geometry";
import type { JewelRadiusHighlight } from "../../backend/tree-annotations";

/** Fixed jewel radii by size label, in tree units. */
type FixedJewelRadii = Readonly<Record<string, number>>;

/** `PoE` 1 fixed jewel radii by size name, in tree units. Upstream `Data.lua` `jewelRadii`. */
const POE1_JEWEL_RADII: FixedJewelRadii = {
  Large: 1800,
  Massive: 2880,
  Medium: 1440,
  Small: 960,
  "Very Large": 2400,
};

const NO_FIXED_RADII: FixedJewelRadii = {};

const RADIUS_LINE = /^Radius:\s*(?<size>Small|Medium|Large|Very Large|Massive)\s*$/mu;

const RING_COLORS = {
  hover: "rgba(255, 255, 255, 0.85)",
  hoverFill: "rgba(255, 255, 255, 0.07)",
  socketed: "rgba(232, 184, 74, 0.75)",
  socketedFill: "rgba(232, 184, 74, 0.05)",
} as const;

/** A jewel radius ring, in tree units. `inner` is 0 for a full disc. */
interface JewelRadius {
  readonly inner: number;
  readonly outer: number;
}

interface JewelRing extends JewelRadius {
  readonly nodeId: number;
  readonly hovered: boolean;
}

/**
 * Fixed jewel radii for a game. `PoE` 2 reads them only from backend data; `PoE` 1 also keeps
 * defaults.
 */
function radiiByLabel(game: Game, fixed?: FixedJewelRadii): FixedJewelRadii {
  if (fixed !== undefined) {
    return fixed;
  }
  if (game === "poe1") {
    return POE1_JEWEL_RADII;
  }
  return NO_FIXED_RADII;
}

/** The fixed jewel radii of a game, from small to large. */
function fixedRadii(game: Game, fixed?: FixedJewelRadii): readonly number[] {
  return Object.values(radiiByLabel(game, fixed)).toSorted((low, high) => low - high);
}

/** The radius of a jewel from its item text. Undefined when the text has no known radius. */
function jewelRadiusOf(game: Game, raw: string, fixed?: FixedJewelRadii): number | undefined {
  const size = RADIUS_LINE.exec(raw)?.groups?.["size"];
  if (size === undefined) {
    return undefined;
  }
  return radiiByLabel(game, fixed)[size];
}

/** The first synthetic node ID of `PoE` 1 cluster jewel nodes. Upstream `PassiveSpec.lua`. */
const CLUSTER_NODE_ID_MIN = 65_536;

/**
 * Whether a socket is a `PoE` 1 cluster jewel child socket. A jewel in such a socket has no radius,
 * like upstream `PassiveTreeView.lua`. Mounted child sockets keep their static tree IDs, which are
 * below `CLUSTER_NODE_ID_MIN`, so `clusterSockets` lists them. The ID bound catches the synthetic
 * IDs of child sockets that have no static tree node.
 */
function isClusterChildSocket(
  game: Game,
  clusterSockets: ReadonlySet<number>,
  nodeId: number,
): boolean {
  return game === "poe1" && (clusterSockets.has(nodeId) || nodeId >= CLUSTER_NODE_ID_MIN);
}

/** The jewels of the sockets of a tree. */
interface SocketJewels {
  readonly sockets: readonly TreeJewelSocketView[];
  readonly items: readonly JewelItemView[];
  /** The mounted cluster jewel child sockets. Their jewels give no ring. */
  readonly clusterSockets: ReadonlySet<number>;
  /** Fixed jewel radii from the backend tree graph, by size label. */
  readonly fixedRadii?: FixedJewelRadii | undefined;
}

/** The radius of the jewel text in each socket. Cluster child sockets give no ring. */
function textRadii(game: Game, jewels: SocketJewels): Map<number, JewelRadius> {
  const radii = new Map<number, JewelRadius>();
  for (const socket of jewels.sockets) {
    const raw = jewels.items.find((item) => item.id === socket.item_id)?.raw;
    const radius = jewelRadiusOf(game, raw ?? "", jewels.fixedRadii);
    if (
      radius !== undefined &&
      !isClusterChildSocket(game, jewels.clusterSockets, socket.node_id)
    ) {
      radii.set(socket.node_id, { inner: 0, outer: radius });
    }
  }
  return radii;
}

/**
 * The radius of the jewel in each socket, by socket node ID. Sockets without one are left out.
 *
 * The rings of the engine are authoritative when present: only the engine knows variable rings,
 * such as Thread of Hope, and the sockets whose jewels have no effect, such as cluster child
 * sockets, inactive weapon set sockets, and jewels over their limit. `highlights` is absent when
 * the engine did not evaluate the build. The radius in the jewel text then gives the rings.
 */
function socketRadii(
  game: Game,
  jewels: SocketJewels,
  highlights?: readonly JewelRadiusHighlight[],
): ReadonlyMap<number, JewelRadius> {
  if (highlights === undefined) {
    return textRadii(game, jewels);
  }
  return new Map(
    highlights.map((highlight) => [
      highlight.socket_id,
      { inner: highlight.inner_radius, outer: highlight.outer_radius },
    ]),
  );
}

/** What the jewel rings of a tree depend on. */
interface JewelRingState {
  readonly game: Game;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  /** The mounted `PoE` 1 cluster jewel child sockets. A hover on one draws no fixed rings. */
  readonly clusterSockets: ReadonlySet<number>;
  /** The radius of the jewel in each socket node, by node ID. */
  readonly jewelRadii: ReadonlyMap<number, JewelRadius>;
  /** Fixed jewel radii from the backend tree graph, by size label. */
  readonly fixedJewelRadii?: FixedJewelRadii | undefined;
  readonly hoverId: number | undefined;
}

/**
 * The rings to draw, in drawing order: a hovered socket, empty or not, shows every fixed radius of
 * the game first. A cluster child socket shows none. The ring of each socket with a radius jewel
 * follows, so it is on top, like upstream `PassiveTreeView.lua`.
 */
function jewelRings(state: JewelRingState): readonly JewelRing[] {
  const { game, nodeById, clusterSockets, fixedJewelRadii, jewelRadii, hoverId } = state;
  const rings: JewelRing[] = [];
  if (
    hoverId !== undefined &&
    nodeById.get(hoverId)?.kind === "socket" &&
    !isClusterChildSocket(game, clusterSockets, hoverId)
  ) {
    for (const outer of fixedRadii(game, fixedJewelRadii)) {
      rings.push({ hovered: true, inner: 0, nodeId: hoverId, outer });
    }
  }
  for (const [nodeId, radius] of jewelRadii) {
    rings.push({ hovered: false, nodeId, ...radius });
  }
  return rings;
}

function ringStyle(hovered: boolean): { readonly fill: string; readonly stroke: string } {
  if (hovered) {
    return { fill: RING_COLORS.hoverFill, stroke: RING_COLORS.hover };
  }
  return { fill: RING_COLORS.socketedFill, stroke: RING_COLORS.socketed };
}

function strokeCircle(ctx: CanvasRenderingContext2D, center: Point, radius: number): void {
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
  ctx.stroke();
}

function fillRing(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: JewelRadius,
  fill: string,
): void {
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius.outer, 0, Math.PI * 2);
  if (radius.inner > 0) {
    ctx.moveTo(center.x + radius.inner, center.y);
    ctx.arc(center.x, center.y, radius.inner, 0, Math.PI * 2, true);
  }
  ctx.fillStyle = fill;
  ctx.fill("evenodd");
}

/** Fills the ring between the radii and strokes its edges. `radius` is in pixels. */
function drawRing(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: JewelRadius,
  hovered: boolean,
): void {
  if (radius.outer <= 0) {
    return;
  }
  const style = ringStyle(hovered);
  fillRing(ctx, center, radius, style.fill);
  ctx.strokeStyle = style.stroke;
  strokeCircle(ctx, center, radius.outer);
  if (radius.inner > 0) {
    strokeCircle(ctx, center, radius.inner);
  }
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
    const radius = { inner: ring.inner * view.scale, outer: ring.outer * view.scale };
    if (node !== undefined) {
      const center = project(view, node);
      if (!isOffscreen(center, radius.outer, size)) {
        drawRing(ctx, center, radius, ring.hovered);
      }
    }
  }
  ctx.restore();
}

export { CLUSTER_NODE_ID_MIN, drawJewelRings, fixedRadii, jewelRadiusOf, jewelRings, socketRadii };
export type { FixedJewelRadii, JewelRadius, JewelRingState };
