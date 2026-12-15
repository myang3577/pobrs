// Canvas helpers take the context, the state, the node, and the colors.
/* oxlint-disable eslint/max-params */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JewelRadius, JewelRingState } from "../../tree/draw/jewel-radius";
import { NO_WEAPON_SETS, WEAPON_SET_COLORS, weaponSetOf } from "../../tree/draw/weapon-sets";
import type { Point, Size, ViewTransform } from "../../tree/tree-geometry";
import { SPRITE_NODE_RADII, drawNodeEffect, drawSpriteNode } from "./nodes/node-sprites";
import type { TreeGraphView, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { drawConqueredMark, drawJewelRingArt } from "./rings/jewel-ring-art";
import { drawJewelRings, jewelRings } from "../../tree/draw/jewel-radius";
import { isOffscreen, project } from "../../tree/tree-geometry";
import { TAU } from "./sprite-art";
import type { TreeAnnotationIndex } from "../../tree/draw/annotations";
import type { TreeSprites } from "./sprite-art";
import type { WeaponSetNodes } from "../../tree/draw/weapon-sets";
import { drawTreeBackground } from "./backgrounds/backgrounds";
import { nodeArtInput } from "./nodes/node-pass";

/** The part of the tree draw state that the sprite layers read. */
interface SpritePassState extends JewelRingState {
  readonly graph: TreeGraphView;
  readonly allocated: ReadonlySet<number>;
  /** The nodes whose unlock constraint is unmet. Upstream does not draw them. */
  readonly locked?: ReadonlySet<number> | undefined;
  /** The pointer is on the unallocated Unseen Path, which shows the nodes that it unlocks. */
  readonly unseenPathHover?: boolean | undefined;
  /**
   * The pointer is on the unallocated Unseen Path and a path reaches it. Upstream then draws the
   * frames and connectors of the nodes that it unlocks green.
   */
  readonly unseenPathTint?: boolean | undefined;
  /** The unallocated nodes of the previewed path. */
  readonly path: ReadonlySet<number>;
  readonly annotations?: TreeAnnotationIndex | undefined;
  /** The nodes of weapon set 1 and 2. Their allocated sprite nodes get a ring in set colors. */
  readonly weaponSets?: WeaponSetNodes | undefined;
  /** The sprites of the active game. Without them the tree draws plain shapes. */
  readonly sprites?: TreeSprites | undefined;
  /** The item text of the jewel in each socket, by node ID. It picks the socket art. */
  readonly socketJewels?: ReadonlyMap<number, string> | undefined;
  /** Active build base class name (used for `PoE` 2 center class art). */
  readonly className?: string | null | undefined;
  /** Active build ascendancy name (used for `PoE` 2 center ascendancy art). */
  readonly ascendancyName?: string | null | undefined;
  /** Ring radii by node kind, in tree units. `NODE_RADIUS` when absent; larger for sprites. */
  readonly nodeRadii?: Readonly<Record<TreeNodeKind, number>> | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

/** The colors of the path and hover rings. */
interface RingColors {
  readonly path: string;
  readonly hover: string;
}

/** A class start's art reaches well past its ring radius, in tree units. */
const START_ART_REACH = 340;
const NODE_CULL_MARGIN = 1.8;
const RING_GAP = 3;
const RING_WIDTH = 2;
const CONQUERED_SHARE = 0.9;

/** The sprites to draw nodes with. Absent without a manifest. */
function nodeSprites(state: SpritePassState): TreeSprites | undefined {
  return state.sprites;
}

/** With node sprites, the overlay rings draw around the larger sprite frames. */
function withSpriteRadii<State extends SpritePassState>(state: State): State {
  const sprites = nodeSprites(state);
  if (sprites === undefined) {
    return state;
  }
  return { ...state, nodeRadii: SPRITE_NODE_RADII[sprites.game] };
}

const NO_JEWEL_RADII: ReadonlyMap<number, JewelRadius> = new Map();
const NO_FIXED_RADII: Readonly<Record<string, number>> = {};

/**
 * Draws the rings as upstream art with sprites. The rings without art, and all rings without
 * sprites, draw as plain outlines.
 */
function drawRings(
  ctx: CanvasRenderingContext2D,
  state: SpritePassState,
  rings: ReturnType<typeof jewelRings>,
): void {
  let plain = rings;
  if (state.sprites !== undefined) {
    const fixedRadii = state.fixedJewelRadii ?? state.graph.fixed_jewel_radii ?? NO_FIXED_RADII;
    plain = drawJewelRingArt(ctx, state.sprites, rings, { ...state, fixedRadii });
  }
  if (plain.length > 0) {
    drawJewelRings(ctx, plain, state.nodeById, state.view, state.size);
  }
}

/** Draws only the fixed radius rings of a hovered socket, without the rings of socketed jewels. */
function drawHoverJewelRings(ctx: CanvasRenderingContext2D, state: SpritePassState): void {
  const rings = jewelRings({
    ...state,
    fixedJewelRadii: state.fixedJewelRadii ?? state.graph.fixed_jewel_radii,
    jewelRadii: NO_JEWEL_RADII,
  });
  drawRings(ctx, state, rings);
}

/** Draws the jewel radius rings of the socketed jewels, and of a hovered socket. */
function drawJewelLayer(ctx: CanvasRenderingContext2D, state: SpritePassState): void {
  const rings = jewelRings({
    ...state,
    fixedJewelRadii: state.fixedJewelRadii ?? state.graph.fixed_jewel_radii,
  });
  drawRings(ctx, state, rings);
}

/** The art behind allocated masteries and notables. It draws below the edges, as upstream. */
function drawNodeEffects(ctx: CanvasRenderingContext2D, state: SpritePassState): void {
  const sprites = nodeSprites(state);
  if (sprites === undefined) {
    return;
  }
  const canvas = { scale: state.view.scale, size: state.size };
  for (const id of state.allocated) {
    const node = state.nodeById.get(id);
    if (node?.active_effect_image !== undefined && state.locked?.has(id) !== true) {
      drawNodeEffect(ctx, sprites, nodeArtInput(state, node), project(state.view, node), canvas);
    }
  }
}

/** Draws the art under the edges: the background art, then the art of allocated masteries. */
function drawSpriteUnderlay(ctx: CanvasRenderingContext2D, state: SpritePassState): void {
  if (state.sprites === undefined) {
    return;
  }
  drawTreeBackground(ctx, state.sprites, state);
  drawNodeEffects(ctx, state);
}

/**
 * Starts a frame: fills the canvas with `background`, draws the sprite art under the edges, and
 * returns the state with the ring radii of the sprite nodes.
 */
function beginTreeFrame<State extends SpritePassState>(
  ctx: CanvasRenderingContext2D,
  drawn: State,
  background: string,
): State {
  const state = withSpriteRadii(drawn);
  ctx.fillStyle = background;
  ctx.fillRect(0, 0, state.size.width, state.size.height);
  drawSpriteUnderlay(ctx, state);
  return state;
}

function strokeRing(
  ctx: CanvasRenderingContext2D,
  center: Point,
  radius: number,
  color: string,
): void {
  ctx.beginPath();
  ctx.arc(center.x, center.y, radius, 0, TAU);
  ctx.strokeStyle = color;
  ctx.lineWidth = RING_WIDTH;
  ctx.stroke();
}

/** The weapon set ring and the Legion mark of a timeless jewel conquest. */
function paintSetAndConquest(
  ctx: CanvasRenderingContext2D,
  state: SpritePassState,
  node: TreeNodeView,
  disc: { readonly center: Point; readonly radius: number },
): void {
  const set = weaponSetOf(state.weaponSets ?? NO_WEAPON_SETS, node.id);
  if (set !== undefined && state.allocated.has(node.id)) {
    strokeRing(ctx, disc.center, disc.radius, WEAPON_SET_COLORS[set].edge);
  }
  const timeless = state.annotations?.timeless.get(node.id);
  if (timeless !== undefined) {
    drawConqueredMark(ctx, disc.center, disc.radius * CONQUERED_SHARE, timeless.replaced);
  }
}

/** The center and the ring radius of a sprite node, in pixels. */
function spriteDisc(
  state: SpritePassState,
  node: TreeNodeView,
  sprites: TreeSprites,
): { readonly center: Point; readonly radius: number } {
  const radius = SPRITE_NODE_RADII[sprites.game][node.kind] * state.view.scale;
  return { center: project(state.view, node), radius };
}

/** How far the art of the node reaches from its center, in pixels. */
function reachOf(node: TreeNodeView, radius: number, scale: number): number {
  if (node.kind === "start") {
    return Math.max(radius, START_ART_REACH * scale);
  }
  return radius * NODE_CULL_MARGIN;
}

/** The path and hover rings around a sprite node. */
function paintPathAndHover(
  ctx: CanvasRenderingContext2D,
  state: SpritePassState,
  node: TreeNodeView,
  ring: { readonly center: Point; readonly radius: number; readonly colors: RingColors },
): void {
  if (state.path.has(node.id)) {
    strokeRing(ctx, ring.center, ring.radius, ring.colors.path);
  }
  if (state.hoverId === node.id) {
    strokeRing(ctx, ring.center, ring.radius, ring.colors.hover);
  }
}

/** The rings around a sprite node, in drawing order. */
function paintSpriteRings(
  ctx: CanvasRenderingContext2D,
  state: SpritePassState,
  node: TreeNodeView,
  ring: { readonly center: Point; readonly radius: number; readonly colors: RingColors },
): void {
  paintSetAndConquest(ctx, state, node, ring);
  paintPathAndHover(ctx, state, node, { ...ring, radius: ring.radius + RING_GAP });
}

function drawVisibleSpriteNode(
  ctx: CanvasRenderingContext2D,
  state: SpritePassState,
  sprites: TreeSprites,
  node: TreeNodeView,
  colors: RingColors,
): boolean {
  const { center, radius } = spriteDisc(state, node, sprites);
  if (isOffscreen(center, reachOf(node, radius, state.view.scale), state.size)) {
    return true;
  }
  const outcome = drawSpriteNode(ctx, sprites, nodeArtInput(state, node), center, state.view.scale);
  if (outcome === "fallback") {
    return false;
  }
  if (outcome === "drawn") {
    paintSpriteRings(ctx, state, node, { center, colors, radius });
  }
  return true;
}

/**
 * Draws the node as sprites, with its rings. Returns false when the node has no art ready, or
 * below the level of detail: the caller then draws the plain node.
 */
function drawSpriteNodeOf(
  ctx: CanvasRenderingContext2D,
  state: SpritePassState,
  node: TreeNodeView,
  colors: RingColors,
): boolean {
  const sprites = nodeSprites(state);
  if (sprites === undefined) {
    return false;
  }
  return drawVisibleSpriteNode(ctx, state, sprites, node, colors);
}

export { beginTreeFrame, drawHoverJewelRings, drawJewelLayer, drawSpriteNodeOf, withSpriteRadii };
export type { SpritePassState };
