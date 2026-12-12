// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

/** A base item that the item creator offers. `default_slot` is null for items without a slot. */
interface BaseItemOption {
  readonly name: string;
  /** Name to show. It is unique, also when several bases share `name`. */
  readonly label: string;
  /** Upstream id of a base that shares its name with another base. */
  readonly base_type_id: string | null;
  readonly item_type: string;
  readonly sub_type: string | null;
  readonly req_level: number;
  readonly default_slot: string | null;
  /** Item text lines of a new item after the base name, such as the implicit modifiers. */
  readonly lines: readonly string[];
}

/** A template of a rare item. `raw` is the item text, ready to equip. */
interface RareItemOption {
  readonly name: string;
  readonly base_name: string;
  readonly item_type: string;
  readonly default_slot: string | null;
  readonly raw: string;
}

/** A unique item that the unique browser offers. `raw` is the item text, ready to equip. */
interface UniqueItemOption {
  readonly name: string;
  readonly base_name: string;
  /** The lines that give the base of a variant, when the variants have different bases. */
  readonly base_lines: readonly string[];
  readonly item_type: string;
  readonly default_slot: string | null;
  readonly raw: string;
  /** Leagues that have the item, separated by commas. `null` when every league has it. */
  readonly league: string | null;
  /** Where the item comes from. */
  readonly source: string | null;
  readonly req_level: number;
  readonly req_str: number;
  readonly req_dex: number;
  readonly req_int: number;
}

/** Modifier lines that one `PoE` 2 rune or soul core grants in one item type slot. */
interface RuneSlotOption {
  readonly slot: string;
  readonly kind: string;
  readonly lines: readonly string[];
  readonly bonded: readonly string[];
}

/** A `PoE` 2 rune or soul core available for socketing. */
interface RuneOption {
  readonly name: string;
  readonly slots: readonly RuneSlotOption[];
}

/** A rune that fits a rune slot of the character. */
interface CharacterRuneOption {
  readonly name: string;
  readonly lines: readonly string[];
}

/** A rune slot of a `PoE` 2 character. */
interface CharacterRuneSlot {
  readonly slot: string;
  readonly rune: string | null;
  readonly options: readonly CharacterRuneOption[];
}

/** A named item variant option with its 1-based saved selection ID. */
interface VariantOption {
  readonly id: number;
  readonly label: string;
}

/** Effective roll of an active item modifier with a numeric range. */
interface ItemRollableMod {
  readonly line_id: number;
  readonly text: string;
  readonly range: number;
  readonly uses_legacy_mod_range: boolean;
  readonly range_from_value: boolean;
}

/** One alternate (1..5), or `PoE` 2 base or item version (0) selector. */
interface AltVariantControl {
  readonly slot: number;
  readonly selected: number | null;
  readonly options: readonly VariantOption[];
}

/** Variant, mod roll, and `PoE` 2 rune socket metadata for one build item. */
interface ItemControlsMeta {
  readonly variant_options: readonly VariantOption[];
  readonly selected_variant: number | null;
  readonly uses_variant_groups: boolean;
  readonly has_alt_variants: boolean;
  readonly has_base_variants: boolean;
  readonly alt_variants: readonly AltVariantControl[];
  readonly base_variant: AltVariantControl | null;
  readonly version: AltVariantControl | null;
  readonly rollable_mods: readonly ItemRollableMod[];
  readonly rune_sockets: number;
  readonly runes: readonly (string | null)[];
  readonly compatible_runes: readonly string[];
}

/** Modifier tag supported by structured item crafting. */
type ModLineTag = "crafted" | "enchant" | "explicit" | "fractured" | "implicit";

/** One modifier and its item text tag. */
interface TaggedModLine {
  readonly tag: string;
  readonly text: string;
}

/** A modifier of a unique item that has a Foulborn form. */
interface FoulbornMod {
  readonly original: string;
  readonly mutated: string;
  /** Whether the item has the Foulborn modifier. */
  readonly active: boolean;
}

/** The enchantments of a cluster jewel. */
interface ItemClusterState {
  readonly passive_count: number;
  readonly min_passives: number;
  readonly max_passives: number;
  /** Enchantment skill, if the item has one of `skills`. */
  readonly skill_id: string | null;
  readonly skills: readonly { readonly id: string; readonly name: string }[];
}

/** Current item properties and modifiers for the structured crafting editor. */
interface ItemCraftState {
  readonly rarity: string;
  readonly name: string;
  readonly base_name: string;
  /** The lines that give the base of a variant, when the variants have different bases. */
  readonly base_lines: readonly string[];
  readonly quality: number | null;
  readonly corrupted: boolean;
  readonly twice_corrupted: boolean;
  readonly mirrored: boolean;
  /** Notables that the anoints allocate. */
  readonly anoints: readonly string[];
  readonly catalyst: string | null;
  readonly catalyst_quality: number | null;
  readonly influences: readonly string[];
  readonly synthesised: boolean;
  readonly sockets: string;
  /** Number of anoints that the item can have. */
  readonly anoint_slots: number;
  readonly foulborn: readonly FoulbornMod[];
  /** Enchantments of a cluster jewel that can be crafted. */
  readonly cluster: ItemClusterState | null;
  readonly can_catalyst: boolean;
  readonly can_influence: boolean;
  readonly can_socket: boolean;
  readonly mods: readonly TaggedModLine[];
}

/** Partial crafting update sent to `update_item_craft`. Omitted fields stay unchanged. */
interface ItemCraftPatch {
  readonly rarity?: string;
  readonly name?: string;
  readonly base_name?: string;
  readonly base_type_id?: string;
  readonly quality?: number;
  readonly corrupted?: boolean;
  readonly twice_corrupted?: boolean;
  readonly mirrored?: boolean;
  readonly anoint?: { readonly slot: number; readonly notable: string | null };
  readonly foulborn?: { readonly index: number; readonly active: boolean };
  readonly cluster?: { readonly skill_id: string; readonly passive_count: number };
  readonly catalyst?: string | null;
  readonly catalyst_quality?: number;
  readonly influences?: readonly string[];
  readonly synthesised?: boolean;
  readonly sockets?: string;
  readonly add_mod?: TaggedModLine;
  readonly remove_mod_index?: number;
}

/** Equipped item in a slot of the active item set. */
interface ItemView {
  readonly id: number;
  readonly active: boolean;
  readonly raw: string;
  readonly slot: string;
  readonly title: string;
  readonly craft_state: ItemCraftState;
}

/** A computed weapon or armour value of an item. */
interface ItemCardProperty {
  readonly label: string;
  readonly value: string;
  /** Whether the modifiers or the quality of the item change the value of its base. */
  readonly modified: boolean;
}

/** A modifier line of an item. */
interface ItemCardLine {
  readonly section: "enchant" | "explicit" | "implicit";
  readonly kind: "crafted" | "enchant" | "explicit" | "fractured" | "implicit" | "rune";
  /** Text with the rolled values. */
  readonly text: string;
  /** Text with the ranges of the values. */
  readonly range_text: string;
  /** Whether the calculation reads the whole line. */
  readonly supported: boolean;
  readonly disabled: boolean;
}

/** A line of what a flask, charm, or tincture does when it is used. */
interface ItemCardUsageLine {
  readonly text: string;
  /** Whether the modifiers or the quality of the item change a value of its base. */
  readonly modified: boolean;
}

/** Content of an item card that the backend computes. */
interface ItemCardContent {
  readonly properties: readonly ItemCardProperty[];
  /** What a flask, charm, or tincture does when it is used. Empty for other items. */
  readonly usage: readonly ItemCardUsageLine[];
  readonly requirements: readonly string[];
  readonly lines: readonly ItemCardLine[];
}

/** Any item in the build, equipped in an active slot or stored in the unequipped pool. */
interface BuildItemView {
  readonly id: number;
  readonly title: string;
  readonly raw: string;
  /** Equipped slot name in the active item set, or `null` when unequipped. */
  readonly equipped_slot: string | null;
  /** IDs of all item sets that reference this item in any slot. */
  readonly used_in_sets: readonly number[];
  /** 1-based indices of all tree specs whose socket map holds this item. */
  readonly used_in_specs?: readonly number[];
  /** Whether the item is a jewel that can be socketed into a passive tree socket. */
  readonly is_jewel: boolean;
  /** Equipment slots that can accept this item in the active game. Empty for jewels. */
  readonly compatible_slots: readonly string[];
  /** Variant, mod roll, and `PoE` 2 rune socket metadata for this item. */
  readonly controls: ItemControlsMeta;
  /** Structured crafting properties and removable modifiers parsed from item text. */
  readonly craft_state: ItemCraftState;
}

/** A jewel socket of the active tree spec and the jewel in it. */
interface TreeJewelSocketView {
  readonly node_id: number;
  readonly node_name: string;
  readonly item_id: number | null;
  readonly item_title: string | null;
}

/** A jewel item of the build. */
interface JewelItemView {
  readonly id: number;
  readonly title: string;
  readonly raw: string;
}

/** Variant selector targeted by `set_item_variant_slot`. */
type VariantSlot = "base" | "primary" | "version" | { readonly alt: number };

export type {
  FoulbornMod,
  ItemClusterState,
  RareItemOption,
  ItemCardContent,
  ItemCardLine,
  CharacterRuneOption,
  CharacterRuneSlot,
  AltVariantControl,
  BaseItemOption,
  BuildItemView,
  ItemControlsMeta,
  ItemCraftPatch,
  ItemCraftState,
  ItemRollableMod,
  ItemView,
  JewelItemView,
  ModLineTag,
  RuneOption,
  RuneSlotOption,
  TaggedModLine,
  TreeJewelSocketView,
  UniqueItemOption,
  VariantOption,
  VariantSlot,
};
