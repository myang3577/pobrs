// Canvas helpers take the context, the sprites, the node, and the geometry.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Art, SpriteRef, TreeSprites } from "../sprite-art";
import type { Game, TreeNodeKind } from "../../../backend/types";
import type { NodeArt, NodeArtInput } from "./node-art";
import type { Point, Size } from "../../../tree/tree-geometry";
import {
  TAU,
  artSize,
  drawArt,
  drawArtInCircle,
  isBoxOffscreen,
  scaleSize,
  spriteArt,
} from "../sprite-art";
import type { Tint } from "../tint";
import { drawTintedArt } from "../tint";
import { poe1NodeArt } from "./poe1-node-art";
import { poe2NodeArt } from "./poe2-node-art";

/**
 * The radius of the visible frame of each node kind, in tree units, when the nodes draw as
 * sprites. The rings of the overlays draw at it, so they stay outside the art.
 */
const SPRITE_NODE_RADII: Readonly<Record<Game, Readonly<Record<TreeNodeKind, number>>>> = {
  poe1: { keystone: 80, mastery: 44, normal: 40, notable: 56, socket: 56, start: 40 },
  poe2: { keystone: 96, mastery: 46, normal: 46, notable: 66, socket: 62, start: 40 },
};

/** Subtle dark disc painted inside iconless skill frames (for example `PoE` 1 cluster smalls). */
const EMPTY_SKILL_DISC_FILL = "#161a22";
const EMPTY_SKILL_DISC_RATIO = 0.36;

/**
 * Below this icon radius, in pixels, a framed icon draws without a circular clip. Thousands of
 * clips per frame stall `WebKit` canvases when the tree is zoomed out.
 */
const MIN_CLIPPED_ICON_RADIUS = 10;
/** An unclipped icon draws this much smaller, so its corners stay under the opaque frame. */
const UNCLIPPED_ICON_SHARE = 0.84;

type SpriteDrawOutcome = "drawn" | "fallback" | "hidden";

/** The sprites of the node for the game of `sprites`. */
function nodeArt(sprites: TreeSprites, input: NodeArtInput): NodeArt {
  if (sprites.game === "poe2") {
    return poe2NodeArt(sprites.manifest, input);
  }
  return poe1NodeArt(sprites.manifest, input);
}

interface Placed {
  readonly art: Art;
  readonly size: Size;
}

function place(
  sprites: TreeSprites,
  ref: SpriteRef | undefined,
  scale: number,
): Placed | undefined {
  const art = spriteArt(sprites, ref);
  if (art === undefined || ref === undefined) {
    return undefined;
  }
  return { art, size: scaleSize(artSize(sprites.game, art.rect, ref.radius), scale) };
}

/** A sprite that the manifest has but whose sheet has not loaded yet. */
function isPending(sprites: TreeSprites, ref: SpriteRef | undefined): boolean {
  return ref !== undefined && spriteArt(sprites, ref) === undefined;
}

interface ReadyArt {
  readonly icon: Placed | undefined;
  readonly clipIcon: boolean;
  readonly frame: Placed | undefined;
  readonly frameTint: Tint | undefined;
  readonly jewel: Placed | undefined;
}

/** The placed art of the node. Undefined when it has none, or a sheet of it still loads. */
function readyArt(
  sprites: TreeSprites,
  art: NodeArt & { readonly frameTint: Tint | undefined },
  scale: number,
): ReadyArt | undefined {
  if (isPending(sprites, art.icon) || isPending(sprites, art.frame)) {
    return undefined;
  }
  const icon = place(sprites, art.icon, scale);
  const frame = place(sprites, art.frame, scale);
  if (icon === undefined && frame === undefined) {
    return undefined;
  }
  return {
    clipIcon: art.clipIcon,
    frame,
    frameTint: art.frameTint,
    icon,
    jewel: place(sprites, art.jewel, scale),
  };
}

function drawPlaced(
  ctx: CanvasRenderingContext2D,
  placed: Placed | undefined,
  center: Point,
  tint?: Tint,
): void {
  if (placed === undefined) {
    return;
  }
  if (tint === undefined) {
    drawArt(ctx, placed.art, center, placed.size);
  } else {
    drawTintedArt(ctx, { ...placed.art, tint }, { center, size: placed.size });
  }
}

function drawEmptySkillDisc(ctx: CanvasRenderingContext2D, frame: Placed, center: Point): void {
  const radius = Math.min(frame.size.width, frame.size.height) * EMPTY_SKILL_DISC_RATIO;
  ctx.save();
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, TAU);
  ctx.fillStyle = EMPTY_SKILL_DISC_FILL;
  ctx.fill();
  ctx.restore();
}

/** Draws the icon inside its circle. A small framed icon draws inset instead of clipped. */
function drawRoundIcon(
  ctx: CanvasRenderingContext2D,
  icon: Placed,
  center: Point,
  framed: boolean,
): void {
  const radius = Math.min(icon.size.width, icon.size.height) / 2;
  if (framed && radius < MIN_CLIPPED_ICON_RADIUS) {
    const side = radius * 2 * UNCLIPPED_ICON_SHARE;
    drawArt(ctx, icon.art, center, { height: side, width: side });
    return;
  }
  drawArtInCircle(ctx, icon.art, center, radius);
}

function paintReadyNode(ctx: CanvasRenderingContext2D, ready: ReadyArt, center: Point): void {
  const { icon } = ready;
  if (icon !== undefined && ready.clipIcon) {
    drawRoundIcon(ctx, icon, center, ready.frame !== undefined);
  } else if (icon !== undefined) {
    drawPlaced(ctx, icon, center);
  } else if (ready.clipIcon && ready.frame !== undefined) {
    drawEmptySkillDisc(ctx, ready.frame, center);
  }
  drawPlaced(ctx, ready.frame, center, ready.frameTint);
  drawPlaced(ctx, ready.jewel, center);
}

/**
 * Draws the icon, the frame, and the socketed jewel of a node.
 *
 * Returns `"hidden"` when the node intentionally renders nothing in sprite mode (such as `PoE` 2
 * class start nodes), `"fallback"` when art is missing or still loading, or `"drawn"`.
 */
function drawSpriteNode(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  input: NodeArtInput,
  center: Point,
  scale: number,
): SpriteDrawOutcome {
  const art = nodeArt(sprites, input);
  if (art.hidden === true) {
    return "hidden";
  }
  const ready = readyArt(sprites, { ...art, frameTint: input.frameTint }, scale);
  if (ready === undefined) {
    return "fallback";
  }
  paintReadyNode(ctx, ready, center);
  return "drawn";
}

/**
 * Draws the background art of an allocated mastery or notable. It draws before all nodes, as it
 * is larger than a node and must not cover its neighbors.
 */
function drawNodeEffect(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  input: NodeArtInput,
  center: Point,
  canvas: { readonly scale: number; readonly size: Size },
): void {
  const effect = place(sprites, nodeArt(sprites, input).effect, canvas.scale);
  if (effect !== undefined && !isBoxOffscreen(center, effect.size, canvas.size)) {
    drawArt(ctx, effect.art, center, effect.size);
  }
}

export { SPRITE_NODE_RADII, drawNodeEffect, drawSpriteNode };
