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

/** Request to add a structured affix on an item. */
interface ApplyAffixRequest {
  readonly affix_id: string;
  readonly tag?: string | null | undefined;
}

/** One enchantment skill option on a `PoE` 1 cluster jewel base. */
interface ClusterJewelSkillDef {
  readonly id: string;
  readonly name: string;
  readonly tag: string;
  readonly stats: readonly string[];
  readonly enchant: readonly string[];
}

/** Definition of a Small, Medium, or Large Cluster Jewel base. */
interface ClusterJewelDef {
  readonly base_name: string;
  readonly size: string;
  readonly min_nodes: number;
  readonly max_nodes: number;
  readonly max_notables: number;
  readonly max_sockets: number;
  readonly skills: readonly ClusterJewelSkillDef[];
}

/** Catalog of `PoE` 1 cluster jewel sizes, node ranges, and enchantment skills. */
interface ClusterJewelCatalog {
  readonly jewels: readonly ClusterJewelDef[];
}

/** One rollable notable passive option on a cluster jewel. */
interface ClusterJewelNotableOption {
  readonly id: string;
  readonly name: string;
  readonly affix_type: AffixType;
  readonly level: number;
  readonly weight: number;
  readonly mod_tags: readonly string[];
}

/** Rollable notables and small-passive prefix/suffix groups for a `(base_name, skill_id)` pair. */
interface ClusterJewelAffixPool {
  readonly base_name: string;
  readonly skill_id: string;
  readonly skill_name: string;
  readonly notables: readonly ClusterJewelNotableOption[];
  readonly prefixes: readonly AffixGroupOption[];
  readonly suffixes: readonly AffixGroupOption[];
}

/** Specification for crafting a `PoE` 1 Cluster Jewel into canonical item text. */
interface ClusterJewelCraftSpec {
  readonly base_name: string;
  readonly passive_count: number;
  readonly skill_id: string;
  readonly notables: readonly string[];
  readonly extra_affix_ids: readonly string[];
  readonly sockets: number;
  readonly item_level: number;
  readonly name?: string | null | undefined;
  readonly equip_socket_node_id?: number | null | undefined;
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
  /** Texts of item `itemId` with each affix of `affixIds`, without a change to the build. */
  itemAffixPreviews: (itemId: number, affixIds: readonly string[]) => Promise<ItemAffixPreviews>;
}

export type {
  AffixCommands,
  AffixGroupOption,
  AffixQuery,
  AffixSource,
  AffixTierOption,
  AffixType,
  ApplyAffixRequest,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  ClusterJewelDef,
  ClusterJewelNotableOption,
  ClusterJewelSkillDef,
  CrucibleNode,
  ItemAffixPool,
  ItemAffixPreviews,
};
