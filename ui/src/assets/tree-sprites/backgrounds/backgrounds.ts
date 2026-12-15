// Canvas helpers take the context, the sprites, the art, and the state.
/* oxlint-disable eslint/max-params */

// A ternary picks one of two sizes or painters more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Zero, one, and matrix entries read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Art, TreeSprites } from "../sprite-art";
import type { TreeGroupBackgroundView, TreeImageNodeView } from "../../../backend/types";
import {
  artSize,
  drawArt,
  drawHalfArt,
  isBoxOffscreen,
  scaleSize,
  spriteArt,
  uiImage,
} from "../sprite-art";
import { drawPoe1ClassArt, drawPoe2ClassArt } from "./class-art";
import type { BackgroundState } from "./class-art";
import { isUnlocked } from "../../../tree/path/locked-nodes";
import { project } from "../../../tree/tree-geometry";

/** Upstream `PoE` 1 draws the tile at `width * 1.33 * 2.5` tree units. */
const TILE_SCALE = 3.325;
/** A smaller tile is noise, so the plain background color shows instead. */
const MIN_TILE_PX = 6;
/** Upstream draws the art of a `PoE` 2 image-only node 380 tree units around it, at 15% alpha. */
const IMAGE_NODE_RADIUS = 380;
const IMAGE_NODE_ALPHA = 0.15;

interface TileSource {
  readonly image: HTMLImageElement;
  /** Width of the source image in pixels. */
  readonly width: number;
  /** World width of one tile in tree units. */
  readonly worldWidth: number;
}

function spriteTileSource(sprites: TreeSprites): TileSource | undefined {
  const art =
    spriteArt(sprites, { category: "background", key: "Background2" }) ??
    spriteArt(sprites, { category: "background", key: "Background1" });
  if (art === undefined) {
    return undefined;
  }
  const { image, rect } = art;
  const whole =
    rect.x === 0 && rect.y === 0 && image.naturalWidth === rect.w && image.naturalHeight === rect.h;
  if (!whole || rect.w <= 0) {
    return undefined;
  }
  return { image, width: rect.w, worldWidth: (rect.orig_w ?? rect.w) * TILE_SCALE };
}

function tileSource(sprites: TreeSprites): TileSource | undefined {
  const standalone = uiImage(sprites, "Background2");
  if (standalone !== undefined && standalone.naturalWidth > 0 && standalone.naturalHeight > 0) {
    return {
      image: standalone,
      width: standalone.naturalWidth,
      worldWidth: standalone.naturalWidth * TILE_SCALE,
    };
  }
  return spriteTileSource(sprites);
}

/** The tile patterns of each context. A new pattern each frame is slow on `WebKit` canvases. */
const patternCache = new WeakMap<
  CanvasRenderingContext2D,
  WeakMap<HTMLImageElement, CanvasPattern>
>();

function cachedPattern(
  ctx: CanvasRenderingContext2D,
  image: HTMLImageElement,
): CanvasPattern | undefined {
  let patterns = patternCache.get(ctx);
  if (patterns === undefined) {
    patterns = new WeakMap();
    patternCache.set(ctx, patterns);
  }
  let pattern = patterns.get(image);
  if (pattern === undefined) {
    // An image that has not loaded gives no pattern, so the next frame tries again.
    pattern = ctx.createPattern(image, "repeat") ?? undefined;
    if (pattern !== undefined) {
      patterns.set(image, pattern);
    }
  }
  return pattern;
}

/** Scales the pattern by `ratio` and pins it to the tree origin, so it pans with the tree. */
function alignPattern(
  pattern: CanvasPattern | undefined,
  ratio: number,
  state: BackgroundState,
): void {
  if (pattern !== undefined && typeof DOMMatrix === "function") {
    const { offsetX, offsetY } = state.view;
    pattern.setTransform(new DOMMatrix([ratio, 0, 0, ratio, offsetX, offsetY]));
  }
}

/** The repeating pattern of the tile. A pattern repeats the whole image: the sheet is the tile. */
function tilePattern(
  ctx: CanvasRenderingContext2D,
  source: TileSource,
  state: BackgroundState,
): CanvasPattern | undefined {
  const tile = source.worldWidth * state.view.scale;
  if (tile < MIN_TILE_PX) {
    return undefined;
  }
  const pattern = cachedPattern(ctx, source.image);
  alignPattern(pattern, tile / source.width, state);
  return pattern;
}

/** Fills the canvas with the repeating upstream background tile. */
function drawTile(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  state: BackgroundState,
): void {
  const source = tileSource(sprites);
  const pattern = source === undefined ? undefined : tilePattern(ctx, source, state);
  if (pattern !== undefined) {
    ctx.fillStyle = pattern;
    ctx.fillRect(0, 0, state.size.width, state.size.height);
  }
}

/** The art behind a group. Half images draw mirrored below the group center, as upstream. */
function drawGroupBackground(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  group: TreeGroupBackgroundView,
  state: BackgroundState,
): void {
  const art: Art | undefined = spriteArt(sprites, {
    category: "groupBackground",
    key: group.image,
  });
  if (art === undefined) {
    return;
  }
  const center = project(state.view, group);
  const size = scaleSize(artSize(sprites.game, art.rect), state.view.scale);
  const box = group.is_half_image ? { height: size.height * 2, width: size.width } : size;
  if (isBoxOffscreen(center, box, state.size)) {
    return;
  }
  const draw = group.is_half_image ? drawHalfArt : drawArt;
  draw(ctx, art, center, size);
}

/** The art of an image-only node. Upstream hides it while its unlock constraint is unmet. */
function drawImageNode(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  imageNode: TreeImageNodeView,
  state: BackgroundState,
): void {
  const unlocked = isUnlocked(
    imageNode.unlock_nodes,
    state.allocated,
    state.unseenPathHover === true,
  );
  const art = unlocked
    ? spriteArt(sprites, { category: "masteryActiveEffect", key: imageNode.image })
    : undefined;
  if (art === undefined) {
    return;
  }
  const center = project(state.view, imageNode);
  const size = scaleSize(artSize(sprites.game, art.rect, IMAGE_NODE_RADIUS), state.view.scale);
  if (!isBoxOffscreen(center, size, state.size)) {
    ctx.globalAlpha = IMAGE_NODE_ALPHA;
    drawArt(ctx, art, center, size);
    ctx.globalAlpha = 1;
  }
}

/**
 * Draws the art under the edges: the background tile, the class and ascendancy art, the group
 * backgrounds, and the art of the image-only nodes. Art that is missing or still loads is left
 * out.
 */
function drawTreeBackground(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  state: BackgroundState,
): void {
  ctx.save();
  drawTile(ctx, sprites, state);
  const drawClassArt = sprites.game === "poe1" ? drawPoe1ClassArt : drawPoe2ClassArt;
  drawClassArt(ctx, sprites, state);
  for (const group of state.graph.group_backgrounds ?? []) {
    drawGroupBackground(ctx, sprites, group, state);
  }
  for (const imageNode of state.graph.image_nodes ?? []) {
    drawImageNode(ctx, sprites, imageNode, state);
  }
  ctx.restore();
}

export { drawTreeBackground };
