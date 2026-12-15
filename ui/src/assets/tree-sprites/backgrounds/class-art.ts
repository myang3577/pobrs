// Canvas art helpers take context, sprites, and state, with literal positions and short ternaries.
/* oxlint-disable eslint/max-params, eslint/no-magic-numbers, eslint/no-ternary */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Art, Canvas, TreeSprites } from "../sprite-art";
import type { Point, Size } from "../../../tree/tree-geometry";
import type { TreeClassBackgroundView, TreeGraphView, TreeNodeView } from "../../../backend/types";
import {
  artSize,
  drawArtAt,
  drawRotatedArtAt,
  isBoxOffscreen,
  scaleSize,
  spriteArt,
  uiImage,
} from "../sprite-art";
import { activeAscendancies } from "../../../tree/draw/ascendancy-labels";
import { poe1AscendancyArt } from "../nodes/poe1-node-art";
import { project } from "../../../tree/tree-geometry";

/** What the background art depends on. */
interface BackgroundState extends Canvas {
  readonly graph: TreeGraphView;
  readonly allocated: ReadonlySet<number>;
  /** The pointer is on the unallocated Unseen Path, which shows the nodes that it unlocks. */
  readonly unseenPathHover?: boolean | undefined;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  /** Active build base class name (matches `PoE` 2 `class_backgrounds`). */
  readonly className?: string | null | undefined;
  /** Active build ascendancy name (draws the ascendancy portrait in the `PoE` 2 wheel). */
  readonly ascendancyName?: string | null | undefined;
}

const UNASCENDED_NAMES = new Set(["", "none", "unascended"]);

function explicitAscendancy(state: BackgroundState): string | undefined {
  const raw = state.ascendancyName?.trim();
  return raw === undefined || UNASCENDED_NAMES.has(raw.toLowerCase()) ? undefined : raw;
}

function activeOf(state: BackgroundState): ReadonlySet<string> {
  const allocated = activeAscendancies(state.allocated, state.nodeById);
  const selected = explicitAscendancy(state);
  return selected === undefined || allocated.has(selected)
    ? allocated
    : new Set([...allocated, selected]);
}

const INACTIVE_ALPHA = 0.5;
const IMAGE_SCALE = 2.66;
const POE2_TREE_WHEEL_RADIUS = 2000;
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

function classIllustration(
  sprites: TreeSprites,
  state: BackgroundState,
): { readonly at: Point; readonly image: HTMLImageElement } | undefined {
  const item = CLASS_ILLUSTRATIONS[classStart(state)?.name.toUpperCase() ?? ""];
  if (item === undefined) {
    return undefined;
  }
  const listed = sprites.manifest.extra_images.some((extra) =>
    extra.image.endsWith(`/${item.stem}.png`),
  );
  const image = uiImage(sprites, `Background${item.stem}`);
  return listed && image !== undefined ? { at: item, image } : undefined;
}

function drawClassIllustration(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  state: BackgroundState,
): void {
  const item = classIllustration(sprites, state);
  if (item === undefined) {
    return;
  }
  const world: Size = {
    height: item.image.naturalHeight * IMAGE_SCALE,
    width: item.image.naturalWidth * IMAGE_SCALE,
  };
  const center = project(state.view, item.at);
  const size = scaleSize(world, state.view.scale);
  if (!isBoxOffscreen(center, size, state.size)) {
    ctx.drawImage(
      item.image,
      center.x - size.width / 2,
      center.y - size.height / 2,
      size.width,
      size.height,
    );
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
  return background === undefined
    ? undefined
    : spriteArt(sprites, { category: "ascendancyBackground", key: background.image });
}

function findAscendancyBackground(
  backgrounds: readonly TreeClassBackgroundView[],
  state: BackgroundState,
  active: ReadonlySet<string>,
): TreeClassBackgroundView | undefined {
  const selected = explicitAscendancy(state)?.toLowerCase();
  const byBuild =
    selected === undefined
      ? undefined
      : backgrounds.find((background) => background.ascendancy_name?.toLowerCase() === selected);
  return byBuild ?? backgrounds.find((background) => active.has(background.ascendancy_name ?? ""));
}

function poe2ActiveClass(
  backgrounds: readonly TreeClassBackgroundView[],
  state: BackgroundState,
  ascendancy: TreeClassBackgroundView | undefined,
): string | undefined {
  const explicit = state.className?.trim().toLowerCase();
  const byClass =
    explicit === undefined || explicit === ""
      ? undefined
      : backgrounds.find((background) => background.class_name.toLowerCase() === explicit);
  if (byClass !== undefined) {
    return byClass.class_name;
  }
  if (ascendancy !== undefined) {
    return ascendancy.class_name;
  }
  const start = classStart(state)?.name.toLowerCase();
  return backgrounds.find((background) => background.class_name.toLowerCase() === start)
    ?.class_name;
}

function poe2ClassStart(
  state: BackgroundState,
  className: string | undefined,
): TreeNodeView | undefined {
  const allocatedStart = classStart(state);
  if (allocatedStart !== undefined) {
    return allocatedStart;
  }
  const target = className?.trim().toLowerCase();
  return target === undefined || target === ""
    ? undefined
    : state.graph.nodes.find(
        (node) =>
          node.kind === "start" &&
          node.ascendancy_name === null &&
          node.name.toLowerCase() === target,
      );
}

function drawActiveTreeWheel(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  center: Point,
  wheelSize: Size,
  className: string | undefined,
  state: BackgroundState,
): void {
  const active = spriteArt(sprites, { category: "groupBackground", key: "BGTreeActive" });
  const start = className === undefined ? undefined : poe2ClassStart(state, className);
  if (active !== undefined && start !== undefined) {
    const angleRad = Math.atan2(start.y - center.y, start.x - center.x) + Math.PI / 2;
    drawRotatedArtAt(ctx, active, center, wheelSize, angleRad, state);
  }
}

function drawTreeWheel(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  center: Point | undefined,
  className: string | undefined,
  state: BackgroundState,
): void {
  if (center === undefined) {
    return;
  }
  const wheelSize: Size = { height: POE2_TREE_WHEEL_RADIUS * 2, width: POE2_TREE_WHEEL_RADIUS * 2 };
  drawActiveTreeWheel(ctx, sprites, center, wheelSize, className, state);
  const wheel = spriteArt(sprites, { category: "groupBackground", key: "BGTree" });
  if (wheel !== undefined) {
    drawArtAt(ctx, wheel, center, wheelSize, state);
  }
}

function drawPoe2Class(
  ctx: CanvasRenderingContext2D,
  sprites: TreeSprites,
  backgrounds: readonly TreeClassBackgroundView[],
  state: BackgroundState,
): void {
  const ascendancy = findAscendancyBackground(backgrounds, state, activeOf(state));
  const className = poe2ActiveClass(backgrounds, state, ascendancy);
  const bases = backgrounds.filter((bg) => bg.ascendancy_name === undefined);
  const base = bases.find((bg) => bg.class_name === className);
  const centerArt = classBackgroundArt(sprites, ascendancy ?? base);
  const anchor = base ?? bases[0];
  if (anchor !== undefined && centerArt !== undefined) {
    drawArtAt(
      ctx,
      centerArt,
      anchor,
      { height: anchor.height * 2, width: anchor.width * 2 },
      state,
    );
  }
  drawTreeWheel(ctx, sprites, anchor, className, state);
}

function shownAscendancies(
  backgrounds: readonly TreeClassBackgroundView[],
  active: ReadonlySet<string>,
): readonly TreeClassBackgroundView[] {
  const byPlace = new Map<string, TreeClassBackgroundView>();
  for (const bg of backgrounds) {
    const name = bg.ascendancy_name;
    const place = `${bg.x},${bg.y}`;
    if (name !== undefined && (!byPlace.has(place) || active.has(name))) {
      byPlace.set(place, bg);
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
  for (const bg of shownAscendancies(backgrounds, active)) {
    const art = classBackgroundArt(sprites, bg);
    if (art !== undefined) {
      ctx.globalAlpha = active.has(bg.ascendancy_name ?? "") ? 1 : INACTIVE_ALPHA;
      drawArtAt(ctx, art, bg, { height: bg.height * 2, width: bg.width * 2 }, state);
    }
  }
  ctx.globalAlpha = 1;
}

export { drawPoe1ClassArt, drawPoe2ClassArt };
export type { BackgroundState };
