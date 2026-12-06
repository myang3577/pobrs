// Canvas helpers take context/geometry/style, magic numbers, and mutable canvas types.
/* oxlint-disable eslint/max-params, eslint/no-magic-numbers */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { FRAME_COLORS, paintNodeFrame } from "./node-frames";
import { NODE_RADIUS, arcIndex, arcKey, arcSweep, isOffscreen, project } from "../tree-geometry";
import {
  NO_WEAPON_SETS,
  WEAPON_SET_COLORS,
  edgeWeaponSet,
  weaponSetOf,
  weaponSetStyle,
} from "./weapon-sets";
import type { Point, ViewTransform } from "../tree-geometry";
import type { TreeArcView, TreeGraphView, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { activeAscendancies, ascendancyLabels, drawAscendancyLabels } from "./ascendancy-labels";
import { drawJewelRings, jewelRings } from "./jewel-radius";
import { drawPowerFocus, drawPowerRings } from "./node-power";
import { drawRefundNodes, drawSpecCompare } from "./refund";
import type { AnnotationDrawState } from "./annotations";
import type { JewelRingState } from "./jewel-radius";
import type { NodeStyle } from "./node-frames";
import type { SpecCompareOverlay } from "./refund";
import type { WeaponSetNodes } from "./weapon-sets";
import { drawAnnotations } from "./annotations";
import { isEdgeVisible } from "./edge-cull";

const COLORS = {
  allocatedEdge: "#e8b84a",
  allocatedNode: "#ffd870",
  background: "#101216",
  edge: "#3a3f4b",
  hover: "#ffffff",
  match: "#ffb000",
  matchCurrent: "#ff5a36",
  path: "#4fd8eb",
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
/** Smallest radius of a search ring, so matches stay visible when the tree is zoomed out. */
const MIN_MATCH_RING_RADIUS = 7;
const MATCH_RING_GAP = 4;
const MATCH_GLOW = 10;

interface DrawState extends AnnotationDrawState, JewelRingState {
  readonly graph: TreeGraphView;
  readonly allocated: ReadonlySet<number>;
  readonly matches: ReadonlySet<number>;
  readonly currentMatchId?: number | undefined;
  /** The unallocated nodes of the previewed path. */
  readonly path: ReadonlySet<number>;
  /** The first node of the path. It is next to an allocated node. */
  readonly pathStart: number | undefined;
  /** Allocated nodes that will be refunded if the hovered node is unallocated. */
  readonly refund?: ReadonlySet<number> | undefined;
  /** Nodes differing between the active spec and a compared spec. */
  readonly specCompare?: SpecCompareOverlay | undefined;
  /** The power heatmap ring color of each candidate node. */
  readonly power?: ReadonlyMap<number, string> | undefined;
  /** The node that a power report row focused. */
  readonly focusedId?: number | undefined;
  /** The nodes of weapon set 1 and 2. Their allocated edges and nodes draw in set colors. */
  readonly weaponSets?: WeaponSetNodes | undefined;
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

interface EdgePaths {
  readonly lit: Path2D;
  readonly plain: Path2D;
  readonly preview: Path2D;
  readonly set1: Path2D;
  readonly set2: Path2D;
}

/** The edge that joins the path to the allocated nodes. Other edges of the start do not count. */
function joinsPathStart(state: DrawState, from: number, to: number): boolean {
  const { allocated, pathStart } = state;
  return (
    pathStart !== undefined &&
    ((from === pathStart && allocated.has(to)) || (to === pathStart && allocated.has(from)))
  );
}

function edgeKind(state: DrawState, from: number, to: number, joined: boolean): keyof EdgePaths {
  if (
    (state.path.has(from) && state.path.has(to)) ||
    (!joined && joinsPathStart(state, from, to))
  ) {
    return "preview";
  }
  if (state.allocated.has(from) && state.allocated.has(to)) {
    const set = edgeWeaponSet(state.weaponSets ?? NO_WEAPON_SETS, from, to);
    if (set === undefined) {
      return "lit";
    }
    return `set${set}`;
  }
  return "plain";
}

/** Adds the edge to the paths. Returns whether the path preview has joined the allocation. */
function addEdge(
  paths: EdgePaths,
  state: DrawState,
  arcs: ReadonlyMap<number, TreeArcView>,
  edge: readonly [number, number],
  joined: boolean,
): boolean {
  const [from, to] = edge;
  const start = state.nodeById.get(from);
  const end = state.nodeById.get(to);
  if (start === undefined || end === undefined) {
    return joined;
  }
  const ends = { from: project(state.view, start), to: project(state.view, end) };
  const arc = arcs.get(arcKey(from, to));
  // An edge off the canvas still counts for the join, as the edges after it depend on it.
  if (isEdgeVisible(ends, arc, state.view, state.size)) {
    addSegment(paths[edgeKind(state, from, to, joined)], ends, arc, state.view);
  }
  return joined || joinsPathStart(state, from, to);
}

/** Splits the edges into the ones of the path preview, between allocated nodes, and the rest. */
function collectEdges(state: DrawState): EdgePaths {
  const paths = {
    lit: new Path2D(),
    plain: new Path2D(),
    preview: new Path2D(),
    set1: new Path2D(),
    set2: new Path2D(),
  };
  const arcs = arcIndex(state.graph);
  let joined = false;
  for (const edge of state.graph.edges) {
    joined = addEdge(paths, state, arcs, edge, joined);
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

function nodeStyle(state: DrawState, node: TreeNodeView): NodeStyle {
  const gap = COLORS.background;
  if (state.path.has(node.id)) {
    return { fill: COLORS.path, frame: COLORS.path, gap };
  }
  const set = weaponSetOf(state.weaponSets ?? NO_WEAPON_SETS, node.id);
  if (set !== undefined && state.allocated.has(node.id)) {
    return weaponSetStyle(set, gap);
  }
  if (state.allocated.has(node.id)) {
    return { fill: COLORS.allocatedNode, frame: COLORS.allocatedEdge, gap };
  }
  return { fill: KIND_COLORS[node.kind], frame: FRAME_COLORS[node.kind], gap };
}

function paintNode(
  ctx: CanvasRenderingContext2D,
  state: DrawState,
  node: TreeNodeView,
  disc: { center: Point; radius: number },
): void {
  const { center, radius } = disc;
  let drawn = radius;
  if (state.path.has(node.id) || state.allocated.has(node.id)) {
    drawn *= ALLOCATED_GROWTH;
  }
  paintNodeFrame(ctx, node.kind, { center, radius: drawn }, nodeStyle(state, node));
  if (state.path.has(node.id)) {
    ring(ctx, center, radius + 3, COLORS.path);
  }
  if (state.hoverId === node.id) {
    ring(ctx, center, radius + 3, COLORS.hover);
  }
}

function drawMatchRing(ctx: CanvasRenderingContext2D, state: DrawState, node: TreeNodeView): void {
  const center = project(state.view, node);
  const radius = Math.max(
    MIN_MATCH_RING_RADIUS,
    NODE_RADIUS[node.kind] * state.view.scale + MATCH_RING_GAP,
  );
  if (isOffscreen(center, radius, state.size)) {
    return;
  }
  ctx.shadowColor = COLORS.match;
  ring(ctx, center, radius, COLORS.match);
  if (node.id === state.currentMatchId) {
    ring(ctx, center, radius + MATCH_RING_GAP, COLORS.matchCurrent);
  }
}

/** Rings of the search matches. They draw above all nodes. */
function drawMatches(ctx: CanvasRenderingContext2D, state: DrawState): void {
  ctx.save();
  ctx.shadowBlur = MATCH_GLOW;
  for (const id of state.matches) {
    const node = state.nodeById.get(id);
    if (node !== undefined) {
      drawMatchRing(ctx, state, node);
    }
  }
  ctx.restore();
}

function drawNode(ctx: CanvasRenderingContext2D, state: DrawState, node: TreeNodeView): void {
  const center = project(state.view, node);
  const radius = Math.max(MIN_DRAW_RADIUS, NODE_RADIUS[node.kind] * state.view.scale);
  if (!isOffscreen(center, radius, state.size)) {
    paintNode(ctx, state, node, { center, radius });
  }
}

/** Draws the edges, then the jewel rings under the nodes. */
function drawBackdrop(ctx: CanvasRenderingContext2D, state: DrawState): void {
  const edges = collectEdges(state);
  strokePath(ctx, edges.plain, COLORS.edge, 1);
  strokePath(ctx, edges.lit, COLORS.allocatedEdge, 2.5);
  strokePath(ctx, edges.set1, WEAPON_SET_COLORS[1].edge, 2.5);
  strokePath(ctx, edges.set2, WEAPON_SET_COLORS[2].edge, 2.5);
  strokePath(ctx, edges.preview, COLORS.path, 3);
  const active = activeAscendancies(state.allocated, state.nodeById);
  drawAscendancyLabels(ctx, ascendancyLabels(state.graph.nodes, active), state.view, state.size);
  drawJewelRings(ctx, jewelRings(state), state.nodeById, state.view, state.size);
}

function drawOverlays(ctx: CanvasRenderingContext2D, state: DrawState): void {
  drawAnnotations(ctx, state);
  drawPowerRings(ctx, state);
  drawSpecCompare(ctx, state);
  drawRefundNodes(ctx, state);
  drawMatches(ctx, state);
  drawPowerFocus(ctx, state);
}

/** Draws the tree. The context origin is the top-left corner of the canvas, in CSS pixels. */
function drawTree(ctx: CanvasRenderingContext2D, state: DrawState): void {
  ctx.fillStyle = COLORS.background;
  ctx.fillRect(0, 0, state.size.width, state.size.height);
  drawBackdrop(ctx, state);
  for (const node of state.graph.nodes) {
    drawNode(ctx, state, node);
  }
  drawOverlays(ctx, state);
}

export { COLORS, KIND_COLORS, drawTree };
