// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

/** Slot kind of an item affix. */
type AffixType = "corrupted" | "enchant" | "implicit" | "prefix" | "suffix";

/** Upstream modifier table an affix originates from. */
type AffixSource =
  | "abyss_jewel"
  | "charm"
  | "cluster_jewel"
  | "explicit"
  | "flask"
  | "jewel"
  | "master";

/** Filter parameters for `available_item_affixes`. */
interface AffixQuery {
  readonly affix_type?: AffixType | null | undefined;
  readonly source?: AffixSource | null | undefined;
  readonly search?: string | null | undefined;
  readonly max_level?: number | null | undefined;
  readonly limit?: number | null | undefined;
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
  readonly prefix_count: number;
  readonly suffix_count: number;
  readonly max_prefixes: number;
  readonly max_suffixes: number;
  readonly active_groups: readonly string[];
  readonly total_groups: number;
  readonly truncated: boolean;
  readonly groups: readonly AffixGroupOption[];
}

/** Request to add or replace a structured affix on an item. */
interface ApplyAffixRequest {
  readonly affix_id: string;
  readonly tag?: string | null | undefined;
  readonly replace_mod_index?: number | null | undefined;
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
  readonly notables?: readonly string[] | undefined;
  readonly extra_affix_ids?: readonly string[] | undefined;
  readonly sockets?: number | null | undefined;
  readonly item_level?: number | null | undefined;
  readonly name?: string | null | undefined;
  readonly equip_socket_node_id?: number | null | undefined;
}

export type {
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
  ItemAffixPool,
};
