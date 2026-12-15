// Canvas transforms, angles, and band limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and geometry structs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConnectorAsset, ConnectorState } from "./connector-art";
import type { Point, ViewTransform } from "../../../tree/tree-geometry";
import { arcSweep, project } from "../../../tree/tree-geometry";
import { clipWedge, drawCachedWedge } from "./connector-wedge";
import { croppedCopy, drawMipImage, refreshDeviceRatio } from "./connector-mip";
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
  /** The `PoE` 2 connector art name of the edge. */
  readonly art: string;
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

/**
 * Draws the tiles of a zoomed-out straight connector, each whole: the last tile is squeezed
 * instead of cut. The connector is then a few pixels thick, and the squeeze does not show.
 */
function drawSmallTiles(
  ctx: CanvasRenderingContext2D,
  tile: HTMLCanvasElement,
  dims: { readonly length: number; readonly thickness: number; readonly tileWidth: number },
): void {
  for (let drawn = 0; drawn < dims.length; drawn += dims.tileWidth) {
    const segWidth = Math.min(dims.tileWidth, dims.length - drawn);
    ctx.drawImage(tile, drawn, -dims.thickness / 2, segWidth, dims.thickness);
  }
}

function drawStraightTiles(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
  dims: { readonly length: number; readonly thickness: number; readonly tileWidth: number },
): void {
  const tile = croppedCopy(
    asset.image,
    { sh: asset.sh, sw: asset.sw, sx: asset.sx, sy: asset.sy },
    { dh: dims.thickness, dw: dims.tileWidth, dx: 0, dy: 0 },
  );
  if (tile !== undefined) {
    drawSmallTiles(ctx, tile, dims);
    return;
  }
  let drawn = 0;
  while (drawn < dims.length) {
    const segWidth = Math.min(dims.tileWidth, dims.length - drawn);
    const srcWidth = Math.max(1, asset.sw * (segWidth / dims.tileWidth));
    drawMipImage(
      ctx,
      asset.image,
      { sh: asset.sh, sw: srcWidth, sx: asset.sx, sy: asset.sy },
      { dh: dims.thickness, dw: segWidth, dx: drawn, dy: -dims.thickness / 2 },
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
    art: input.art,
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
  drawStraightConnector(ctx, asset, { ends: input.ends, scale: input.view.scale });
  return true;
}

export { arcSegments, beginConnectorPass, drawConnectorSprite, orbitRotationForSegment };
