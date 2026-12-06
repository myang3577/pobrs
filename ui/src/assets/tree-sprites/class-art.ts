// Canvas helpers take the context, the sprites, and the state.
/* oxlint-disable eslint/max-params */

// Upstream positions and sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two alphas or sprites more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Art, Canvas, TreeSprites } from "./sprite-art";
import type { Point, Size } from "../../tree/tree-geometry";
import type { TreeClassBackgroundView, TreeGraphView, TreeNodeView } from "../../backend/types";
import { artSize, drawArtAt, isBoxOffscreen, scaleSize, spriteArt, uiImage } from "./sprite-art";
import { activeAscendancies } from "../../tree/draw/ascendancy-labels";
import { poe1AscendancyArt } from "./poe1-node-art";
import { project } from "../../tree/tree-geometry";

/** What the background art depends on. */
interface BackgroundState extends Canvas {
  readonly graph: TreeGraphView;
  readonly allocated: ReadonlySet<number>;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  /** Active build base class name (matches `PoE` 2 `class_backgrounds`). */
  readonly className?: string | null | undefined;
  /** Active build ascendancy name (draws the ascendancy portrait in the `PoE` 2 wheel). */
  readonly ascendancyName?: string | null | undefined;
}

const UNASCENDED_NAMES = new Set(["", "none", "unascended"]);

/** Normalized ascendancy name from build state, or `undefined` when unascended. */
function explicitAscendancy(state: BackgroundState): string | undefined {
  const raw = state.ascendancyName?.trim();
  if (raw === undefined || UNASCENDED_NAMES.has(raw.toLowerCase())) {
    return undefined;
  }
  return raw;
}

/** The ascendancies with an allocated node or selected on the build. */
function activeOf(state: BackgroundState): ReadonlySet<string> {
  const allocated = activeAscendancies(state.allocated, state.nodeById);
  const selected = explicitAscendancy(state);
  if (selected === undefined || allocated.has(selected)) {
    return allocated;
  }
  return new Set([...allocated, selected]);
}

/** Upstream draws the art of other ascendancies at half brightness. */
const INACTIVE_ALPHA = 0.5;
/** Upstream `PoE` 1 draws natural-size images at 2.66 tree units per pixel. */
const IMAGE_SCALE = 2.66;
/** Half size of the `PoE` 2 `BGTree` wheel, from the `bg` size of the upstream class data. */
const POE2_TREE_WHEEL_RADIUS = 2000;

/**
 * The base class illustration of each `PoE` 1 class start node and its upstream center. Upstream
 * `PassiveTreeView.lua` draws the one of the current class.
 */
const CLASS_ILLUSTRATIONS: Readonly<Record<string, { readonly stem: string } & Point>> = {
  DUELIST: { stem: "StrDex", x: -150, y: 2350 },
  MARAUDER: { stem: "Str", x: -2750, y: 1600 },
  RANGER: { stem: "Dex", x: 2550, y: 1600 },
  SIX: { stem: "DexInt", x: 2350, y: -1950 },
  TEMPLAR: { stem: "StrInt", x: -2100, y: -1500 },
  WITCH: { stem: "Int", x: -250, y: -2200 },
};

/** The allocated class start node. */
function classStart(state: BackgroundState): TreeNodeView | undefined {
  for (const id of state.allocated) {
    const node = state.nodeById.get(id);
    if (node?.kind === "start" && node.ascendancy_name === null) {
      return node;
    }
  }
  return undefined;
}

/** The illustration image of the current `PoE` 1 class, where `extra_images` lists it. */
function classIllustration(
  sprites: TreeSprites,
  state: BackgroundState,
): { readonly image: HTMLImageElement; readonly at: Point } | undefined {
  const illustration = CLASS_ILLUSTRATIONS[classStart(state)?.name.toUpperCase() ?? ""];
  if (illustration === undefined) {
    return undefined;
  }
  const listed = sprites.manifest.extra_images.some((extra) =>
    extra.image.endsWith(`/${illustration.stem}.png`),
  );
  const image = uiImage(sprites, `Background${illustration.stem}`);
  return listed && image !== undefined ? { at: illustration, image } : undefined;
}

function drawClassIllustration(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  state: BackgroundState,
): void {
  const illustration = classIllustration(sprites, state);
  if (illustration === undefined) {
    return;
  }
  const { image } = illustration;
  const world: Size = {
    height: image.naturalHeight * IMAGE_SCALE,
    width: image.naturalWidth * IMAGE_SCALE,
  };
  const center = project(state.view, illustration.at);
  const size = scaleSize(world, state.view.scale);
  if (!isBoxOffscreen(center, size, state.size)) {
    const left = center.x - size.width / 2;
    ctx.drawImage(image, left, center.y - size.height / 2, size.width, size.height);
  }
}

const ascendancyStarts = new WeakMap<readonly TreeNodeView[], readonly TreeNodeView[]>();

function ascendancyStartsOf(nodes: readonly TreeNodeView[]): readonly TreeNodeView[] {
  let starts = ascendancyStarts.get(nodes);
  if (starts === undefined) {
    starts = nodes.filter((node) => node.kind === "start" && node.ascendancy_name !== null);
    ascendancyStarts.set(nodes, starts);
  }
  return starts;
}

/** The class illustration and the `Classes<Name>` art of each `PoE` 1 ascendancy. */
function drawPoe1ClassArt(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  state: BackgroundState,
): void {
  drawClassIllustration(ctx, sprites, state);
  const active = activeOf(state);
  for (const start of ascendancyStartsOf(state.graph.nodes)) {
    const name = start.ascendancy_name ?? "";
    const art = spriteArt(sprites, poe1AscendancyArt(sprites.manifest, name));
    if (art !== undefined) {
      ctx.globalAlpha = active.has(name) ? 1 : INACTIVE_ALPHA;
      drawArtAt(ctx, art, start, artSize(sprites.game, art.rect), state);
    }
  }
  ctx.globalAlpha = 1;
}

function classBackgroundArt(
  sprites: TreeSprites,
  background: TreeClassBackgroundView | undefined,
): Art | undefined {
  if (background === undefined) {
    return undefined;
  }
  return spriteArt(sprites, { category: "ascendancyBackground", key: background.image });
}

/** The size of a `PoE` 2 class background. Upstream draws `width` and `height` as half sizes. */
function classBackgroundSize(background: TreeClassBackgroundView): Size {
  return { height: background.height * 2, width: background.width * 2 };
}

function findAscendancyBackground(
  backgrounds: readonly TreeClassBackgroundView[],
  state: BackgroundState,
  active: ReadonlySet<string>,
): TreeClassBackgroundView | undefined {
  const selected = explicitAscendancy(state)?.toLowerCase();
  if (selected !== undefined) {
    const byBuild = backgrounds.find(
      (background) => background.ascendancy_name?.toLowerCase() === selected,
    );
    if (byBuild !== undefined) {
      return byBuild;
    }
  }
  return backgrounds.find((background) => active.has(background.ascendancy_name ?? ""));
}

/** Resolves the active `PoE` 2 class name from build state, active ascendancy, or start node. */
function poe2ActiveClass(
  backgrounds: readonly TreeClassBackgroundView[],
  state: BackgroundState,
  ascendancy: TreeClassBackgroundView | undefined,
): string | undefined {
  const explicitClass = state.className?.trim().toLowerCase();
  if (explicitClass !== undefined && explicitClass !== "") {
    const matched = backgrounds.find(
      (background) => background.class_name.toLowerCase() === explicitClass,
    );
    if (matched !== undefined) {
      return matched.class_name;
    }
  }
  if (ascendancy !== undefined) {
    return ascendancy.class_name;
  }
  const start = classStart(state)?.name.toLowerCase();
  return backgrounds.find((background) => background.class_name.toLowerCase() === start)
    ?.class_name;
}

/** The `BGTree` wheel at the class background center, as upstream draws it. */
function drawTreeWheel(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  center: Point | undefined,
  state: BackgroundState,
): void {
  const wheel = spriteArt(sprites, { category: "ascendancyBackground", key: "BGTree" });
  if (wheel !== undefined && center !== undefined) {
    const diameter = POE2_TREE_WHEEL_RADIUS * 2;
    drawArtAt(ctx, wheel, center, { height: diameter, width: diameter }, state);
  }
}

/**
 * The center class or active ascendancy portrait and the `BGTree` wheel of `PoE` 2, matching
 * upstream `PassiveTreeView.lua:608-630`.
 */
function drawPoe2Class(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  backgrounds: readonly TreeClassBackgroundView[],
  state: BackgroundState,
): void {
  const active = activeOf(state);
  const ascendancy = findAscendancyBackground(backgrounds, state, active);
  const className = poe2ActiveClass(backgrounds, state, ascendancy);
  const bases = backgrounds.filter((background) => background.ascendancy_name === undefined);
  const base = bases.find((background) => background.class_name === className);
  const centerArt = classBackgroundArt(sprites, ascendancy ?? base);
  const anchor = base ?? bases[0];
  if (anchor !== undefined && centerArt !== undefined) {
    drawArtAt(ctx, centerArt, anchor, classBackgroundSize(anchor), state);
  }
  drawTreeWheel(ctx, sprites, anchor, state);
}

/**
 * The ascendancy backgrounds to draw. Of ascendancies at the same place, such as replacement
 * ascendancies, only the active one or else the first draws.
 */
function shownAscendancies(
  backgrounds: readonly TreeClassBackgroundView[],
  active: ReadonlySet<string>,
): readonly TreeClassBackgroundView[] {
  const byPlace = new Map<string, TreeClassBackgroundView>();
  for (const background of backgrounds) {
    const name = background.ascendancy_name;
    const place = `${background.x},${background.y}`;
    if (name !== undefined && (!byPlace.has(place) || active.has(name))) {
      byPlace.set(place, background);
    }
  }
  return [...byPlace.values()];
}

/** The class art, the tree wheel, and the ascendancy art of `PoE` 2. */
function drawPoe2ClassArt(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  state: BackgroundState,
): void {
  const backgrounds = state.graph.class_backgrounds ?? [];
  const active = activeOf(state);
  drawPoe2Class(ctx, sprites, backgrounds, state);
  for (const background of shownAscendancies(backgrounds, active)) {
    const art = classBackgroundArt(sprites, background);
    if (art !== undefined) {
      ctx.globalAlpha = active.has(background.ascendancy_name ?? "") ? 1 : INACTIVE_ALPHA;
      drawArtAt(ctx, art, background, classBackgroundSize(background), state);
    }
  }
  ctx.globalAlpha = 1;
}

export { drawPoe1ClassArt, drawPoe2ClassArt };
export type { BackgroundState };
