// Edge stroke widths and canvas arguments read clearer as literals.
/* oxlint-disable eslint/max-params, eslint/no-magic-numbers */

// Canvas contexts, maps, and sets are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point, ViewTransform } from "../../../tree/tree-geometry";
import type { TreeArcView, TreeNodeView } from "../../../backend/types";
import { arcIndex, arcKey, project } from "../../../tree/tree-geometry";
import { beginConnectorPass, drawConnectorSprite } from "./connector-draw";
import { connectionArt, connectorState } from "./connector-art";
import { isCrossAscendancyEdge, isEdgeVisible } from "../../../tree/draw/edges/edge-cull";
import { joinsPathStart, mustStrokeEdge, overlayKind } from "./edge-routing";
import type { ConnectorState } from "./connector-art";
import type { EdgeDrawState } from "./edge-routing";
import type { EdgeTint } from "./connector-tint";
import type { TreeEdge } from "../../../tree/draw/edges/edge-index";
import { WEAPON_SET_COLORS } from "../../../tree/draw/weapon-sets";
import { addSegment } from "./connector-segment";
import { connectorTints } from "./connector-tint";
import { edgesTouching } from "../../../tree/draw/edges/edge-index";

/** The colors used for fallback and overlay edge strokes. */
interface EdgeColors {
  readonly allocatedEdge: string;
  readonly edge: string;
  readonly path: string;
}

interface QueuedConnector {
  readonly ends: { readonly from: Point; readonly to: Point };
  readonly arc: TreeArcView | undefined;
  readonly art: string;
  readonly state: ConnectorState;
  readonly tint: ReturnType<EdgeTint>;
}

/** `all` draws every edge. `preview` draws only the edges of the previewed path. */
type EdgeLayer = "all" | "preview";

interface EdgeBuckets {
  readonly layer: EdgeLayer;
  readonly tintOf: EdgeTint;
  /** The end nodes of the preview edges that were drawn. */
  readonly previewEnds: Set<number>;
  readonly lit: Path2D;
  readonly plain: Path2D;
  readonly preview: Path2D;
  readonly set1: Path2D;
  readonly set2: Path2D;
  readonly set3: Path2D;
  readonly sprites: Readonly<Record<ConnectorState, QueuedConnector[]>>;
}

/** An edge with at least a part on the canvas. */
interface VisibleEdge {
  readonly from: TreeNodeView;
  readonly to: TreeNodeView;
  readonly ends: { readonly from: Point; readonly to: Point };
  readonly arc: TreeArcView | undefined;
}

function fallbackPathFor(buckets: EdgeBuckets, state: ConnectorState): Path2D {
  if (state === "Active") {
    return buckets.lit;
  }
  return buckets.plain;
}

function routeStandardEdge(buckets: EdgeBuckets, state: EdgeDrawState, edge: VisibleEdge): void {
  const connState = connectorState(
    state.allocated.has(edge.from.id),
    state.allocated.has(edge.to.id),
  );
  if (mustStrokeEdge(state, edge.from.id, edge.to.id)) {
    addSegment(fallbackPathFor(buckets, connState), edge.ends, edge.arc, state.view);
    return;
  }
  buckets.sprites[connState].push({
    arc: edge.arc,
    art: connectionArt(edge.from, edge.to, state.sprites?.art.connection_art ?? {}),
    ends: edge.ends,
    state: connState,
    tint: buckets.tintOf(edge.from, edge.to),
  });
}

function placePreviewEdge(buckets: EdgeBuckets, state: EdgeDrawState, edge: VisibleEdge): void {
  buckets.previewEnds.add(edge.from.id);
  buckets.previewEnds.add(edge.to.id);
  if (mustStrokeEdge(state, edge.from.id, edge.to.id)) {
    addSegment(buckets.preview, edge.ends, edge.arc, state.view);
    return;
  }
  buckets.sprites.Intermediate.push({
    arc: edge.arc,
    art: connectionArt(edge.from, edge.to, state.sprites?.art.connection_art ?? {}),
    ends: edge.ends,
    state: "Intermediate",
    tint: buckets.tintOf(edge.from, edge.to),
  });
}

function placeVisibleEdge(
  buckets: EdgeBuckets,
  state: EdgeDrawState,
  edge: VisibleEdge & { readonly joined: boolean },
): void {
  const overlay = overlayKind(state, edge.from.id, edge.to.id, edge.joined);
  if (overlay === "preview") {
    placePreviewEdge(buckets, state, edge);
    return;
  }
  // The base layer already has the edges that are not on the path.
  if (buckets.layer === "preview") {
    return;
  }
  if (overlay === undefined) {
    routeStandardEdge(buckets, state, edge);
    return;
  }
  addSegment(buckets[overlay], edge.ends, edge.arc, state.view);
}

/**
 * Whether the edge draws. Upstream draws no edge between the main tree and an ascendancy, and no
 * connector to a node whose unlock constraint is unmet.
 */
function isShownEdge(state: EdgeDrawState, from: TreeNodeView, to: TreeNodeView): boolean {
  return (
    !isCrossAscendancyEdge(from, to) &&
    state.locked?.has(from.id) !== true &&
    state.locked?.has(to.id) !== true
  );
}

function addEdge(
  buckets: EdgeBuckets,
  state: EdgeDrawState,
  arcs: ReadonlyMap<number, TreeArcView>,
  edge: TreeEdge,
  joined: boolean,
): boolean {
  const from = state.nodeById.get(edge[0]);
  const to = state.nodeById.get(edge[1]);
  if (from === undefined || to === undefined || !isShownEdge(state, from, to)) {
    return joined;
  }
  const ends = { from: project(state.view, from), to: project(state.view, to) };
  const arc = arcs.get(arcKey(from.id, to.id));
  // An edge off the canvas still counts for the join, as the edges after it depend on it.
  if (isEdgeVisible(ends, arc, state.view, state.size)) {
    placeVisibleEdge(buckets, state, { arc, ends, from, joined, to });
  }
  return joined || joinsPathStart(state, from.id, to.id);
}

function collectEdges(
  state: EdgeDrawState,
  edges: readonly TreeEdge[],
  layer: EdgeLayer,
): EdgeBuckets {
  const buckets: EdgeBuckets = {
    layer,
    lit: new Path2D(),
    plain: new Path2D(),
    preview: new Path2D(),
    previewEnds: new Set(),
    set1: new Path2D(),
    set2: new Path2D(),
    set3: new Path2D(),
    sprites: { Active: [], Intermediate: [], Normal: [] },
    tintOf: connectorTints(state),
  };
  const arcs = arcIndex(state.graph);
  let joined = false;
  for (const edge of edges) {
    joined = addEdge(buckets, state, arcs, edge, joined);
  }
  return buckets;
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

function flushSpriteLayer(
  ctx: CanvasRenderingContext2D,
  sprites: EdgeDrawState["sprites"],
  items: readonly QueuedConnector[],
  fallback: { readonly path: Path2D; readonly view: ViewTransform },
): void {
  if (sprites === undefined) {
    return;
  }
  for (const item of items) {
    const drawn = drawConnectorSprite(ctx, sprites, {
      arc: item.arc,
      art: item.art,
      ends: item.ends,
      state: item.state,
      tint: item.tint,
      view: fallback.view,
    });
    if (!drawn) {
      addSegment(fallback.path, item.ends, item.arc, fallback.view);
    }
  }
}

function strokeWeaponSetEdges(ctx: CanvasRenderingContext2D, buckets: EdgeBuckets): void {
  strokePath(ctx, buckets.set1, WEAPON_SET_COLORS[1].edge, 2.5);
  strokePath(ctx, buckets.set2, WEAPON_SET_COLORS[2].edge, 2.5);
  strokePath(ctx, buckets.set3, WEAPON_SET_COLORS[3].edge, 2.5);
}

/**
 * Draws all visible passive tree edges: exported connector sprites when ready, colored fallback
 * strokes when sprites are absent or pending, and overlay strokes for weapon sets and hover paths.
 */
function drawTreeEdges(
  ctx: CanvasRenderingContext2D,
  state: EdgeDrawState,
  colors: EdgeColors,
): void {
  beginConnectorPass();
  const buckets = collectEdges(state, state.graph.edges, "all");
  const { sprites, view } = state;
  flushSpriteLayer(ctx, sprites, buckets.sprites.Normal, { path: buckets.plain, view });
  strokePath(ctx, buckets.plain, colors.edge, 1);
  flushSpriteLayer(ctx, sprites, buckets.sprites.Active, { path: buckets.lit, view });
  strokePath(ctx, buckets.lit, colors.allocatedEdge, 2.5);
  strokeWeaponSetEdges(ctx, buckets);
  flushSpriteLayer(ctx, sprites, buckets.sprites.Intermediate, { path: buckets.preview, view });
  strokePath(ctx, buckets.preview, colors.path, 3);
}

/**
 * Draws only the edges of the previewed path, above a base layer that has the other edges. Only
 * the edges of the path nodes are read. Returns the end nodes of the drawn edges, so the caller
 * can draw these nodes again above the edges.
 */
function drawPathEdges(
  ctx: CanvasRenderingContext2D,
  state: EdgeDrawState,
  colors: EdgeColors,
): ReadonlySet<number> {
  if (state.path.size === 0) {
    return new Set();
  }
  beginConnectorPass();
  const buckets = collectEdges(state, edgesTouching(state.graph, state.path), "preview");
  const { sprites, view } = state;
  flushSpriteLayer(ctx, sprites, buckets.sprites.Intermediate, { path: buckets.preview, view });
  strokePath(ctx, buckets.preview, colors.path, 3);
  return buckets.previewEnds;
}

export { drawPathEdges, drawTreeEdges };
