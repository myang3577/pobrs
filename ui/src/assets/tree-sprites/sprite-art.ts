// Canvas helpers take the context, the art, and the geometry.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest, SpriteRect, TreeVersionArt } from "../../backend/types";
import type { Point, Size, ViewTransform } from "../../tree/tree-geometry";
import { project } from "../../tree/tree-geometry";

/**
 * The asset manifest of the active game, the art of the tree version that draws, and the loaded
 * images of its sheets.
 */
interface TreeSprites {
  readonly game: Game;
  readonly manifest: GameAssetManifest;
  /** The art of the tree version of the drawn tree, as upstream loads it for that version. */
  readonly art: TreeVersionArt;
  /** The loaded image at a path under `assets/{game}/`. Undefined while it loads or failed. */
  readonly image: (path: string) => HTMLImageElement | undefined;
}

/** A sprite that is ready to draw. */
interface Art {
  readonly image: HTMLImageElement;
  readonly rect: SpriteRect;
}

/** A sprite to draw: its manifest category and key. `radius` overrides its size, in tree units. */
interface SpriteRef {
  readonly category: string;
  readonly key: string;
  readonly radius?: number | undefined;
}

/**
 * Tree units per sprite pixel. Upstream `PoE` 1 draws the `-3` sheets at `1.33` times their pixel
 * size around the center, so 2.66 across. Upstream `PoE` 2 draws full-size art twice its size.
 */
const ART_SCALE: Readonly<Record<Game, number>> = { poe1: 2.66, poe2: 2 };

const TAU = Math.PI * 2;

/**
 * The sprites of tree `version` of `manifest`. Upstream draws each tree version with its own art,
 * so they are undefined when the manifest is of another game or has no art of the version.
 */
function treeSpritesFor(
  game: Game,
  manifest: GameAssetManifest | undefined,
  version: string,
  image: (path: string) => HTMLImageElement | undefined,
): TreeSprites | undefined {
  if (manifest?.game !== game) {
    return undefined;
  }
  const art = manifest.trees[version];
  if (art === undefined) {
    return undefined;
  }
  return { art, game, image, manifest };
}

function rectOf(sprites: TreeSprites, ref: SpriteRef): SpriteRect | undefined {
  return sprites.art.sprites[ref.category]?.[ref.key];
}

/** The sprite, when the manifest has it and its sheet has loaded. */
function spriteArt(sprites: TreeSprites, ref: SpriteRef | undefined): Art | undefined {
  if (ref === undefined) {
    return undefined;
  }
  const rect = rectOf(sprites, ref);
  if (rect === undefined) {
    return undefined;
  }
  const image = sprites.image(rect.sheet);
  if (image === undefined) {
    return undefined;
  }
  return { image, rect };
}

/**
 * The standalone image of the tree version, else of `ui_icons`, when the manifest has it and it
 * has loaded.
 */
function uiImage(sprites: TreeSprites, key: string): HTMLImageElement | undefined {
  const path = sprites.art.images[key] ?? sprites.manifest.ui_icons[key];
  if (path === undefined) {
    return undefined;
  }
  return sprites.image(path);
}

/** The size of the art in tree units, before any downscale of its sheet. */
function artSize(game: Game, rect: SpriteRect, radius?: number): Size {
  if (radius !== undefined) {
    return { height: radius * 2, width: radius * 2 };
  }
  return {
    height: (rect.orig_h ?? rect.h) * ART_SCALE[game],
    width: (rect.orig_w ?? rect.w) * ART_SCALE[game],
  };
}

/** Draws the art centered on `center`, `size` in pixels. */
function drawArt(ctx: CanvasRenderingContext2D, art: Art, center: Point, size: Size): void {
  const { rect } = art;
  ctx.drawImage(
    art.image,
    rect.x,
    rect.y,
    rect.w,
    rect.h,
    center.x - size.width / 2,
    center.y - size.height / 2,
    size.width,
    size.height,
  );
}

/** Draws the art clipped to the circle of `radius` pixels, as a round skill icon. */
function drawArtInCircle(
  ctx: CanvasRenderingContext2D,
  art: Art,
  center: Point,
  radius: number,
): void {
  ctx.save();
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, TAU);
  ctx.clip();
  drawArt(ctx, art, center, { height: radius * 2, width: radius * 2 });
  ctx.restore();
}

/**
 * Draws half-image art, as upstream `PassiveTreeView.lua`: the art above `center`, then the art
 * flipped vertically below it. `size` is the size of one half, in pixels.
 */
function drawHalfArt(ctx: CanvasRenderingContext2D, art: Art, center: Point, size: Size): void {
  const { rect } = art;
  const left = center.x - size.width / 2;
  ctx.drawImage(
    art.image,
    rect.x,
    rect.y,
    rect.w,
    rect.h,
    left,
    center.y - size.height,
    size.width,
    size.height,
  );
  ctx.save();
  ctx.translate(0, center.y);
  ctx.scale(1, -1);
  ctx.drawImage(
    art.image,
    rect.x,
    rect.y,
    rect.w,
    rect.h,
    left,
    -size.height,
    size.width,
    size.height,
  );
  ctx.restore();
}

/** Whether a box of `size` pixels centered on `center` misses the canvas. */
function isBoxOffscreen(center: Point, size: Size, canvas: Size): boolean {
  const halfWidth = size.width / 2;
  const halfHeight = size.height / 2;
  return (
    center.x + halfWidth < 0 ||
    center.y + halfHeight < 0 ||
    center.x - halfWidth > canvas.width ||
    center.y - halfHeight > canvas.height
  );
}

function scaleSize(size: Size, scale: number): Size {
  return { height: size.height * scale, width: size.width * scale };
}

/** The canvas that art draws on: its view transform and size. */
interface Canvas {
  readonly view: ViewTransform;
  readonly size: Size;
}

/** Draws the art centered on the tree point `at`, `worldSize` in tree units, unless offscreen. */
function drawArtAt(
  ctx: CanvasRenderingContext2D,
  art: Art,
  at: Point,
  worldSize: Size,
  canvas: Canvas,
): void {
  const center = project(canvas.view, at);
  const size = scaleSize(worldSize, canvas.view.scale);
  if (!isBoxOffscreen(center, size, canvas.size)) {
    drawArt(ctx, art, center, size);
  }
}

/** Draws the art centered on `at` and rotated by `angleRad` radians, unless offscreen. */
function drawRotatedArtAt(
  ctx: CanvasRenderingContext2D,
  art: Art,
  at: Point,
  worldSize: Size,
  angleRad: number,
  canvas: Canvas,
): void {
  const center = project(canvas.view, at);
  const size = scaleSize(worldSize, canvas.view.scale);
  const bound = Math.hypot(size.width, size.height);
  if (isBoxOffscreen(center, { height: bound, width: bound }, canvas.size)) {
    return;
  }
  ctx.save();
  ctx.translate(center.x, center.y);
  ctx.rotate(angleRad);
  drawArt(ctx, art, { x: 0, y: 0 }, size);
  ctx.restore();
}

export {
  drawArtAt,
  drawRotatedArtAt,
  TAU,
  artSize,
  drawArt,
  drawArtInCircle,
  drawHalfArt,
  isBoxOffscreen,
  scaleSize,
  spriteArt,
  treeSpritesFor,
  uiImage,
};
export type { Art, Canvas, SpriteRef, TreeSprites };
