// `drawMipImage` takes the arguments of `drawImage`: the context, the image, and two rectangles.
/* oxlint-disable eslint/max-params */

// Zero, one, and pixel sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and images are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

/** Art to draw: a loaded image, or a canvas made from one, such as a smaller or tinted copy. */
type ArtImage = HTMLCanvasElement | HTMLImageElement;

/** A part of an image, in its pixels. */
interface ImageRect {
  readonly sx: number;
  readonly sy: number;
  readonly sw: number;
  readonly sh: number;
}

/** A place on the canvas, in CSS pixels. */
interface CanvasRect {
  readonly dx: number;
  readonly dy: number;
  readonly dw: number;
  readonly dh: number;
}

/** The part of an image to draw, from the copy of the level that the place needs. */
interface MipPart {
  /** 0 for the image itself, `n` for the copy at `1 / 2^n` of its size. */
  readonly level: number;
  readonly source: ArtImage;
  readonly rect: ImageRect;
}

/**
 * The smallest copy is 1/64 of the art. The art of a `PoE` 2 orbit is up to 1333 pixels wide, and
 * draws a few pixels wide when the tree is zoomed out.
 */
const MAX_LEVEL = 6;
const HALF = 2;

/**
 * A straight connector that draws from a smaller copy draws from a cached canvas of its own part:
 * `WebKit` copies the source of each partial canvas draw, which costs more than the draw.
 */
const MIN_CACHED_LEVEL = 1;

/** The smaller copies of each image: index `i` is `1 / 2^(i + 1)` of the image. */
const copies = new WeakMap<ArtImage, (HTMLCanvasElement | undefined)[]>();

/** The parts cut from each copy, by part. */
const crops = new WeakMap<CanvasImageSource, Map<string, HTMLCanvasElement | undefined>>();

/**
 * The device pixels for each CSS pixel, read once for each edge pass: a read for each connector
 * costs several milliseconds a frame in Chromium.
 */
const pixelRatio = { value: 1 };

/** Reads the device pixel ratio for the connectors that draw next. */
function refreshDeviceRatio(): void {
  pixelRatio.value = globalThis.devicePixelRatio ?? 1;
}

function deviceRatio(): number {
  return pixelRatio.value;
}

/** A canvas of `width` by `height` pixels and its context. Undefined without a 2D canvas. */
function newCanvas(
  width: number,
  height: number,
): { readonly canvas: HTMLCanvasElement; readonly ctx: CanvasRenderingContext2D } | undefined {
  if (typeof document === "undefined") {
    return undefined;
  }
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));
  const ctx = canvas.getContext("2d");
  if (ctx === null) {
    return undefined;
  }
  return { canvas, ctx };
}

/** The size of the art in pixels. */
function pixelSize(image: ArtImage): { readonly width: number; readonly height: number } {
  if ("naturalWidth" in image) {
    return { height: image.naturalHeight, width: image.naturalWidth };
  }
  return { height: image.height, width: image.width };
}

/** A copy of `source` at half of `size`. */
function halve(
  source: CanvasImageSource,
  size: { readonly width: number; readonly height: number },
): HTMLCanvasElement | undefined {
  const made = newCanvas(Math.ceil(size.width / HALF), Math.ceil(size.height / HALF));
  if (made === undefined) {
    return undefined;
  }
  made.ctx.imageSmoothingQuality = "high";
  made.ctx.drawImage(source, 0, 0, made.canvas.width, made.canvas.height);
  return made.canvas;
}

/** The next smaller copy after `made`, the copies of `image` so far. */
function nextCopy(
  image: ArtImage,
  made: readonly (HTMLCanvasElement | undefined)[],
): HTMLCanvasElement | undefined {
  if (made.length === 0) {
    return halve(image, pixelSize(image));
  }
  const above = made.at(-1);
  if (above === undefined) {
    return undefined;
  }
  return halve(above, above);
}

/** The copy of `image` at `level` (1 or more), made on first use from the copy one level up. */
function copyAt(image: ArtImage, level: number): HTMLCanvasElement | undefined {
  const made = copies.get(image) ?? [];
  copies.set(image, made);
  while (made.length < level) {
    made.push(nextCopy(image, made));
  }
  return made[level - 1];
}

/** The level whose copy still has at least one pixel for each device pixel of `dest`. */
function levelFor(src: ImageRect, dest: CanvasRect): number {
  const ratio = deviceRatio();
  const shrink = Math.min(
    src.sw / Math.max(Math.abs(dest.dw) * ratio, 1),
    src.sh / Math.max(Math.abs(dest.dh) * ratio, 1),
  );
  if (!(shrink >= HALF)) {
    return 0;
  }
  return Math.min(MAX_LEVEL, Math.floor(Math.log2(shrink)));
}

/** The part of `image` to draw at `dest`, from the copy of the level that `dest` needs. */
function mipPart(image: ArtImage, src: ImageRect, dest: CanvasRect): MipPart {
  const level = levelFor(src, dest);
  if (level === 0) {
    return { level, rect: src, source: image };
  }
  const copy = copyAt(image, level);
  if (copy === undefined) {
    return { level: 0, rect: src, source: image };
  }
  const size = pixelSize(image);
  const fx = copy.width / size.width;
  const fy = copy.height / size.height;
  return {
    level,
    rect: { sh: src.sh * fy, sw: src.sw * fx, sx: src.sx * fx, sy: src.sy * fy },
    source: copy,
  };
}

/** A canvas with the part alone. */
function cropPart(part: MipPart): HTMLCanvasElement | undefined {
  const { rect, source } = part;
  const made = newCanvas(rect.sw, rect.sh);
  made?.ctx.drawImage(
    source,
    rect.sx,
    rect.sy,
    rect.sw,
    rect.sh,
    0,
    0,
    made.canvas.width,
    made.canvas.height,
  );
  return made?.canvas;
}

/** The level copy of `src` alone, cut on first use. Undefined while the art draws large. */
function croppedCopy(
  image: ArtImage,
  src: ImageRect,
  dest: CanvasRect,
): HTMLCanvasElement | undefined {
  const part = mipPart(image, src, dest);
  if (part.level < MIN_CACHED_LEVEL) {
    return undefined;
  }
  const byKey = crops.get(part.source) ?? new Map<string, HTMLCanvasElement | undefined>();
  crops.set(part.source, byKey);
  const key = `${part.rect.sx},${part.rect.sy},${part.rect.sw},${part.rect.sh}`;
  if (!byKey.has(key)) {
    byKey.set(key, cropPart(part));
  }
  return byKey.get(key);
}

/**
 * Draws a part of `image` like `drawImage`. When the part draws much smaller than its pixels, it
 * draws from a smaller copy: resampling a large image down to a few pixels in each frame is slow.
 */
function drawMipImage(
  ctx: CanvasRenderingContext2D,
  image: ArtImage,
  src: ImageRect,
  dest: CanvasRect,
): void {
  const { rect, source } = mipPart(image, src, dest);
  ctx.drawImage(source, rect.sx, rect.sy, rect.sw, rect.sh, dest.dx, dest.dy, dest.dw, dest.dh);
}

export { croppedCopy, deviceRatio, drawMipImage, mipPart, newCanvas, refreshDeviceRatio };
export type { ArtImage, CanvasRect, ImageRect, MipPart };
