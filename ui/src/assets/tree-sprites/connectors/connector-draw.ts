// Canvas transforms, angles, and band limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and geometry structs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point, ViewTransform } from "../../../tree/tree-geometry";
import { arcSweep, project } from "../../../tree/tree-geometry";
import { clipWedge, drawCachedWedge } from "./connector-wedge";
import { drawMipImage, refreshDeviceRatio } from "./connector-mip";
import { orbitConnectorAsset, orbitIndexForRadius, straightConnectorAsset } from "./connector-art";
import type { ConnectorState } from "./connector-art";
import type { DrawnAsset } from "./tinted-asset";
import type { Tint } from "../tint";
import type { TreeArcView } from "../../../backend/types";
import type { TreeSprites } from "../sprite-art";
import { drawAsset } from "./tinted-asset";
import { drawStraightConnector } from "./connector-straight";

/** Clockwise angular span of one orbit connector quad, at most a quarter circle. */
interface ArcSegment {
  readonly startAngle: number;
  readonly endAngle: number;
}

/** Projected edge endpoints and optional orbit metadata for drawing one connector sprite. */
interface ConnectorDrawInput {
  readonly ends: { readonly from: Point; readonly to: Point };
  readonly arc: TreeArcView | undefined;
  readonly state: ConnectorState;
  /** The `PoE` 2 connector art name of the edge. */
  readonly art: string;
  /** The upstream tint of the connector. Untinted when absent. */
  readonly tint?: Tint | undefined;
  readonly view: ViewTransform;
}

const QUARTER_TURN = Math.PI / 2;
/**
 * Both `PoE` 1 and `PoE` 2 orbit quadrant textures place the group center at the bottom-right
 * corner `(w, h)`, so the raw 90-degree arc runs clockwise from West (`PI`) to North (`1.5 * PI`),
 * centered at `1.25 * PI`.
 */
const SPRITE_MID_ANGLE = Math.PI * 1.25;
/**
 * Minimum inner radial margin (tree units) for annular orbit clipping. Isolates concentric arcs
 * packed into `PoE` 1 `line-3.png` while preserving full stroke thickness on `PoE` 2 orbit ONGs.
 */
const MIN_ORBIT_HALF_BAND = 20;

function clockwiseSpan(center: Point, from: Point, to: Point): ArcSegment {
  const sweep = arcSweep(center, from, to);
  if (sweep.anticlockwise) {
    return { endAngle: sweep.startAngle, startAngle: sweep.endAngle };
  }
  return { endAngle: sweep.endAngle, startAngle: sweep.startAngle };
}

/**
 * Splits the shorter orbit arc between `from` and `to` around `center` into one or two clockwise
 * segments of at most 90 degrees, matching upstream quadrant orbit art.
 */
function arcSegments(center: Point, from: Point, to: Point): readonly ArcSegment[] {
  const span = clockwiseSpan(center, from, to);
  const delta = span.endAngle - span.startAngle;
  if (delta <= 0) {
    return [];
  }
  if (delta <= QUARTER_TURN) {
    return [span];
  }
  const mid = span.startAngle + delta / 2;
  return [
    { endAngle: mid, startAngle: span.startAngle },
    { endAngle: span.endAngle, startAngle: mid },
  ];
}

/** Rotation in radians that aligns the quadrant sprite midpoint with `segment`. */
function orbitRotationForSegment(segment: ArcSegment): number {
  return (segment.startAngle + segment.endAngle) / 2 - SPRITE_MID_ANGLE;
}

function drawOrbitSegment(
  ctx: CanvasRenderingContext2D,
  asset: DrawnAsset,
  geom: {
    readonly center: Point;
    readonly innerR: number;
    readonly outerR: number;
    readonly segment: ArcSegment;
  },
): void {
  const { center, innerR, outerR, segment } = geom;
  const draw = {
    dest: { dh: outerR, dw: outerR, dx: -outerR, dy: -outerR },
    src: { sh: asset.sh, sw: asset.sw, sx: asset.sx, sy: asset.sy },
    wedge: {
      innerShare: innerR / outerR,
      middle: SPRITE_MID_ANGLE,
      span: segment.endAngle - segment.startAngle,
    },
  };
  ctx.save();
  ctx.translate(center.x, center.y);
  ctx.rotate(orbitRotationForSegment(segment));
  if (!drawCachedWedge(ctx, asset.image, draw)) {
    clipWedge(ctx, outerR, draw.wedge);
    drawMipImage(ctx, asset.image, draw.src, draw.dest);
  }
  ctx.restore();
}

/** Draws a curved orbit connector sprite clipped to the exact annular wedge between endpoints. */
function drawOrbitConnector(
  ctx: CanvasRenderingContext2D,
  asset: DrawnAsset,
  geom: {
    readonly center: Point;
    readonly ends: { readonly from: Point; readonly to: Point };
    readonly arcRadius: number;
    readonly scale: number;
  },
): void {
  const outerR = asset.worldWidth * geom.scale;
  if (outerR <= 0) {
    return;
  }
  const halfBand = Math.max(asset.worldWidth - geom.arcRadius, MIN_ORBIT_HALF_BAND);
  const innerR = Math.max(0, (geom.arcRadius - halfBand) * geom.scale);
  for (const segment of arcSegments(geom.center, geom.ends.from, geom.ends.to)) {
    drawOrbitSegment(ctx, asset, { center: geom.center, innerR, outerR, segment });
  }
}

function drawOrbitEdgeSprite(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  input: ConnectorDrawInput & { readonly arc: TreeArcView },
): boolean {
  const orbit = orbitIndexForRadius(sprites.game, input.arc.radius);
  if (orbit === undefined) {
    return false;
  }
  const asset = orbitConnectorAsset(sprites, {
    art: input.art,
    orbit,
    state: input.state,
  });
  if (asset === undefined) {
    return false;
  }
  const side = asset.worldWidth * input.view.scale;
  drawAsset(ctx, { asset, size: { dh: side, dw: side }, tint: input.tint }, (each) => {
    drawOrbitConnector(ctx, each, {
      arcRadius: input.arc.radius,
      center: project(input.view, input.arc),
      ends: input.ends,
      scale: input.view.scale,
    });
  });
  return true;
}

/** Prepares the connector draws of one pass over the edges. */
function beginConnectorPass(): void {
  refreshDeviceRatio();
}

/**
 * Draws a passive tree edge using its exported connector sprite when available.
 * Returns `false` when the sprite is missing or pending so the caller can fall back to strokes.
 */
function drawConnectorSprite(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  input: ConnectorDrawInput,
): boolean {
  if (input.arc !== undefined) {
    return drawOrbitEdgeSprite(ctx, sprites, { ...input, arc: input.arc });
  }
  const asset = straightConnectorAsset(sprites, input.state, input.art);
  if (asset === undefined) {
    return false;
  }
  drawStraightConnector(ctx, asset, {
    ends: input.ends,
    scale: input.view.scale,
    tint: input.tint,
  });
  return true;
}

export { arcSegments, beginConnectorPass, drawConnectorSprite, orbitRotationForSegment };
