// Canvas helpers take the context, the sprites, and the geometry.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and upstream angles or alphas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two values more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point, Size, ViewTransform } from "../../../tree/tree-geometry";
import type { RingImage, SocketRingArt } from "./socket-ring-art";
import { TAU, spriteArt, uiImage } from "../sprite-art";
import { isOffscreen, project } from "../../../tree/tree-geometry";
import type { Tint } from "../tint";
import type { TreeNodeView } from "../../../backend/types";
import type { TreeSprites } from "../sprite-art";
import { drawTinted } from "../tint";
import { socketRingArt } from "./socket-ring-art";

/** A jewel radius ring around a socket, in tree units. `inner` is 0 for a full disc. */
interface RingArt {
  readonly nodeId: number;
  readonly inner: number;
  readonly outer: number;
  readonly hovered: boolean;
}

/** What the rings draw around: the sockets, their jewels, and the fixed radii. */
interface RingScene {
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly view: ViewTransform;
  readonly size: Size;
  /** The item text of the jewel in each socket, by node ID. It picks the ring art. */
  readonly socketJewels?: ReadonlyMap<number, string> | undefined;
  /** The fixed jewel radii, by size label. The label picks the color of a hovered ring. */
  readonly fixedRadii: Readonly<Record<string, number>>;
}

/** Upstream draws the first ring art turned by `-RING_TURN` and the second by `RING_TURN`. */
const RING_TURN = 0.7;
/** Upstream draws the inner ring a little outside the inner radius. */
const INNER_RING_GROWTH = 1.06;
/** Upstream draws the art of a socketed jewel with the tint `{ 1, 1, 1, 0.7 }`. */
const SOCKETED_RING_ALPHA = 0.7;

/** Upstream `Data.lua` `jewelRadii` colors of the fixed radii, by label. */
const RADIUS_COLORS: Readonly<Record<string, Tint>> = {
  Large: "#2222cc",
  Massive: "#0b9300",
  Medium: "#66ffcc",
  Small: "#bb6600",
  "Very Large": "#c100ff",
};

/** A shaded ring image with its flipped copy. */
interface ShadedImages {
  readonly ring: HTMLImageElement;
  readonly flipped: HTMLImageElement | undefined;
}

function shadedImages(sprites: TreeSprites, name: "Inner" | "Outer"): ShadedImages | undefined {
  const ring = uiImage(sprites, `Shaded${name}Ring`);
  if (ring !== undefined) {
    return { flipped: uiImage(sprites, `Shaded${name}RingFlipped`), ring };
  }
  return undefined;
}

/** Draws the ring art centered on `center`, `radius` pixels, turned by `angle`. */
function drawTurned(
  ctx: CanvasRenderingContext2D,
  ring: RingImage,
  center: Point,
  radius: number,
  angle: number,
): void {
  ctx.save();
  ctx.translate(center.x, center.y);
  ctx.rotate(angle);
  const { rect } = ring;
  if (rect === undefined) {
    ctx.drawImage(ring.image, -radius, -radius, radius * 2, radius * 2);
  } else {
    ctx.drawImage(
      ring.image,
      rect.x,
      rect.y,
      rect.w,
      rect.h,
      -radius,
      -radius,
      radius * 2,
      radius * 2,
    );
  }
  ctx.restore();
}

function wholeRing(image: HTMLImageElement): RingImage {
  return { image, rect: undefined };
}

function drawShadedRing(
  ctx: CanvasRenderingContext2D,
  images: ShadedImages,
  center: Point,
  radius: number,
): void {
  drawTurned(ctx, wholeRing(images.ring), center, radius, -RING_TURN);
  if (images.flipped !== undefined) {
    drawTurned(ctx, wholeRing(images.flipped), center, radius, RING_TURN);
  }
}

/** The `PoE` 1 `JewelCircle1` sprite, for exports without the shaded ring images. */
function drawCircleSprite(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  center: Point,
  radius: number,
): boolean {
  const art = spriteArt(sprites, { category: "jewelRadius", key: "JewelCircle1" });
  if (art === undefined) {
    return false;
  }
  const { rect } = art;
  const left = center.x - radius;
  const top = center.y - radius;
  ctx.drawImage(art.image, rect.x, rect.y, rect.w, rect.h, left, top, radius * 2, radius * 2);
  return true;
}

/** The shaded outer ring and, for a ring with a hole, the shaded inner ring. */
function drawShadedRings(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  ring: RingArt,
  center: Point,
  scale: number,
): boolean {
  const outer = ring.outer * scale;
  const inner = ring.inner * scale * INNER_RING_GROWTH;
  const outerImages = shadedImages(sprites, "Outer");
  if (outerImages === undefined) {
    return drawCircleSprite(ctx, sprites, center, outer);
  }
  drawShadedRing(ctx, outerImages, center, outer);
  const innerImages = shadedImages(sprites, "Inner");
  if (inner > 0 && innerImages !== undefined) {
    drawShadedRing(ctx, innerImages, center, inner);
  }
  return true;
}

/** Draws the art around a socketed jewel. False when no art is ready to draw. */
function drawSocketArt(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  ring: RingArt,
  center: Point,
  art: { readonly scale: number; readonly socket: SocketRingArt },
): boolean {
  const { scale, socket } = art;
  if (socket.kind === "none") {
    return true;
  }
  if (socket.kind === "conqueror") {
    const outer = ring.outer * scale;
    drawTurned(ctx, socket.first, center, outer, -RING_TURN);
    drawTurned(ctx, socket.second, center, outer, RING_TURN);
    return true;
  }
  return drawShadedRings(ctx, sprites, ring, center, scale);
}

/** The label of the fixed radius `outer`. */
function labelOf(fixedRadii: Readonly<Record<string, number>>, outer: number): string | undefined {
  return Object.entries(fixedRadii).find(([, radius]) => radius === outer)?.[0];
}

/**
 * Draws a fixed radius of a hovered socket as upstream does: `Assets/ring.png` in the color of
 * the radius. False when the image or the color is missing.
 */
function drawHoverRing(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  ring: RingArt,
  center: Point,
  scene: RingScene,
): boolean {
  const image = uiImage(sprites, "ring");
  const label = labelOf(scene.fixedRadii, ring.outer);
  const tint = label === undefined ? undefined : RADIUS_COLORS[label];
  if (image === undefined || tint === undefined) {
    return false;
  }
  const radius = ring.outer * scene.view.scale;
  const rect = { sh: image.naturalHeight, sw: image.naturalWidth, sx: 0, sy: 0 };
  drawTinted(ctx, { image, rect, tint }, (source, src) => {
    const [left, top] = [center.x - radius, center.y - radius];
    ctx.drawImage(source, src.sx, src.sy, src.sw, src.sh, left, top, radius * 2, radius * 2);
  });
  return true;
}

function drawRing(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  ring: RingArt,
  center: Point,
  scene: RingScene,
): boolean {
  if (ring.hovered) {
    return drawHoverRing(ctx, sprites, ring, center, scene);
  }
  ctx.save();
  ctx.globalAlpha = SOCKETED_RING_ALPHA;
  const socket = socketRingArt(sprites, scene.socketJewels?.get(ring.nodeId));
  const drawn = drawSocketArt(ctx, sprites, ring, center, { scale: scene.view.scale, socket });
  ctx.restore();
  return drawn;
}

/**
 * Draws the jewel radius rings as upstream `PassiveTreeView.lua` draws them: the art of each
 * socketed jewel, and the colored rings of the fixed radii of a hovered socket. Returns the rings
 * whose art is not ready; the caller draws them as plain outlines.
 */
function drawJewelRingArt<Ring extends RingArt>(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  rings: readonly Ring[],
  scene: RingScene,
): readonly Ring[] {
  const plain: Ring[] = [];
  for (const ring of rings) {
    const node = scene.nodeById.get(ring.nodeId);
    const center = node === undefined ? undefined : project(scene.view, node);
    const visible =
      center !== undefined && !isOffscreen(center, ring.outer * scene.view.scale, scene.size);
    if (visible && !drawRing(ctx, sprites, ring, center, scene)) {
      plain.push(ring);
    }
  }
  return plain;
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

export { RADIUS_COLORS, RING_TURN, SOCKETED_RING_ALPHA, drawConqueredMark, drawJewelRingArt };
export type { RingScene };
