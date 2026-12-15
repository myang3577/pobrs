import type { ItemAffixSlot } from "../affixes";

/** One modifier and its item text tag. */
interface TaggedModLine {
  /** `explicit`, `crafted`, `fractured`, `custom`, `crucible`, `implicit`, or `enchant`. */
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

/** Where a cluster notable sits, relative to the entrance of the cluster. */
type ClusterNotablePlace = "Back" | "End" | "Front";

/** A notable of a cluster jewel and its place. */
interface ClusterNotablePosition {
  readonly name: string;
  readonly place: ClusterNotablePlace;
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

/** How many sockets the `PoE` 1 socket controls show and add (upstream `selectableSocketCount`). */
interface SocketLimits {
  /** Sockets apart from the abyssal ones that the item can have. */
  readonly selectable: number;
  /** Abyssal sockets that the modifiers give. They come after the other sockets. */
  readonly abyssal: number;
  /** The colour letter of a socket that "+" adds. */
  readonly new_color: string;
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
  /** Notables that the anoints allocate. */
  readonly anoints: readonly string[];
  readonly catalyst: string | null;
  readonly catalyst_quality: number | null;
  readonly influences: readonly string[];
  readonly synthesised: boolean;
  readonly sockets: string;
  /** The limits of the `PoE` 1 socket controls. `null` for `PoE` 2 and without game data. */
  readonly socket_limits: SocketLimits | null;
  /** Number of anoints that the item can have. */
  readonly anoint_slots: number;
  /** Number of enchantments (`PoE` 1 only) that the item can have (0, 1, or 2). */
  readonly enchant_slots: number;
  /** Whether the item can be corrupted via the Corrupt dialog. */
  readonly can_corrupt: boolean;
  /** Whether the item can receive implicits via the Add Implicit dialog (`PoE` 1 only). */
  readonly can_add_implicit: boolean;
  readonly foulborn: readonly FoulbornMod[];
  /** Enchantments of a cluster jewel that can be crafted. */
  readonly cluster: ItemClusterState | null;
  /** The notables of a crafted Large Cluster Jewel or of Megalomaniac, with their places. */
  readonly cluster_notable_positions: readonly ClusterNotablePosition[];
  /** The prefix slots, then the suffix slots, of a crafted magic or rare item. */
  readonly affix_slots: readonly ItemAffixSlot[];
  readonly can_catalyst: boolean;
  /** The influences that the influence drop-downs offer, in upstream order. */
  readonly influence_options: readonly string[];
  readonly can_socket: boolean;
  readonly mods: readonly TaggedModLine[];
}

/** Partial crafting update sent to `update_item_craft`. Omitted fields stay unchanged. */
interface ItemCraftPatch {
  readonly quality?: number;
  readonly anoint?: { readonly slot: number; readonly notable: string | null };
  readonly foulborn?: { readonly index: number; readonly active: boolean };
  readonly cluster?: { readonly skill_id: string; readonly passive_count: number };
  readonly crucible?: readonly string[];
  readonly catalyst?: string | null;
  readonly catalyst_quality?: number;
  readonly influences?: readonly string[];
  readonly sockets?: string;
  readonly add_mod?: TaggedModLine;
  readonly remove_mod_index?: number;
}

export type {
  ClusterNotablePlace,
  ClusterNotablePosition,
  FoulbornMod,
  ItemClusterState,
  ItemCraftPatch,
  ItemCraftState,
  SocketLimits,
  TaggedModLine,
};
