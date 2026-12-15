// Ring numbers 1 and 2 are the upstream file names, and zero and one index a title.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two values more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Canvas images are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Art, TreeSprites } from "../sprite-art";
import { spriteArt, uiImage } from "../sprite-art";
import { conquerorType } from "./conqueror";

/** An image, or a part of a sheet, that a ring draws. */
interface RingImage {
  readonly image: CanvasImageSource;
  /** The part of the sheet. Undefined for the whole image. */
  readonly rect: Art["rect"] | undefined;
}

/**
 * The art around a socketed jewel, as upstream `PassiveTreeView.lua` `drawJewelRadius` picks
 * it: the two rings of a conqueror, no art, or the shaded rings.
 */
type SocketRingArt =
  | { readonly kind: "conqueror"; readonly first: RingImage; readonly second: RingImage }
  | { readonly kind: "none" }
  | { readonly kind: "shaded" };

const SHADED: SocketRingArt = { kind: "shaded" };
const NO_ART: SocketRingArt = { kind: "none" };

/** The `PoE` 1 ring art of each timeless jewel, by the start of its title. */
const POE1_RING_NAMES: readonly (readonly [title: string, conqueror: string])[] = [
  ["Brutal Restraint", "Maraketh"],
  ["Elegant Hubris", "EternalEmpire"],
  ["Glorious Vanity", "Vaal"],
  ["Lethal Pride", "Karui"],
  ["Militant Faith", "Templar"],
  ["Heroic Tragedy", "Kalguuran"],
];

/** The `legion` sprites of the `PoE` 2 rings. */
const POE2_RING_PATH = "art/textures/interface/2d/2dart/uiimages/ingame/";

/** A ring of the manifest: its image, or undefined while it loads. */
interface KnownRing {
  readonly image: RingImage | undefined;
}

function uiRing(sprites: TreeSprites, key: string): KnownRing | undefined {
  if (sprites.manifest.ui_icons[key] === undefined) {
    return undefined;
  }
  const image = uiImage(sprites, key);
  return { image: image === undefined ? undefined : { image, rect: undefined } };
}

function legionRing(sprites: TreeSprites, key: string): KnownRing | undefined {
  if (sprites.art.sprites["legion"]?.[key] === undefined) {
    return undefined;
  }
  return { image: spriteArt(sprites, { category: "legion", key }) };
}

function poe1Ring(sprites: TreeSprites, name: string, index: 1 | 2): KnownRing | undefined {
  return uiRing(sprites, `PassiveSkillScreen${name}JewelCircle${index}`);
}

function poe2Ring(sprites: TreeSprites, name: string, index: 1 | 2): KnownRing | undefined {
  return legionRing(sprites, `${POE2_RING_PATH}passiveskillscreen${name}jewelcircle${index}.dds`);
}

/**
 * The conqueror rings. Without them in the manifest, undefined. While they load, no art, so the
 * shaded rings never show in their place.
 */
function conquerorArt(
  first: KnownRing | undefined,
  second: KnownRing | undefined,
): SocketRingArt | undefined {
  if (first === undefined || second === undefined) {
    return undefined;
  }
  if (first.image === undefined || second.image === undefined) {
    return NO_ART;
  }
  return { first: first.image, kind: "conqueror", second: second.image };
}

/** The title of the jewel in `text`: its first line. */
function titleOf(text: string): string {
  return text.trimStart().split(/\r?\n/u, 1)[0]?.trim() ?? "";
}

function poe1RingArt(sprites: TreeSprites, text: string): SocketRingArt | undefined {
  // Upstream draws no radius art for a jewel of an Abyss conqueror.
  if (conquerorType("poe1", text)?.startsWith("abyss_") === true) {
    return NO_ART;
  }
  const title = titleOf(text);
  const name = POE1_RING_NAMES.find(([start]) => title.startsWith(start))?.[1];
  if (name === undefined) {
    return undefined;
  }
  return conquerorArt(poe1Ring(sprites, name, 1), poe1Ring(sprites, name, 2));
}

/** Upstream reads the conqueror type, and only the trees before 1.0 have the ring sprites. */
function poe2RingArt(sprites: TreeSprites, text: string): SocketRingArt | undefined {
  const type = conquerorType("poe2", text);
  if (type === undefined) {
    return undefined;
  }
  if (type === "abyss") {
    // Abyss has one ring, which draws twice.
    const ring = legionRing(
      sprites,
      `${POE2_RING_PATH}abyss/abysspassiveskillscreenjewelcircle1.dds`,
    );
    return conquerorArt(ring, ring);
  }
  const name = type === "kalguur" ? "kalguuran" : type;
  return conquerorArt(poe2Ring(sprites, name, 1), poe2Ring(sprites, name, 2));
}

/**
 * The art around the socketed jewel of item text `text`. A jewel without conqueror art, or whose
 * art the tree version does not have (`PoE` 2 1.0), gets the shaded rings.
 */
function socketRingArt(sprites: TreeSprites, text: string | undefined): SocketRingArt {
  if (text === undefined) {
    return SHADED;
  }
  const art = sprites.game === "poe1" ? poe1RingArt(sprites, text) : poe2RingArt(sprites, text);
  return art ?? SHADED;
}

export { socketRingArt };
export type { RingImage, SocketRingArt };
