// Color channels, ring sizes, and the full circle read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE_RADIUS, isOffscreen, project } from "../tree-geometry";
import type { NodePowerResult, TreeNodeKind, TreeNodeView } from "../../backend/types";
import type { Point, Size, ViewTransform } from "../tree-geometry";

type Rgb = readonly [number, number, number];

/** Ends and center of the diverging scale. Zero has its own neutral color. */
const POWER_COLORS = {
  negative: "#e5484d",
  neutral: "#b8bec9",
  positive: "#3fd07a",
} as const;

/** Peak channel colors of the dual Offence / Defence heatmap, matching upstream RED/BLUE theme. */
const DUAL_POWER_COLORS = {
  both: "rgb(255, 185, 255)",
  defence: "rgb(0, 92, 255)",
  offence: "rgb(255, 92, 0)",
} as const;

const DUAL_CHANNEL_BOOST = 1.5;
const DUAL_MIX_THRESHOLD = 0.5;
const MAX_RGB_CHANNEL = 255;

const NEGATIVE: Rgb = [229, 72, 77];
const NEUTRAL: Rgb = [184, 190, 201];
const POSITIVE: Rgb = [63, 208, 122];
/** Share of the end color for the smallest non-zero delta, so it differs from zero. */
const MIN_STRENGTH = 0.35;
/** The ring of the node that a power report row focused. It draws outside a search ring. */
const FOCUS_COLOR = "#ff4fd8";
const FOCUS_RING_GAP = 14;
const MIN_FOCUS_RING_RADIUS = 15;
const FOCUS_GLOW = 10;
const POWER_RING_GAP = 6;
const POWER_RING_WIDTH = 3;
const MIN_DRAW_RADIUS = 1.5;

function mix(from: Rgb, to: Rgb, share: number): string {
  const channels = from.map((value, index) =>
    Math.round(value + ((to[index] ?? value) - value) * share),
  );
  return `rgb(${channels.join(", ")})`;
}

/**
 * The color of a delta on a scale symmetric about zero: red below, neutral at zero, and green
 * above. `undefined` for a delta that is not finite.
 */
function powerColor(delta: number, maxAbsDelta: number): string | undefined {
  if (!Number.isFinite(delta) || !Number.isFinite(maxAbsDelta)) {
    return undefined;
  }
  if (delta === 0 || maxAbsDelta <= 0) {
    return POWER_COLORS.neutral;
  }
  const strength = MIN_STRENGTH + (1 - MIN_STRENGTH) * Math.min(1, Math.abs(delta) / maxAbsDelta);
  if (delta > 0) {
    return mix(NEUTRAL, POSITIVE, strength);
  }
  return mix(NEUTRAL, NEGATIVE, strength);
}

/**
 * The ring color of each node with a finite score. The scale ends at the largest finite absolute
 * score.
 */
function powerColors(scores: ReadonlyMap<number, number>): ReadonlyMap<number, string> {
  const maxAbs = Math.max(
    0,
    ...[...scores.values()]
      .map((score) => Math.abs(score))
      .filter((score) => Number.isFinite(score)),
  );
  const colors = new Map<number, string>();
  for (const [id, score] of scores) {
    const color = powerColor(score, maxAbs);
    if (color !== undefined) {
      colors.set(id, color);
    }
  }
  return colors;
}

function clampUnit(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function dualChannel(score: number, maxScore: number): number {
  if (score <= 0 || maxScore <= 0) {
    return 0;
  }
  return Math.sqrt((score / maxScore) * DUAL_CHANNEL_BOOST);
}

function formatDualRgb(red: number, blue: number): string {
  const green =
    (Math.max(red - DUAL_MIX_THRESHOLD, 0) + Math.max(blue - DUAL_MIX_THRESHOLD, 0)) / 2;
  const redByte = Math.round(clampUnit(red) * MAX_RGB_CHANNEL);
  const greenByte = Math.round(clampUnit(green) * MAX_RGB_CHANNEL);
  const blueByte = Math.round(clampUnit(blue) * MAX_RGB_CHANNEL);
  return `rgb(${redByte}, ${greenByte}, ${blueByte})`;
}

/**
 * Dual-channel Offence (red) / Defence (blue) heatmap color following upstream PoB's RED/BLUE
 * formula. Pure offence glows red, pure defence glows blue, and combined gains glow magenta.
 */
function dualPowerColor(
  offence: number,
  defence: number,
  max: { readonly offence: number; readonly defence: number },
): string | undefined {
  if (
    !Number.isFinite(offence) ||
    !Number.isFinite(defence) ||
    !Number.isFinite(max.offence) ||
    !Number.isFinite(max.defence)
  ) {
    return undefined;
  }
  const red = dualChannel(offence, max.offence);
  const blue = dualChannel(defence, max.defence);
  if (red === 0 && blue === 0) {
    return undefined;
  }
  return formatDualRgb(red, blue);
}

/** The largest positive value of `scores`, or `0`. */
function positiveMax(scores: ReadonlyMap<number, number>): number {
  return Math.max(0, ...[...scores.values()].filter((score) => Number.isFinite(score)));
}

/** Dual Offence (red) / Defence (blue) ring colors for every node with a positive gain. */
function dualPowerColors(
  offence: ReadonlyMap<number, number>,
  defence: ReadonlyMap<number, number>,
): ReadonlyMap<number, string> {
  const max = { defence: positiveMax(defence), offence: positiveMax(offence) };
  const colors = new Map<number, string>();
  for (const id of new Set([...offence.keys(), ...defence.keys()])) {
    const color = dualPowerColor(
      Math.max(0, offence.get(id) ?? 0),
      Math.max(0, defence.get(id) ?? 0),
      max,
    );
    if (color !== undefined) {
      colors.set(id, color);
    }
  }
  return colors;
}

/** Keeps the largest `value` of each node: a mastery shows its best effect. */
function keepMax(scores: Map<number, number>, id: number, value: number): void {
  scores.set(id, Math.max(scores.get(id) ?? Number.NEGATIVE_INFINITY, value));
}

/**
 * The heatmap ring color of each unallocated node of `result`. A single stat uses a diverging
 * scale, and Offence/Defence blends the two channels as upstream does.
 */
function heatmapColors(result: NodePowerResult | undefined): ReadonlyMap<number, string> {
  const power = new Map<number, number>();
  const defence = new Map<number, number>();
  for (const entry of result?.entries ?? []) {
    if (!entry.allocated) {
      keepMax(power, entry.node_id, entry.power);
      if (entry.defence !== null) {
        keepMax(defence, entry.node_id, entry.defence);
      }
    }
  }
  if (result?.request.metric.kind === "offence_defence") {
    return dualPowerColors(power, defence);
  }
  return powerColors(power);
}

interface PowerDrawState {
  /** Ring radii by node kind, in tree units. `NODE_RADIUS` when absent; larger for sprites. */
  readonly nodeRadii?: Readonly<Record<TreeNodeKind, number>> | undefined;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  /** The ring color of each candidate node. */
  readonly power?: ReadonlyMap<number, string> | undefined;
  /** The node that a power report row focused. */
  readonly focusedId?: number | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

function drawPowerRing(
  ctx: CanvasRenderingContext2D,
  state: PowerDrawState,
  ring: { readonly node: TreeNodeView; readonly color: string },
): void {
  const { node, color } = ring;
  const center = project(state.view, node);
  const radius =
    Math.max(MIN_DRAW_RADIUS, (state.nodeRadii ?? NODE_RADIUS)[node.kind] * state.view.scale) +
    POWER_RING_GAP;
  if (!isOffscreen(center, radius, state.size)) {
    ctx.strokeStyle = color;
    ctx.beginPath();
    ctx.arc(center.x, center.y, radius, 0, Math.PI * 2);
    ctx.stroke();
  }
}

/** Draws a ring outside each unallocated candidate node. Allocated nodes keep their look. */
function drawPowerRings(ctx: CanvasRenderingContext2D, state: PowerDrawState): void {
  if (state.power === undefined || state.power.size === 0) {
    return;
  }
  ctx.save();
  ctx.lineWidth = POWER_RING_WIDTH;
  for (const [id, color] of state.power) {
    const node = state.nodeById.get(id);
    if (node !== undefined && !state.allocated.has(id)) {
      drawPowerRing(ctx, state, { color, node });
    }
  }
  ctx.restore();
}

/** The center and radius of the focus ring. `undefined` without a visible focused node. */
function focusRing(
  state: PowerDrawState,
): { readonly center: Point; readonly radius: number } | undefined {
  const node = state.nodeById.get(state.focusedId ?? Number.NaN);
  if (node === undefined) {
    return undefined;
  }
  const center = project(state.view, node);
  const radius = Math.max(
    MIN_FOCUS_RING_RADIUS,
    (state.nodeRadii ?? NODE_RADIUS)[node.kind] * state.view.scale + FOCUS_RING_GAP,
  );
  if (isOffscreen(center, radius, state.size)) {
    return undefined;
  }
  return { center, radius };
}

/** Draws the focus ring of the node that a power report row focused, above all other rings. */
function drawPowerFocus(ctx: CanvasRenderingContext2D, state: PowerDrawState): void {
  const ring = focusRing(state);
  if (ring === undefined) {
    return;
  }
  ctx.save();
  Object.assign(ctx, {
    lineWidth: POWER_RING_WIDTH,
    shadowBlur: FOCUS_GLOW,
    shadowColor: FOCUS_COLOR,
    strokeStyle: FOCUS_COLOR,
  });
  ctx.beginPath();
  ctx.arc(ring.center.x, ring.center.y, ring.radius, 0, Math.PI * 2);
  ctx.stroke();
  ctx.restore();
}

export {
  DUAL_POWER_COLORS,
  FOCUS_COLOR,
  POWER_COLORS,
  drawPowerFocus,
  drawPowerRings,
  dualPowerColor,
  dualPowerColors,
  heatmapColors,
  powerColor,
  powerColors,
};
