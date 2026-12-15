// Canvas transforms read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and geometry structs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { croppedCopy, drawMipImage } from "./connector-mip";
import type { ArtImage } from "./connector-mip";
import type { ConnectorAsset } from "./connector-art";
import type { DrawnAsset } from "./tinted-asset";
import type { Point } from "../../../tree/tree-geometry";
import type { Tint } from "../tint";
import { drawAsset } from "./tinted-asset";
import { drawTinted } from "../tint";

/** The length of a straight connector, the size of its tiles, and its thickness, in pixels. */
interface TileDims {
  readonly length: number;
  readonly thickness: number;
  readonly tileWidth: number;
}

/** Keeps connector lines visible at extreme full-tree zoom-out scales. */
const MIN_LINE_PX = 0.75;

/**
 * Draws the tiles of a zoomed-out straight connector, each whole: the last tile is squeezed
 * instead of cut. The connector is then a few pixels thick, and the squeeze does not show.
 */
function drawSmallTiles(ctx: CanvasRenderingContext2D, tile: ArtImage, dims: TileDims): void {
  for (let drawn = 0; drawn < dims.length; drawn += dims.tileWidth) {
    const segWidth = Math.min(dims.tileWidth, dims.length - drawn);
    ctx.drawImage(tile, drawn, -dims.thickness / 2, segWidth, dims.thickness);
  }
}

/** Draws the tiles of a straight connector from its art, the last tile cut to fit. */
function drawCutTiles(ctx: CanvasRenderingContext2D, asset: DrawnAsset, dims: TileDims): void {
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

function drawStraightTiles(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
  dims: TileDims & { readonly tint: Tint | undefined },
): void {
  const { tint } = dims;
  const size = { dh: dims.thickness, dw: dims.tileWidth };
  const tile = croppedCopy(
    asset.image,
    { sh: asset.sh, sw: asset.sw, sx: asset.sx, sy: asset.sy },
    { ...size, dx: 0, dy: 0 },
  );
  if (tile === undefined) {
    drawAsset(ctx, { asset, size, tint }, (each) => {
      drawCutTiles(ctx, each, dims);
    });
    return;
  }
  const whole = { sh: tile.height, sw: tile.width, sx: 0, sy: 0 };
  drawTinted(ctx, { image: tile, rect: whole, tint }, (image) => {
    drawSmallTiles(ctx, image, dims);
  });
}

/** Draws a straight connector sprite rotated and tiled along the projected edge. */
function drawStraightConnector(
  ctx: CanvasRenderingContext2D,
  asset: ConnectorAsset,
  geom: {
    readonly ends: { readonly from: Point; readonly to: Point };
    readonly scale: number;
    readonly tint: Tint | undefined;
  },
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
    tint: geom.tint,
  });
  ctx.restore();
}

export { drawStraightConnector };
