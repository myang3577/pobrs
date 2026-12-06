// Canvas helpers take the context, the sprites, the node, and the geometry.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Art, SpriteRef, TreeSprites } from "./sprite-art";
import type { Game, TreeNodeKind } from "../../backend/types";
import type { NodeArt, NodeArtInput } from "./node-art";
import type { Point, Size } from "../../tree/tree-geometry";
import {
  artSize,
  drawArt,
  drawArtInCircle,
  isBoxOffscreen,
  scaleSize,
  spriteArt,
} from "./sprite-art";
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
  readonly jewel: Placed | undefined;
}

/** The placed art of the node. Undefined when it has none, or a sheet of it still loads. */
function readyArt(sprites: TreeSprites, input: NodeArtInput, scale: number): ReadyArt | undefined {
  const art = nodeArt(sprites, input);
  if (isPending(sprites, art.icon) || isPending(sprites, art.frame)) {
    return undefined;
  }
  const icon = place(sprites, art.icon, scale);
  const frame = place(sprites, art.frame, scale);
  if (icon === undefined && frame === undefined) {
    return undefined;
  }
  return { clipIcon: art.clipIcon, frame, icon, jewel: place(sprites, art.jewel, scale) };
}

function drawPlaced(
  ctx: CanvasRenderingContext2D,
  placed: Placed | undefined,
  center: Point,
): void {
  if (placed !== undefined) {
    drawArt(ctx, placed.art, center, placed.size);
  }
}

/**
 * Draws the icon, the frame, and the socketed jewel of a node. Returns false, and draws nothing,
 * when the node has no art or a sheet of its art still loads: the caller then draws the plain node.
 */
function drawSpriteNode(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  input: NodeArtInput,
  center: Point,
  scale: number,
): boolean {
  const ready = readyArt(sprites, input, scale);
  if (ready === undefined) {
    return false;
  }
  const { icon } = ready;
  if (icon !== undefined && ready.clipIcon) {
    drawArtInCircle(ctx, icon.art, center, Math.min(icon.size.width, icon.size.height) / 2);
  } else {
    drawPlaced(ctx, icon, center);
  }
  drawPlaced(ctx, ready.frame, center);
  drawPlaced(ctx, ready.jewel, center);
  return true;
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
