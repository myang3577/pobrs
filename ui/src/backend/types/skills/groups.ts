import type { GemColor, GemCorruption, GroupSource, GroupWeaponSets, VaalSkill } from "../gems";

/** The Optimise Sockets button of a group (`PoE` 1): hidden, or off when the colors match. */
type OptimiseSockets = "disabled" | "enabled" | "hidden";

/**
 * The sockets of the item in the slot of a group (`Item sockets:`, `PoE` 1). `line` joins linked
 * sockets with `=` and separates the links with two spaces, for example `R=G=B  B`.
 */
type ItemSockets =
  | { readonly kind: "cannot_have_sockets" }
  | { readonly kind: "sockets"; readonly line: string };

interface GemView {
  readonly name_spec: string;
  readonly level: number | null;
  readonly quality: number | null;
  readonly enabled: boolean;
  readonly count: number;
  /** Whether the gem is a support gem. */
  readonly is_support: boolean;
  /** Resolved granted skill ID (for example `"ArcPlayer"` in `PoE` 2). */
  readonly skill_id?: string | null | undefined;
  /** Attribute color. Absent without loaded game data or for an item-granted skill. */
  readonly color?: GemColor | undefined;
  /** The skills of a Vaal gem. Empty for other gems. */
  readonly vaal_skills: readonly VaalSkill[];
  /** Corruption of a PoE 2 gem. `null` for a PoE 1 gem and for a granted gem. */
  readonly corruption: GemCorruption | null;
  /** Whether an item or a passive grants the gem, so the user cannot change it. */
  readonly is_granted: boolean;
  /** Why the game data cannot use the gem (`errMsg`). `null` without an error or game data. */
  readonly err_msg: string | null;
}

interface SkillGroupView {
  readonly enabled: boolean;
  readonly include_in_full_dps: boolean;
  readonly slot: string | null;
  readonly label: string | null;
  /** Imbued support gem name. Only PoE 1 groups with a slot have one. */
  readonly imbued_support: string | null;
  /** Source of a generated group, for example `Item:10:Name`. Null for user groups. */
  readonly source: string | null;
  /** The item or the passive that grants the group. `null` for user groups. */
  readonly granted_by: GroupSource | null;
  /** Socket-group skill count override (`groupCount`). `null` uses per-gem count. */
  readonly group_count: number | null;
  /** 1-based index of the main active skill in the group. */
  readonly main_active_skill: number;
  /** The same for the Calcs tab. */
  readonly main_active_skill_calcs: number;
  /** Ordered display names of enabled active skills in `main_active_skill` index order. */
  readonly active_skills: readonly string[];
  /** Index in `gems` of the gem that grants each entry of `active_skills`. */
  readonly active_skill_gems: readonly number[];
  /** Number of parts of each entry of `active_skills`. */
  readonly active_skill_part_counts: readonly number[];
  readonly gems: readonly GemView[];
  /** Flat Spirit reserved (`PoE` 2 only; `null` for `PoE` 1 or unevaluated builds). */
  readonly spirit_reserved_flat: number | null;
  /** Percent Spirit reserved (`PoE` 2 only; `null` for `PoE` 1 or unevaluated builds). */
  readonly spirit_reserved_percent: number | null;
  /** Whether this group reserves Spirit (`PoE` 2 only; `null` for `PoE` 1 or unevaluated). */
  readonly spirit_reservation_active: boolean | null;
  /** Weapon sets (`PoE` 2 only; `null` for `PoE` 1 or without loaded game data). */
  readonly weapon_sets: GroupWeaponSets | null;
  /**
   * Whether an enabled gem of the group grants an aura, herald, banner, stance, guard, reserving,
   * or Spirit buff skill, from the game data. It does not depend on `enabled`. `false` when the
   * game data is not loaded.
   */
  readonly is_persistent_buff: boolean;
  readonly optimise_sockets: OptimiseSockets;
  /** The sockets of the item in the slot (`PoE` 1). `null` when no item is in the slot. */
  readonly item_sockets: ItemSockets | null;
  /** Whether each gem is in a socket of its color (`matchesSocket`, `PoE` 1), in gem order. */
  readonly socket_matches: readonly boolean[];
}

export type { GemView, ItemSockets, OptimiseSockets, SkillGroupView };
