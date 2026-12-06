// Color channels, ring sizes, and the full circle read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE_RADIUS, isOffscreen, project } from "../tree-geometry";
import type { NodePowerResult, TreeNodeView } from "../../backend/types";
import type { Size, ViewTransform } from "../tree-geometry";

type Rgb = readonly [number, number, number];

/** Ends and center of the diverging scale. Zero has its own neutral color. */
const POWER_COLORS = {
  negative: "#e5484d",
  neutral: "#b8bec9",
  positive: "#3fd07a",
} as const;

const NEGATIVE: Rgb = [229, 72, 77];
const NEUTRAL: Rgb = [184, 190, 201];
const POSITIVE: Rgb = [63, 208, 122];
/** Share of the end color for the smallest non-zero delta, so it differs from zero. */
const MIN_STRENGTH = 0.35;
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

/** The ring color of each node with a finite delta. Other nodes have no ring. */
function powerColors(result: NodePowerResult | undefined): ReadonlyMap<number, string> {
  const colors = new Map<number, string>();
  for (const entry of result?.entries ?? []) {
    const color = powerColor(entry.delta, result?.max_abs_delta ?? 0);
    if (color !== undefined) {
      colors.set(entry.node_id, color);
    }
  }
  return colors;
}

interface PowerDrawState {
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  /** The ring color of each candidate node. */
  readonly power?: ReadonlyMap<number, string> | undefined;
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
    Math.max(MIN_DRAW_RADIUS, NODE_RADIUS[node.kind] * state.view.scale) + POWER_RING_GAP;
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

export { POWER_COLORS, drawPowerRings, powerColor, powerColors };
