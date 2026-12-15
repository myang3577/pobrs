// Angles and sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and images are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CanvasRect, ImageRect, MipPart } from "./connector-mip";
import { MIN_CACHED_LEVEL, deviceRatio, mipPart, newCanvas } from "./connector-mip";

/** The part of an orbit sprite that one arc shows: an annular sector around the sprite middle. */
interface Wedge {
  /** The angle of the sector, in radians, at most a quarter circle. */
  readonly span: number;
  /** The angle of the sector middle in the sprite, around its bottom-right corner. */
  readonly middle: number;
  /** The inner radius of the sector, as a share of the sprite width. */
  readonly innerShare: number;
}

/**
 * Larger arcs draw with a clip. Few of them show, and a cached sector of each would hold a large
 * canvas.
 */
const MAX_CACHED_PX = 160;
/** Spans round to half a degree, so a few cached sectors serve each orbit. */
const SPAN_STEP = Math.PI / 360;
const SHARE_STEP = 100;

/** The sectors cut from each copy, by span and inner radius. `undefined` without a 2D canvas. */
const cut = new WeakMap<CanvasImageSource, Map<string, HTMLCanvasElement | undefined>>();

/** Clips to `wedge` of a sprite `radius` wide whose bottom-right corner is at the origin. */
function clipWedge(ctx: CanvasRenderingContext2D, radius: number, wedge: Wedge): void {
  const start = wedge.middle - wedge.span / 2;
  const end = wedge.middle + wedge.span / 2;
  ctx.beginPath();
  ctx.arc(0, 0, radius, start, end, false);
  ctx.arc(0, 0, radius * wedge.innerShare, end, start, true);
  ctx.closePath();
  ctx.clip();
}

/** A canvas with the sector `wedge` of the part alone. */
function cutWedge(part: MipPart, wedge: Wedge): HTMLCanvasElement | undefined {
  const made = newCanvas(Math.ceil(part.rect.sw), Math.ceil(part.rect.sh));
  if (made === undefined) {
    return undefined;
  }
  const { canvas, ctx } = made;
  const { height, width } = canvas;
  ctx.translate(width, height);
  clipWedge(ctx, width, wedge);
  const { rect, source } = part;
  ctx.drawImage(source, rect.sx, rect.sy, rect.sw, rect.sh, -width, -height, width, height);
  return canvas;
}

/** The cached sector of `part`, cut on first use. */
function wedgeOf(part: MipPart, wedge: Wedge): HTMLCanvasElement | undefined {
  const span = Math.round(wedge.span / SPAN_STEP) * SPAN_STEP;
  const innerShare = Math.round(wedge.innerShare * SHARE_STEP) / SHARE_STEP;
  const key = `${part.rect.sx},${part.rect.sy},${span},${innerShare}`;
  const byKey = cut.get(part.source) ?? new Map<string, HTMLCanvasElement | undefined>();
  cut.set(part.source, byKey);
  if (!byKey.has(key)) {
    byKey.set(key, cutWedge(part, { ...wedge, innerShare, span }));
  }
  return byKey.get(key);
}

/**
 * Draws the sector `wedge` of a part of an orbit sprite at `dest`, from a cached cut copy and
 * without a clip: thousands of clips stall `WebKit` canvases. Returns `false` when the arc draws
 * from the full art or large: the caller then clips.
 */
function drawCachedWedge(
  ctx: CanvasRenderingContext2D,
  image: HTMLImageElement,
  draw: { readonly src: ImageRect; readonly dest: CanvasRect; readonly wedge: Wedge },
): boolean {
  const part = mipPart(image, draw.src, draw.dest);
  const size = Math.max(Math.abs(draw.dest.dw), Math.abs(draw.dest.dh)) * deviceRatio();
  if (part.level < MIN_CACHED_LEVEL || size > MAX_CACHED_PX) {
    return false;
  }
  const canvas = wedgeOf(part, draw.wedge);
  if (canvas === undefined) {
    return false;
  }
  const { dest } = draw;
  ctx.drawImage(canvas, dest.dx, dest.dy, dest.dw, dest.dh);
  return true;
}

export { clipWedge, drawCachedWedge };
