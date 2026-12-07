// Canvas transforms, angles, and band limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and geometry structs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConnectorAsset, ConnectorState } from "./connector-art";
import type { Point, ViewTransform } from "../../../tree/tree-geometry";
import { arcSweep, project } from "../../../tree/tree-geometry";
import { orbitConnectorAsset, orbitIndexForRadius, straightConnectorAsset } from "./connector-art";
import type { TreeArcView } from "../../../backend/types";
import type { TreeSprites } from "../sprite-art";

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
  readonly ascendancy: boolean;
  readonly view: ViewTransform;
}

const QUARTER_TURN = Math.PI / 2;
/**
 * Both `PoE` 1 and `PoE` 2 orbit quadrant textures place the group center at the bottom-right
 * corner `(w, h)`, so the raw 90-degree arc runs clockwise from West (`PI`) to North (`1.5 * PI`),
 * centered at `1.25 * PI`.
 */
const SPRITE_MID_ANGLE = Math.PI * 1.25;
/** Keeps connector lines visible at extreme full-tree zoom-out scales. */
const MIN_LINE_PX = 0.75;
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

function drawStraightTiles(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
  dims: { readonly length: number; readonly thickness: number; readonly tileWidth: number },
): void {
  let drawn = 0;
  while (drawn < dims.length) {
    const segWidth = Math.min(dims.tileWidth, dims.length - drawn);
    const srcWidth = Math.max(1, asset.sw * (segWidth / dims.tileWidth));
    ctx.drawImage(
      asset.image,
      asset.sx,
      asset.sy,
      srcWidth,
      asset.sh,
      drawn,
      -dims.thickness / 2,
      segWidth,
      dims.thickness,
    );
    drawn += segWidth;
  }
}

/** Draws a straight connector sprite rotated and tiled along the projected edge. */
function drawStraightConnector(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
  geom: { readonly ends: { readonly from: Point; readonly to: Point }; readonly scale: number },
): void {
  const { from, to } = geom.ends;
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  const tileWidth = asset.worldWidth * geom.scale;
  if (length <= 0 || tileWidth <= 0) {
    return;
  }
  ctx.save();
  ctx.translate(from.x, from.y);
  ctx.rotate(Math.atan2(to.y - from.y, to.x - from.x));
  drawStraightTiles(ctx, asset, {
    length,
    thickness: Math.max(MIN_LINE_PX, asset.worldHeight * geom.scale),
    tileWidth,
  });
  ctx.restore();
}

function clipAnnularWedge(
  ctx: CanvasRenderingContext2D,
  wedge: { readonly innerR: number; readonly outerR: number; readonly segment: ArcSegment },
): void {
  const { innerR, outerR, segment } = wedge;
  ctx.beginPath();
  ctx.arc(0, 0, outerR, segment.startAngle, segment.endAngle, false);
  ctx.arc(0, 0, innerR, segment.endAngle, segment.startAngle, true);
  ctx.closePath();
  ctx.clip();
}

function drawOrbitSegment(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
  geom: {
    readonly center: Point;
    readonly innerR: number;
    readonly outerR: number;
    readonly segment: ArcSegment;
  },
): void {
  const { center, innerR, outerR, segment } = geom;
  ctx.save();
  ctx.translate(center.x, center.y);
  clipAnnularWedge(ctx, { innerR, outerR, segment });
  ctx.rotate(orbitRotationForSegment(segment));
  ctx.drawImage(
    asset.image,
    asset.sx,
    asset.sy,
    asset.sw,
    asset.sh,
    -outerR,
    -outerR,
    outerR,
    outerR,
  );
  ctx.restore();
}

/** Draws a curved orbit connector sprite clipped to the exact annular wedge between endpoints. */
function drawOrbitConnector(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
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
    ascendancy: input.ascendancy,
    orbit,
    state: input.state,
  });
  if (asset === undefined) {
    return false;
  }
  drawOrbitConnector(ctx, asset, {
    arcRadius: input.arc.radius,
    center: project(input.view, input.arc),
    ends: input.ends,
    scale: input.view.scale,
  });
  return true;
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
  const asset = straightConnectorAsset(sprites, input.state, input.ascendancy);
  if (asset === undefined) {
    return false;
  }
  drawStraightConnector(ctx, asset, { ends: input.ends, scale: input.view.scale });
  return true;
}

export { arcSegments, drawConnectorSprite, orbitRotationForSegment };
