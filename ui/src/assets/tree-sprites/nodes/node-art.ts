import type { GameAssetManifest, TreeNodeView } from "../../../backend/types";
import type { SpriteRef } from "../sprite-art";
import type { Tint } from "../tint";

/** The frame state of a node, as upstream: allocated (or hovered), on the path, or neither. */
type FrameState = "alloc" | "path" | "unalloc";

/** What the art of a node depends on. */
interface NodeArtInput {
  readonly node: TreeNodeView;
  readonly allocated: boolean;
  readonly state: FrameState;
  /**
   * The icon draws in full color: the node is allocated, or it has the name of the hovered node.
   * Else a `PoE` 2 icon draws half gray.
   */
  readonly fullIcon: boolean;
  /** An allocated node is next to the node. Masteries then show their connected icon. */
  readonly connected: boolean;
  /** An item anoints the node. */
  readonly anointed: boolean;
  /** The node is a socket of a mounted `PoE` 1 cluster jewel. */
  readonly clusterSocket: boolean;
  /** The item text of the jewel in the socket. */
  readonly jewel?: string | undefined;
  /** The upstream tint of the frame. Untinted when absent. */
  readonly frameTint?: Tint | undefined;
}

/** The sprites of a node, in drawing order. Each is absent when the node has no such art. */
interface NodeArt {
  /** Background art of an allocated mastery. */
  readonly effect?: SpriteRef | undefined;
  readonly icon?: SpriteRef | undefined;
  /** Square skill icons are clipped to a circle. Mastery and socket art is not. */
  readonly clipIcon: boolean;
  readonly frame?: SpriteRef | undefined;
  /** The jewel in the socket, drawn above the frame. */
  readonly jewel?: SpriteRef | undefined;
  /** True when the node intentionally renders nothing in sprite mode (for example PoE 2 start). */
  readonly hidden?: boolean | undefined;
}

/** Upstream frame suffixes by state: `Allocated`, `CanAllocate`, and `Unallocated` or `Normal`. */
function frameSuffix(state: FrameState, unallocated: string): string {
  if (state === "alloc") {
    return "Allocated";
  }
  if (state === "path") {
    return "CanAllocate";
  }
  return unallocated;
}

/** The first category of `categories` that has `key`. */
function categoryWith(
  manifest: GameAssetManifest,
  categories: readonly string[],
  key: string,
): string | undefined {
  return categories.find((category) => manifest.tree_sprites[category]?.[key] !== undefined);
}

/** A sprite reference, when the category has the key. */
function refIn(
  manifest: GameAssetManifest,
  category: string,
  key: string | undefined,
): SpriteRef | undefined {
  if (key === undefined || manifest.tree_sprites[category]?.[key] === undefined) {
    return undefined;
  }
  return { category, key };
}

/** The reference drawn at `radius` tree units, as upstream `PoE` 2 target sizes. */
function sized(ref: SpriteRef | undefined, radius: number): SpriteRef | undefined {
  if (ref === undefined) {
    return undefined;
  }
  return { ...ref, radius };
}

const SEPARATOR_LINE = /^-{4,}$/u;
const HEADER_META_LINE = /^(?:Item Class|Rarity):/iu;
const METADATA_LINE = /^[A-Za-z][A-Za-z ]*:/u;
const WORD_CHAR = /[A-Za-z0-9]/u;
const NOT_FOUND = -1;
const NEXT_INDEX = 1;
const START_INDEX = 0;

function isHeaderTerminator(line: string): boolean {
  return SEPARATOR_LINE.test(line) || (METADATA_LINE.test(line) && !HEADER_META_LINE.test(line));
}

/** Non-empty title/base header lines of an item, before the first separator or metadata line. */
function itemHeaderLines(text: string): readonly string[] {
  const header: string[] = [];
  for (const raw of text.split(/\r?\n/u)) {
    const line = raw.trim();
    if (isHeaderTerminator(line)) {
      break;
    }
    if (line !== "" && !HEADER_META_LINE.test(line)) {
      header.push(line);
    }
  }
  return header;
}

function isWordBoundary(char: string | undefined): boolean {
  return char === undefined || !WORD_CHAR.test(char);
}

function charBefore(line: string, idx: number): string | undefined {
  if (idx > START_INDEX) {
    return line[idx - NEXT_INDEX];
  }
  return undefined;
}

function hasPhraseBounds(line: string, idx: number, length: number): boolean {
  return isWordBoundary(charBefore(line, idx)) && isWordBoundary(line[idx + length]);
}

function findBoundedPhrase(line: string, phrase: string, from: number): boolean {
  const idx = line.indexOf(phrase, from);
  if (idx === NOT_FOUND) {
    return false;
  }
  if (hasPhraseBounds(line, idx, phrase.length)) {
    return true;
  }
  return findBoundedPhrase(line, phrase, idx + NEXT_INDEX);
}

/** Returns true when `line` contains `phrase` bounded by non-alphanumeric characters or ends. */
function containsWholePhrase(line: string, phrase: string): boolean {
  if (phrase === "") {
    return false;
  }
  return findBoundedPhrase(line, phrase, START_INDEX);
}

export { categoryWith, containsWholePhrase, frameSuffix, itemHeaderLines, refIn, sized };
export type { FrameState, NodeArt, NodeArtInput };
