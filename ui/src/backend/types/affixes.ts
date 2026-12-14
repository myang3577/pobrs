// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { BuildView } from "./index";

/** Slot kind of an item affix. */
type AffixType =
  | "corrupted"
  | "eater"
  | "enchant"
  | "exarch"
  | "implicit"
  | "prefix"
  | "scourge_downside"
  | "scourge_upside"
  | "suffix"
  | "synthesis";

/** Crafting source of an affix. */
type AffixSource =
  | "abyss_jewel"
  | "beastcraft"
  | "charm"
  | "cluster_jewel"
  | "corrupted"
  | "delve"
  | "desecrated"
  | "eldritch"
  | "emotion"
  | "enchantment"
  | "essence"
  | "explicit"
  | "flask"
  | "fossil"
  | "glimpse_of_chaos"
  | "graft"
  | "incursion"
  | "jewel"
  | "master"
  | "necropolis"
  | "prosperos_coin"
  | "rune_influenced"
  | "scourge"
  | "synthesis"
  | "tincture"
  | "veiled";

/** Filter parameters for `available_item_affixes`. */
interface AffixQuery {
  readonly affix_type?: AffixType | null | undefined;
  readonly source?: AffixSource | null | undefined;
  readonly search?: string | null | undefined;
}

/** One rollable or craftable tier within an affix group. */
interface AffixTierOption {
  readonly id: string;
  readonly affix_name: string;
  readonly level: number;
  readonly lines: readonly string[];
  readonly weight: number;
}

/** Grouped affix tiers sharing a mutual-exclusion modifier group. */
interface AffixGroupOption {
  readonly group: string;
  readonly affix_type: AffixType;
  readonly source: AffixSource;
  readonly display_label: string;
  readonly mod_tags: readonly string[];
  readonly tiers: readonly AffixTierOption[];
}

/** Available affix pool and current affix slot occupancy for an item. */
interface ItemAffixPool {
  readonly item_id: number;
  readonly base_name: string;
  readonly item_level: number | null;
  /** Sources that have modifiers for the item. */
  readonly sources: readonly AffixSource[];
  readonly prefix_count: number;
  readonly suffix_count: number;
  readonly max_prefixes: number;
  readonly max_suffixes: number;
  readonly active_groups: readonly string[];
  readonly total_groups: number;
  readonly truncated: boolean;
  readonly groups: readonly AffixGroupOption[];
}

/** Item texts with one more affix, and the slot that compares them. */
interface ItemAffixPreviews {
  /** The slot of the item, or else the first slot that it fits. `null`: each place compares it. */
  readonly slot: string | null;
  /** The item text after each affix. `null` when the affix cannot be added. */
  readonly texts: readonly (string | null)[];
}

/** An affix slot of a crafted item: upstream's "Prefix:" or "Suffix:" drop-down. */
interface ItemAffixSlot {
  readonly affix_type: Extract<AffixType, "prefix" | "suffix">;
  /** The affix tier in the slot. `null` for an empty slot. */
  readonly affix_id: string | null;
  /** The roll of the affix in its tier, from 0 to 1. */
  readonly range: number;
}

/** A new affix for a slot of a crafted item. */
interface AffixSlotPatch {
  /** Index in `ItemCraftState.affix_slots`. */
  readonly slot: number;
  /** The new affix tier. `null` empties the slot. */
  readonly affix_id: string | null;
  /** The roll of the new affix in its tier, from 0 to 1. */
  readonly range: number;
}

/** Request to add a structured affix on an item. */
interface ApplyAffixRequest {
  readonly affix_id: string;
  readonly tag?: string | null | undefined;
}

interface CrucibleNode {
  readonly options: readonly { readonly id: string; readonly label: string }[];
  readonly selected: string;
}

/** The IPC commands of affix crafts. */
interface AffixCommands {
  crucibleNodes: (itemId: number) => Promise<readonly CrucibleNode[]>;
  cruciblePreview: (itemId: number, selections: readonly string[]) => Promise<string>;
  /** Texts of item `itemId` with each Crucible modifier of `modIds` added, for hover compares. */
  crucibleModPreviews: (itemId: number, modIds: readonly string[]) => Promise<ItemAffixPreviews>;
  /** Lists rollable and bench-craftable affix groups and occupancy counts for an item. */
  availableItemAffixes: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
  /** Applies a structured affix tier from the game data pool to an item in one undo step. */
  applyItemAffix: (itemId: number, request: ApplyAffixRequest) => Promise<BuildView>;
  /** Puts an affix in a slot of a crafted item, or empties the slot. */
  setItemAffixSlot: (itemId: number, patch: AffixSlotPatch) => Promise<BuildView>;
  /** Texts of item `itemId` with each affix of `affixIds`, without a change to the build. */
  itemAffixPreviews: (itemId: number, affixIds: readonly string[]) => Promise<ItemAffixPreviews>;
}

export type {
  AffixCommands,
  AffixGroupOption,
  AffixQuery,
  AffixSlotPatch,
  AffixSource,
  AffixTierOption,
  AffixType,
  ApplyAffixRequest,
  CrucibleNode,
  ItemAffixPool,
  ItemAffixPreviews,
  ItemAffixSlot,
};
