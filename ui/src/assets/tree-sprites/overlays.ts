// Canvas helpers take the context, the sprites, and the geometry.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and upstream angles or alphas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two colors or alphas more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point, Size, ViewTransform } from "../../tree/tree-geometry";
import { TAU, spriteArt, uiImage } from "./sprite-art";
import { isOffscreen, project } from "../../tree/tree-geometry";
import type { TreeNodeView } from "../../backend/types";
import type { TreeSprites } from "./sprite-art";

/** A jewel radius ring around a socket, in tree units. `inner` is 0 for a full disc. */
interface RingArt {
  readonly nodeId: number;
  readonly inner: number;
  readonly outer: number;
  readonly hovered: boolean;
}

/** Upstream draws the shaded ring art and its flipped copy turned by these angles. */
const RING_TURN = 0.7;
/** Upstream draws the inner ring a little outside the inner radius. */
const INNER_RING_GROWTH = 1.06;
const SOCKETED_RING_ALPHA = 0.6;

/** A shaded ring image with its flipped copy. */
interface RingImages {
  readonly ring: CanvasImageSource;
  readonly flipped: CanvasImageSource | undefined;
}

function ringImages(sprites: TreeSprites, name: "Inner" | "Outer"): RingImages | undefined {
  const ring = uiImage(sprites, `Shaded${name}Ring`);
  if (ring !== undefined) {
    return { flipped: uiImage(sprites, `Shaded${name}RingFlipped`), ring };
  }
  return undefined;
}

function drawTurned(
  ctx: CanvasRenderingContext2D,
  image: CanvasImageSource,
  center: Point,
  radius: number,
  angle: number,
): void {
  ctx.save();
  ctx.translate(center.x, center.y);
  ctx.rotate(angle);
  ctx.drawImage(image, -radius, -radius, radius * 2, radius * 2);
  ctx.restore();
}

function drawShadedRing(
  ctx: CanvasRenderingContext2D,
  images: RingImages,
  center: Point,
  radius: number,
): void {
  drawTurned(ctx, images.ring, center, radius, -RING_TURN);
  if (images.flipped !== undefined) {
    drawTurned(ctx, images.flipped, center, radius, RING_TURN);
  }
}

/** The `PoE` 1 `JewelCircle1` sprite, for exports without the shaded ring images. */
function drawCircleSprite(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  center: Point,
  radius: number,
): void {
  const art = spriteArt(sprites, { category: "jewelRadius", key: "JewelCircle1" });
  if (art !== undefined) {
    const { rect } = art;
    const left = center.x - radius;
    const top = center.y - radius;
    ctx.drawImage(art.image, rect.x, rect.y, rect.w, rect.h, left, top, radius * 2, radius * 2);
  }
}

function drawRingArt(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  ring: RingArt,
  center: Point,
  scale: number,
): void {
  const outer = ring.outer * scale;
  const inner = ring.inner * scale * INNER_RING_GROWTH;
  const outerImages = ringImages(sprites, "Outer");
  if (outerImages === undefined) {
    drawCircleSprite(ctx, sprites, center, outer);
    return;
  }
  drawShadedRing(ctx, outerImages, center, outer);
  const innerImages = ringImages(sprites, "Inner");
  if (inner > 0 && innerImages !== undefined) {
    drawShadedRing(ctx, innerImages, center, inner);
  }
}

/** Draws the textured jewel radius ring art for socketed jewels under the crisp ring outlines. */
function drawJewelRingArt(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  rings: readonly RingArt[],
  nodes: { readonly nodeById: ReadonlyMap<number, TreeNodeView>; readonly view: ViewTransform },
  size: Size,
): void {
  ctx.save();
  ctx.globalAlpha = SOCKETED_RING_ALPHA;
  for (const ring of rings) {
    // Hovered empty sockets show crisp outline rings only, avoiding stacked shaded textures.
    if (!ring.hovered) {
      const node = nodes.nodeById.get(ring.nodeId);
      const center = node === undefined ? undefined : project(nodes.view, node);
      if (center !== undefined && !isOffscreen(center, ring.outer * nodes.view.scale, size)) {
        drawRingArt(ctx, sprites, ring, center, nodes.view.scale);
      }
    }
  }
  ctx.restore();
}

/** Crimson marks a node whose stats a timeless jewel replaces, gold one it adds stats to. */
const CONQUERED_COLORS = {
  added: "rgba(245, 197, 66, 0.85)",
  replaced: "rgba(214, 48, 49, 0.9)",
} as const;
const CONQUERED_WIDTH = 3;
const CONQUERED_GLOW = 12;

/** A glowing Legion ring on the frame of a node that a timeless jewel conquers. */
function drawConqueredMark(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: number,
  replaced: boolean,
): void {
  const color = replaced ? CONQUERED_COLORS.replaced : CONQUERED_COLORS.added;
  ctx.save();
  ctx.lineWidth = CONQUERED_WIDTH;
  ctx.strokeStyle = color;
  ctx.shadowColor = color;
  ctx.shadowBlur = CONQUERED_GLOW;
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, TAU);
  ctx.stroke();
  ctx.restore();
}

export { drawConqueredMark, drawJewelRingArt };
