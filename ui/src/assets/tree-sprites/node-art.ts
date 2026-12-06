import type { GameAssetManifest, TreeNodeView } from "../../backend/types";
import type { SpriteRef } from "./sprite-art";

/** The frame state of a node, as upstream: allocated (or hovered), on the path, or neither. */
type FrameState = "alloc" | "path" | "unalloc";

/** What the art of a node depends on. */
interface NodeArtInput {
  readonly node: TreeNodeView;
  readonly allocated: boolean;
  readonly state: FrameState;
  /** An allocated node is next to the node. Masteries then show their connected icon. */
  readonly connected: boolean;
  /** An item anoints the node. */
  readonly anointed: boolean;
  /** The node is a socket of a mounted `PoE` 1 cluster jewel. */
  readonly clusterSocket: boolean;
  /** The item text of the jewel in the socket. */
  readonly jewel?: string | undefined;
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

/** The lines of an item text, trimmed. */
function itemLines(text: string): readonly string[] {
  return text.split(/\r?\n/u).map((line) => line.trim());
}

export { categoryWith, frameSuffix, itemLines, refIn, sized };
export type { FrameState, NodeArt, NodeArtInput };
