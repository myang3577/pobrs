// Canvas origins, halves, and channel values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Canvas contexts and images are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ArtImage, ImageRect } from "./connectors/connector-mip";
import type { Point, Size } from "../../tree/tree-geometry";
import type { Art } from "./sprite-art";
import { newCanvas } from "./connectors/connector-mip";

/**
 * An upstream `SetDrawColor` tint of art, which multiplies each color channel by the tint
 * (`PassiveTreeView.lua`). `inactiveGray` (`^xBFBFBF`) fades the connectors of the ascendancies
 * that are not the build's own. `brightGreen` (`^x00FF00`) marks the connectors and frames of the
 * nodes that the hovered Unseen Path unlocks. A `#rrggbb` color tints with that color, such as
 * the color of a jewel radius.
 */
type Tint = "brightGreen" | "inactiveGray" | `#${string}`;

/** One draw of tinted art: a canvas with the tinted part, and the composite to draw it with. */
interface TintLayer {
  readonly source: HTMLCanvasElement;
  readonly composite: GlobalCompositeOperation;
}

type Made = NonNullable<ReturnType<typeof newCanvas>>;

/** The black that `^xBFBFBF` lays over the art: it keeps 191/255 of each channel. */
const INACTIVE_SHADE = `rgba(0, 0, 0, ${1 - 191 / 255})`;
const BLACK = "#000000";
const GREEN = "#00ff00";

/** The tinted layers of each art part, by tint and part. `undefined` without a 2D canvas. */
const layerCache = new WeakMap<ArtImage, Map<string, readonly TintLayer[] | undefined>>();
/**
 * The black silhouette of each art part, by part. Every color tint of the part shares it, so a
 * part in N colors keeps N + 1 canvases. `undefined` without a 2D canvas.
 */
const silhouetteCache = new WeakMap<ArtImage, Map<string, HTMLCanvasElement | undefined>>();

/** The map of `image` in `cache`, made on first use. */
function byImage<Value>(
  cache: WeakMap<ArtImage, Map<string, Value>>,
  image: ArtImage,
): Map<string, Value> {
  const map = cache.get(image) ?? new Map<string, Value>();
  cache.set(image, map);
  return map;
}

function rectKey(rect: ImageRect): string {
  return `${rect.sx},${rect.sy},${rect.sw},${rect.sh}`;
}

/** A canvas with the part of the art alone, at its pixel size. */
function partCanvas(image: ArtImage, rect: ImageRect): Made | undefined {
  const made = newCanvas(rect.sw, rect.sh);
  made?.ctx.drawImage(
    image,
    rect.sx,
    rect.sy,
    rect.sw,
    rect.sh,
    0,
    0,
    made.canvas.width,
    made.canvas.height,
  );
  return made;
}

/** Fills the whole canvas with `fill`, with the composite `composite`. */
function fillWith(made: Made, fill: string, composite: GlobalCompositeOperation): void {
  made.ctx.globalCompositeOperation = composite;
  made.ctx.fillStyle = fill;
  made.ctx.fillRect(0, 0, made.canvas.width, made.canvas.height);
}

/**
 * A gray tint scales the color and keeps the alpha. Black drawn over the art with `source-atop`
 * does exactly that, so one canvas holds the tinted art.
 */
function grayLayers(image: ArtImage, rect: ImageRect): readonly TintLayer[] | undefined {
  const made = partCanvas(image, rect);
  if (made === undefined) {
    return undefined;
  }
  fillWith(made, INACTIVE_SHADE, "source-atop");
  return [{ composite: "source-over", source: made.canvas }];
}

/** The art multiplied by `color`, opaque on black. */
function colorOnBlack(image: ArtImage, rect: ImageRect, color: string): Made | undefined {
  const made = newCanvas(rect.sw, rect.sh);
  if (made === undefined) {
    return undefined;
  }
  fillWith(made, BLACK, "source-over");
  const { height, width } = made.canvas;
  made.ctx.drawImage(image, rect.sx, rect.sy, rect.sw, rect.sh, 0, 0, width, height);
  fillWith(made, color, "multiply");
  return made;
}

/** The black silhouette of the part of the art, made on first use. */
function silhouetteOf(image: ArtImage, rect: ImageRect): HTMLCanvasElement | undefined {
  const byRect = byImage(silhouetteCache, image);
  const key = rectKey(rect);
  if (!byRect.has(key)) {
    const made = partCanvas(image, rect);
    if (made !== undefined) {
      fillWith(made, BLACK, "source-in");
    }
    byRect.set(key, made?.canvas);
  }
  return byRect.get(key);
}

/**
 * A color tint changes the channels by different amounts. One canvas cannot hold the result
 * without a pixel read, which art from the asset protocol forbids. Two draws give the exact
 * result on the opaque tree canvas: the black silhouette of the art removes the background that
 * the art covers, then the tinted color, opaque on black, adds with `lighter`.
 */
function colorLayers(
  image: ArtImage,
  rect: ImageRect,
  color: string,
): readonly TintLayer[] | undefined {
  const silhouette = silhouetteOf(image, rect);
  if (silhouette === undefined) {
    return undefined;
  }
  const tinted = colorOnBlack(image, rect, color);
  if (tinted === undefined) {
    return undefined;
  }
  return [
    { composite: "source-over", source: silhouette },
    { composite: "lighter", source: tinted.canvas },
  ];
}

function makeLayers(
  image: ArtImage,
  rect: ImageRect,
  tint: Tint,
): readonly TintLayer[] | undefined {
  if (tint === "inactiveGray") {
    return grayLayers(image, rect);
  }
  if (tint === "brightGreen") {
    return colorLayers(image, rect, GREEN);
  }
  return colorLayers(image, rect, tint);
}

/** The layers of the part of the art with the tint, made on first use. */
function tintLayers(
  image: ArtImage,
  rect: ImageRect,
  tint: Tint,
): readonly TintLayer[] | undefined {
  const byKey = byImage(layerCache, image);
  const key = `${tint}:${rectKey(rect)}`;
  if (!byKey.has(key)) {
    byKey.set(key, makeLayers(image, rect, tint));
  }
  return byKey.get(key);
}

/** Runs `draw` once for each layer, with the composite of the layer. */
function drawLayers(
  ctx: CanvasRenderingContext2D,
  layers: readonly TintLayer[],
  draw: (image: ArtImage, rect: ImageRect) => void,
): void {
  const previous = ctx.globalCompositeOperation;
  for (const layer of layers) {
    ctx.globalCompositeOperation = layer.composite;
    const { height, width } = layer.source;
    draw(layer.source, { sh: height, sw: width, sx: 0, sy: 0 });
  }
  ctx.globalCompositeOperation = previous;
}

/**
 * Draws the part of the art with the tint: `draw` runs once for each layer, with the layer canvas
 * as the whole part. Without the layers, as without a 2D canvas, the part draws untinted.
 */
function drawTinted(
  ctx: CanvasRenderingContext2D,
  art: { readonly image: ArtImage; readonly rect: ImageRect; readonly tint: Tint | undefined },
  draw: (image: ArtImage, rect: ImageRect) => void,
): void {
  const { image, rect, tint } = art;
  if (tint === undefined) {
    draw(image, rect);
    return;
  }
  const layers = tintLayers(image, rect, tint);
  if (layers === undefined) {
    draw(image, rect);
    return;
  }
  drawLayers(ctx, layers, draw);
}

/** Draws the sprite centered on `at.center`, `at.size` in pixels, with the tint. */
function drawTintedArt(
  ctx: CanvasRenderingContext2D,
  art: Art & { readonly tint: Tint | undefined },
  at: { readonly center: Point; readonly size: Size },
): void {
  const { rect } = art;
  const { center, size } = at;
  const part = { sh: rect.h, sw: rect.w, sx: rect.x, sy: rect.y };
  drawTinted(ctx, { image: art.image, rect: part, tint: art.tint }, (image, src) => {
    ctx.drawImage(
      image,
      src.sx,
      src.sy,
      src.sw,
      src.sh,
      center.x - size.width / 2,
      center.y - size.height / 2,
      size.width,
      size.height,
    );
  });
}

export { drawTinted, drawTintedArt };
export type { Tint };
