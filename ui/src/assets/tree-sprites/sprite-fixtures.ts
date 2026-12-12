// Test fixtures: a small asset manifest, fake loaded images, and a recording canvas context.

// Indexes, zero, one, and sprite sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fakes implement only the parts of the DOM types that the drawing code reads.
/* oxlint-disable typescript/no-unsafe-type-assertion */

// Sprite rectangles use the `w` and `h` names of the Rust JSON contract.
/* oxlint-disable eslint/id-length */

// A ternary picks one of two fixture values more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

import type { Game, GameAssetManifest, SpriteRect, TreeNodeView } from "../../backend/types";
import type { TreeSprites } from "./sprite-art";

type SpriteTable = Record<string, Record<string, SpriteRect>>;

function rect(sheet: string, w: number, h = w): SpriteRect {
  return { h, sheet, w, x: 0, y: 0 };
}

/** Sprite keys of upstream `PoE` 1 `3_30/sprites.lua`, one sheet per category. */
function poe1Sprites(): SpriteTable {
  const icon = "Art/2DArt/SkillIcons/passives/2handeddamage.png";
  return {
    ascendancy: {
      AscendancyFrameLargeAllocated: rect("tree/ascendancy-3.webp", 61),
      AscendancyFrameSmallAllocated: rect("tree/ascendancy-3.webp", 39),
      AscendancyFrameSmallCanAllocate: rect("tree/ascendancy-3.webp", 39),
      AscendancyFrameSmallNormal: rect("tree/ascendancy-3.webp", 39),
      AscendancyMiddle: rect("tree/ascendancy-3.webp", 31),
      ClassesSlayer: rect("tree/ascendancy-3.webp", 498),
    },
    azmeriBloodline: {
      AscendancyFrameSmallAllocated: rect("tree/azmeri-bloodline-3.webp", 39),
      CharmFrameAllocated: rect("tree/azmeri-bloodline-3.webp", 58),
      CharmFrameCanAllocate: rect("tree/azmeri-bloodline-3.webp", 58),
      CharmFrameNormal: rect("tree/azmeri-bloodline-3.webp", 58),
      CharmSocketActiveDex: rect("tree/azmeri-bloodline-3.webp", 58),
      CharmSocketActiveInt: rect("tree/azmeri-bloodline-3.webp", 58),
      CharmSocketActiveStr: rect("tree/azmeri-bloodline-3.webp", 58),
      ClassesPrimalist: rect("tree/azmeri-bloodline-3.webp", 567, 537),
      ClassesWarden: rect("tree/azmeri-bloodline-3.webp", 567, 537),
      ClassesWarlock: rect("tree/azmeri-bloodline-3.webp", 567, 537),
    },
    background: { Background2: rect("tree/background-3.png", 98) },
    frame: {
      AzmeriJewelFrameAllocated: rect("tree/frame-3.png", 58),
      AzmeriJewelFrameCanAllocate: rect("tree/frame-3.png", 58),
      AzmeriJewelFrameUnallocated: rect("tree/frame-3.png", 58),
      BlightedNotableFrameAllocated: rect("tree/frame-3.png", 58),
      JewelFrameAllocated: rect("tree/frame-3.png", 58),
      JewelFrameCanAllocate: rect("tree/frame-3.png", 58),
      JewelFrameUnallocated: rect("tree/frame-3.png", 58),
      JewelSocketAltActive: rect("tree/frame-3.png", 58),
      KeystoneFrameCanAllocate: rect("tree/frame-3.png", 83, 85),
      NotableFrameAllocated: rect("tree/frame-3.png", 58),
      NotableFrameUnallocated: rect("tree/frame-3.png", 58),
      PSSkillFrame: rect("tree/frame-3.png", 39),
      PSSkillFrameActive: rect("tree/frame-3.png", 39),
      PSSkillFrameHighlighted: rect("tree/frame-3.png", 39),
    },
    groupBackground: {
      PSGroupBackground1: rect("tree/group-background-3.png", 138),
      PSGroupBackground3: rect("tree/group-background-3.png", 283, 143),
    },
    jewel: {
      JewelSocketActiveBlightcore: rect("tree/jewel-3.png", 58),
      JewelSocketActiveBlue: rect("tree/jewel-3.png", 58),
      JewelSocketActiveRedAlt: rect("tree/jewel-3.png", 58),
    },
    keystoneInactive: { [icon]: rect("tree/skills-disabled-3.jpg", 53) },
    mastery: { "Art/2DArt/SkillIcons/passives/MasteryBlank.png": rect("tree/mastery-3.png", 50) },
    masteryActiveEffect: { "Art/Effect.png": rect("tree/mastery-active-effect-3.png", 400) },
    masteryActiveSelected: { "Art/Active.png": rect("tree/mastery-active-selected-3.png", 50) },
    masteryConnected: { "Art/Inactive.png": rect("tree/mastery-connected-3.png", 50) },
    masteryInactive: { "Art/Inactive.png": rect("tree/mastery-disabled-3.png", 50) },
    normalActive: { [icon]: rect("tree/skills-3.jpg", 26) },
    normalInactive: { [icon]: rect("tree/skills-disabled-3.jpg", 26) },
    notableActive: { [icon]: rect("tree/skills-3.jpg", 38) },
    notableInactive: { [icon]: rect("tree/skills-disabled-3.jpg", 38) },
    startNode: {
      PSStartNodeBackgroundInactive: rect("tree/group-background-3.png", 202),
      centermarauder: rect("tree/group-background-3.png", 241, 222),
    },
    trialmasterBloodline: {
      AscendancyFrameSmallAllocated: rect("tree/bloodline-3.webp", 39),
      ClassesTrialmaster: rect("tree/bloodline-3.webp", 498),
    },
  };
}

/** Sprite keys of upstream `PoE` 2 `0_5/tree.lua` `ddsCoords`, as the exporter names them. */
function poe2Sprites(): SpriteTable {
  const icon = "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds";
  return {
    ascendancyBackground: {
      BGTree: rect("tree/ascendancy-background_4008_4008.png", 1000),
      ClassesMonk: rect("tree/ascendancy-background_monk.png", 375),
      ClassesPathfinder: rect("tree/ascendancy-background_pathfinder.png", 375),
      ClassesRanger: rect("tree/ascendancy-background_1500_1500.png", 375),
      ClassesWarrior: rect("tree/ascendancy-background_warrior.png", 375),
    },
    groupBackground: {
      AscendancyMiddle: rect("tree/group-background_100_100.png", 90),
      JewelFrameAllocated: rect("tree/group-background_160_164.png", 151, 152),
      NotableFrameUnallocated: rect("tree/group-background_160_164.png", 151, 152),
      PSGroupBackground1: rect("tree/group-background_368_368.png", 359),
      PSSkillFrameActive: rect("tree/group-background_112_112.png", 102),
      PathfinderFrameSmallAllocated: rect("tree/group-background_168_172.png", 159, 160),
    },
    jewelSockets: {
      Megalomaniac: rect("tree/jewel-sockets_160_164.png", 151),
      Ruby: rect("tree/jewel-sockets_160_164.png", 151),
      Sapphire: rect("tree/jewel-sockets_160_164.png", 151),
      "Time-Lost Sapphire": rect("tree/jewel-sockets_160_164.png", 151),
    },
    skills: { [icon]: rect("tree/skills_128_128.png", 128) },
    skillsDisabled: { [icon]: rect("tree/skills-disabled_128_128.png", 128) },
  };
}

function manifestOf(game: Game, sprites: SpriteTable): GameAssetManifest {
  return {
    ascendancy_portraits: {},
    extra_images: [{ image: "Art/2DArt/BaseClassIllustrations/Str.png", x: -4560, y: 292 }],
    game,
    gem_backgrounds: {},
    gem_icons: {},
    tree_sprites: sprites,
    tree_version: game === "poe1" ? "3_30" : "0_5",
    ui_icons: {
      BackgroundStr: "ui/tree/BackgroundStr.png",
      ShadedInnerRing: "ui/ShadedInnerRing.png",
      ShadedOuterRing: "ui/ShadedOuterRing.png",
    },
    upstream_commit: "test",
  };
}

/** A loaded image of `width` by `height` pixels, recognized by its `src`. */
function fakeImage(src: string, width = 98, height = width): HTMLImageElement {
  return { naturalHeight: height, naturalWidth: width, src } as unknown as HTMLImageElement;
}

/** Sprites whose sheets are all loaded, except the sheets in `pending`. */
function loadedSprites(
  manifest: GameAssetManifest,
  pending: ReadonlySet<string> = new Set(),
): TreeSprites {
  return {
    game: manifest.game,
    image: (path) => (pending.has(path) ? undefined : fakeImage(path)),
    manifest,
  };
}

interface DrawImageCall {
  readonly src: string;
  readonly sx: number;
  readonly sy: number;
  readonly sw: number;
  readonly sh: number;
  readonly dx: number;
  readonly dy: number;
  readonly dw: number;
  readonly dh: number;
  /** The vertical scale of the transform at the call: -1 inside a vertical flip. */
  readonly flipY: number;
  /** Accumulated canvas rotation in radians at the call. */
  readonly rotation: number;
}

interface RecordingCanvas {
  readonly context: CanvasRenderingContext2D;
  readonly images: DrawImageCall[];
  readonly clips: number[];
  readonly patterns: string[];
  readonly fills: string[];
}

/** A context that records `drawImage`, clips, patterns, and fills. Other calls do nothing. */
function recordingCanvas(): RecordingCanvas {
  const images: DrawImageCall[] = [];
  const clips: number[] = [];
  const patterns: string[] = [];
  const fills: string[] = [];
  const flips: number[] = [1];
  const rotations: number[] = [0];
  const state: Record<string | symbol, unknown> = {};
  const calls: Record<string, (...args: never[]) => unknown> = {
    clip: () => clips.push(clips.length),
    createPattern: (image: HTMLImageElement) => {
      patterns.push(image.src);
      return { setTransform: (): void => undefined };
    },
    drawImage: (image: HTMLImageElement, ...args: number[]) => {
      const [sx = 0, sy = 0, sw = 0, sh = 0, dx = 0, dy = 0, dw = 0, dh = 0] =
        args.length === 8 ? args : [0, 0, 0, 0, ...args];
      images.push({
        dh,
        dw,
        dx,
        dy,
        flipY: flips.at(-1) ?? 1,
        rotation: rotations.at(-1) ?? 0,
        sh,
        src: image.src,
        sw,
        sx,
        sy,
      });
    },
    fill: () => {
      if (typeof state["fillStyle"] === "string") {
        fills.push(state["fillStyle"]);
      }
    },
    restore: () => {
      flips.pop();
      rotations.pop();
    },
    rotate: (angle: number) => {
      rotations.push((rotations.pop() ?? 0) + angle);
    },
    save: () => {
      flips.push(flips.at(-1) ?? 1);
      rotations.push(rotations.at(-1) ?? 0);
    },
    scale: (_x: number, y: number) => flips.push((flips.pop() ?? 1) * y),
  };
  const context = new Proxy(state, {
    get(target, property): unknown {
      if (typeof property === "string" && property in calls) {
        return calls[property];
      }
      if (property in target) {
        return target[property];
      }
      return (): void => undefined;
    },
    set(target, property, value: unknown): boolean {
      target[property] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { clips, context, fills, images, patterns };
}

function treeNode(id: number, overrides: Partial<TreeNodeView> = {}): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind: "normal",
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x: 0,
    y: 0,
    ...overrides,
  };
}

export { loadedSprites, manifestOf, poe1Sprites, poe2Sprites, recordingCanvas, treeNode };
export type { RecordingCanvas };
