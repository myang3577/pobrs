// Edge stroke widths and canvas arguments read clearer as literals.
/* oxlint-disable eslint/max-params, eslint/no-magic-numbers */

// Canvas contexts, maps, and sets are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NO_WEAPON_SETS, WEAPON_SET_COLORS, edgeWeaponSet } from "../../../tree/draw/weapon-sets";
import type { Point, Size, ViewTransform } from "../../../tree/tree-geometry";
import type { TreeArcView, TreeGraphView, TreeNodeView } from "../../../backend/types";
import { arcIndex, arcKey, arcSweep, project } from "../../../tree/tree-geometry";
import type { ConnectorState } from "./connector-art";
import type { SpecCompareOverlay } from "../../../tree/draw/refund";
import type { TreeSprites } from "../sprite-art";
import type { WeaponSetNodes } from "../../../tree/draw/weapon-sets";
import { connectorState } from "./connector-art";
import { drawConnectorSprite } from "./connector-draw";
import { isEdgeVisible } from "../../../tree/draw/edge-cull";

/** The colors used for fallback and overlay edge strokes. */
interface EdgeColors {
  readonly allocatedEdge: string;
  readonly edge: string;
  readonly path: string;
}

/** The slice of tree draw state needed to render edges and connectors. */
interface EdgeDrawState {
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  readonly path: ReadonlySet<number>;
  readonly pathStart: number | undefined;
  readonly refund?: ReadonlySet<number> | undefined;
  readonly specCompare?: SpecCompareOverlay | undefined;
  readonly weaponSets?: WeaponSetNodes | undefined;
  readonly sprites?: TreeSprites | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

interface QueuedConnector {
  readonly ends: { readonly from: Point; readonly to: Point };
  readonly arc: TreeArcView | undefined;
  readonly ascendancy: boolean;
  readonly state: ConnectorState;
}

interface EdgeBuckets {
  readonly lit: Path2D;
  readonly plain: Path2D;
  readonly preview: Path2D;
  readonly set1: Path2D;
  readonly set2: Path2D;
  readonly sprites: Readonly<Record<ConnectorState, QueuedConnector[]>>;
}

/** Adds the edge as a straight line, or as an arc of the orbit when `arc` is set. */
function addSegment(
  path: Path2D,
  ends: { readonly from: Point; readonly to: Point },
  arc: TreeArcView | undefined,
  view: ViewTransform,
): void {
  const { from, to } = ends;
  path.moveTo(from.x, from.y);
  if (arc === undefined) {
    path.lineTo(to.x, to.y);
    return;
  }
  const center = project(view, arc);
  const sweep = arcSweep(center, from, to);
  path.arc(
    center.x,
    center.y,
    arc.radius * view.scale,
    sweep.startAngle,
    sweep.endAngle,
    sweep.anticlockwise,
  );
}

/** The edge that joins the path to the allocated nodes. Other edges of the start do not count. */
function joinsPathStart(state: EdgeDrawState, from: number, to: number): boolean {
  const { allocated, pathStart } = state;
  return (
    pathStart !== undefined &&
    ((from === pathStart && allocated.has(to)) || (to === pathStart && allocated.has(from)))
  );
}

function isCompareEdge(compare: SpecCompareOverlay | undefined, from: number, to: number): boolean {
  if (compare === undefined) {
    return false;
  }
  return (
    compare.addedNodes.has(from) ||
    compare.addedNodes.has(to) ||
    compare.removedNodes.has(from) ||
    compare.removedNodes.has(to)
  );
}

function isRefundEdge(state: EdgeDrawState, from: number, to: number): boolean {
  const { allocated, refund } = state;
  return (
    refund !== undefined &&
    allocated.has(from) &&
    allocated.has(to) &&
    (refund.has(from) || refund.has(to))
  );
}

type OverlayKind = "preview" | "set1" | "set2" | undefined;

function overlayKind(state: EdgeDrawState, from: number, to: number, joined: boolean): OverlayKind {
  if (
    (state.path.has(from) && state.path.has(to)) ||
    (!joined && joinsPathStart(state, from, to))
  ) {
    return "preview";
  }
  if (state.allocated.has(from) && state.allocated.has(to)) {
    const set = edgeWeaponSet(state.weaponSets ?? NO_WEAPON_SETS, from, to);
    if (set !== undefined) {
      return `set${set}`;
    }
  }
  return undefined;
}

function mustStrokeEdge(state: EdgeDrawState, fromId: number, toId: number): boolean {
  return (
    state.sprites === undefined ||
    isRefundEdge(state, fromId, toId) ||
    isCompareEdge(state.specCompare, fromId, toId)
  );
}

function fallbackPathFor(buckets: EdgeBuckets, state: ConnectorState): Path2D {
  if (state === "Active") {
    return buckets.lit;
  }
  return buckets.plain;
}

function routeStandardEdge(
  buckets: EdgeBuckets,
  state: EdgeDrawState,
  edge: {
    readonly from: TreeNodeView;
    readonly to: TreeNodeView;
    readonly ends: { readonly from: Point; readonly to: Point };
    readonly arc: TreeArcView | undefined;
  },
): void {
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
    ascendancy: edge.from.ascendancy || edge.to.ascendancy,
    ends: edge.ends,
    state: connState,
  });
}

function placeVisibleEdge(
  buckets: EdgeBuckets,
  state: EdgeDrawState,
  edge: {
    readonly from: TreeNodeView;
    readonly to: TreeNodeView;
    readonly ends: { readonly from: Point; readonly to: Point };
    readonly arc: TreeArcView | undefined;
    readonly joined: boolean;
  },
): void {
  const overlay = overlayKind(state, edge.from.id, edge.to.id, edge.joined);
  if (overlay === undefined) {
    routeStandardEdge(buckets, state, edge);
    return;
  }
  if (overlay === "preview" && !mustStrokeEdge(state, edge.from.id, edge.to.id)) {
    buckets.sprites.Intermediate.push({
      arc: edge.arc,
      ascendancy: edge.from.ascendancy || edge.to.ascendancy,
      ends: edge.ends,
      state: "Intermediate",
    });
    return;
  }
  addSegment(buckets[overlay], edge.ends, edge.arc, state.view);
}

function addEdge(
  buckets: EdgeBuckets,
  state: EdgeDrawState,
  arcs: ReadonlyMap<number, TreeArcView>,
  edge: readonly [number, number],
  joined: boolean,
): boolean {
  const from = state.nodeById.get(edge[0]);
  const to = state.nodeById.get(edge[1]);
  if (from === undefined || to === undefined) {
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

function collectEdges(state: EdgeDrawState): EdgeBuckets {
  const buckets: EdgeBuckets = {
    lit: new Path2D(),
    plain: new Path2D(),
    preview: new Path2D(),
    set1: new Path2D(),
    set2: new Path2D(),
    sprites: { Active: [], Intermediate: [], Normal: [] },
  };
  const arcs = arcIndex(state.graph);
  let joined = false;
  for (const edge of state.graph.edges) {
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
  sprites: TreeSprites | undefined,
  items: readonly QueuedConnector[],
  fallback: { readonly path: Path2D; readonly view: ViewTransform },
): void {
  if (sprites === undefined) {
    return;
  }
  for (const item of items) {
    const drawn = drawConnectorSprite(ctx, sprites, {
      arc: item.arc,
      ascendancy: item.ascendancy,
      ends: item.ends,
      state: item.state,
      view: fallback.view,
    });
    if (!drawn) {
      addSegment(fallback.path, item.ends, item.arc, fallback.view);
    }
  }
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
  const buckets = collectEdges(state);
  const { sprites, view } = state;
  flushSpriteLayer(ctx, sprites, buckets.sprites.Normal, { path: buckets.plain, view });
  strokePath(ctx, buckets.plain, colors.edge, 1);
  flushSpriteLayer(ctx, sprites, buckets.sprites.Active, { path: buckets.lit, view });
  strokePath(ctx, buckets.lit, colors.allocatedEdge, 2.5);
  strokePath(ctx, buckets.set1, WEAPON_SET_COLORS[1].edge, 2.5);
  strokePath(ctx, buckets.set2, WEAPON_SET_COLORS[2].edge, 2.5);
  flushSpriteLayer(ctx, sprites, buckets.sprites.Intermediate, { path: buckets.preview, view });
  strokePath(ctx, buckets.preview, colors.path, 3);
}

export { drawTreeEdges };
