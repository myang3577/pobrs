// Structural build comparison payloads, the stat changes of previews and comparisons, and the
// Loadout selection of `switch_loadout`.

/** How an entry differs between the base and the target. */
type DiffKind = "added" | "changed" | "removed";

/** A mastery node whose selected effect differs. */
interface MasteryChange {
  readonly node_id: number;
  readonly from_effect: number;
  readonly to_effect: number;
}

/** Node changes in one `PoE` 2 weapon set. */
interface WeaponSetDiff {
  readonly set_number: number;
  readonly added_nodes: readonly number[];
  readonly removed_nodes: readonly number[];
}

/** Differences between two passive tree specs. */
interface TreeSpecDiff {
  /** Nodes allocated in the target only, ascending. */
  readonly added_nodes: readonly number[];
  /** Nodes allocated in the base only, ascending. */
  readonly removed_nodes: readonly number[];
  readonly shared_node_count: number;
  /** `[node, effect]` mastery selections in the target only. */
  readonly added_masteries: readonly (readonly [number, number])[];
  /** `[node, effect]` mastery selections in the base only. */
  readonly removed_masteries: readonly (readonly [number, number])[];
  readonly changed_masteries: readonly MasteryChange[];
  /** Nodes allocated in both whose attribute, tattoo, or runegraft differs. */
  readonly changed_overrides: readonly number[];
  /** Jewel sockets allocated in both with another jewel, or with a jewel in one only. */
  readonly changed_jewels: readonly number[];
  readonly weapon_set_diffs: readonly WeaponSetDiff[];
  readonly class_changed: boolean;
  readonly ascendancy_changed: boolean;
}

/** Identity of an equipped item in a slot diff. */
interface ItemDiffSummary {
  readonly item_id: number;
  /** `null` when the build has no item with the ID. */
  readonly name: string | null;
  readonly base_name: string | null;
  readonly rarity: string | null;
  /** Whether the item text differs from the item on the other side of the diff. */
  readonly raw_text_changed: boolean;
}

/** An equipment slot or tree jewel socket whose item or active state differs. */
interface ItemSlotDiff {
  readonly slot: string;
  readonly kind: DiffKind;
  /** `null` when the slot is empty in the base. */
  readonly base_summary: ItemDiffSummary | null;
  /** `null` when the slot is empty in the target. */
  readonly target_summary: ItemDiffSummary | null;
  /** `null` when the slot is empty or a tree jewel socket. */
  readonly base_active: boolean | null;
  readonly target_active: boolean | null;
}

/** A gem that differs within a skill group, matched by name. */
interface GemDiff {
  readonly name: string;
  readonly kind: DiffKind;
  readonly base_level: number | null;
  readonly target_level: number | null;
  readonly base_quality: number | null;
  readonly target_quality: number | null;
  readonly base_enabled: boolean | null;
  readonly target_enabled: boolean | null;
}

/** A skill group that differs, matched by position in the active skill sets. */
interface SkillGroupDiff {
  /** 1-based position of the group. */
  readonly index: number;
  readonly label: string;
  readonly kind: DiffKind;
  readonly base_enabled: boolean | null;
  readonly target_enabled: boolean | null;
  readonly base_full_dps: boolean | null;
  readonly target_full_dps: boolean | null;
  readonly gem_diffs: readonly GemDiff[];
}

/** A config option or character choice that differs. */
interface ConfigInputDiff {
  readonly key: string;
  readonly kind: DiffKind;
  readonly base_value: string | null;
  readonly target_value: string | null;
}

/** Change in one numeric stat. A stat that is missing on one side is 0 there. */
interface BuildStatDelta {
  readonly key: string;
  readonly base_value: number;
  readonly target_value: number;
  /** `target_value - base_value`. */
  readonly delta: number;
  /** `delta / base_value`. `null` when the base is not positive. */
  readonly relative_delta: number | null;
}

/** Structural and numeric differences from the active build (base) to a saved build (target). */
interface BuildDiff {
  readonly same_game: boolean;
  readonly level_base: number;
  readonly level_target: number;
  readonly weapon_set_base: number;
  readonly weapon_set_target: number;
  readonly tree: TreeSpecDiff;
  readonly items: readonly ItemSlotDiff[];
  readonly skills: readonly SkillGroupDiff[];
  readonly config: readonly ConfigInputDiff[];
  readonly stats: readonly BuildStatDelta[];
}

/** Active sets that one loadout switch selects. `null` keeps the current selection. */
interface LoadoutSelection {
  /** 1-based position of the tree spec. */
  readonly tree_spec: number | null;
  readonly item_set: number | null;
  readonly skill_set: number | null;
  readonly config_set: number | null;
}

/** A loadout that the titles of the sets define, as in upstream. */
interface NamedLoadout {
  readonly name: string;
  /** 1-based position of the tree spec. */
  readonly tree_spec: number;
  readonly item_set: number;
  readonly skill_set: number;
  readonly config_set: number;
  /** True when a `{tag}` linked the sets; false for exact-title loadouts in Manage Loadouts. */
  readonly tagged: boolean;
  /** Ascendancy or class name of the tree spec. */
  readonly class_label: string;
  /** Allocated passive points of the tree spec. */
  readonly points_used: number;
}

/** One loadout management edit in the Manage Loadouts popup. */
type LoadoutEdit =
  | { readonly kind: "new"; readonly name: string }
  | { readonly kind: "rename"; readonly loadout_name: string; readonly new_name: string }
  | { readonly kind: "copy"; readonly source_name: string; readonly new_name: string }
  | {
      readonly kind: "custom";
      readonly name: string;
      readonly tree_spec: number | null;
      readonly item_set: number | null;
      readonly skill_set: number | null;
      readonly config_set: number | null;
    }
  | { readonly kind: "delete"; readonly loadout_name: string }
  | { readonly kind: "reorder"; readonly from: number; readonly to: number };

/** The kind of a stat that is not finite. The IPC names it, as JSON has no form for it. */
type NonFiniteKind = "-inf" | "inf" | "nan";

/** A finite number, or the kind of the value that JSON has no number for. */
type StatNumber = NonFiniteKind | number;

/** The item of a comparison: an item of the build, or the text of another item. */
type ComparedItem = { readonly id: number } | { readonly text: string };

/** Stat changes of one change of an item. */
interface ItemComparison {
  readonly change: "activate" | "deactivate" | "equip" | "remove";
  /** Name of the equipment slot or jewel socket. */
  readonly slot: string;
  /** Name of the item that leaves the slot. */
  readonly replaced: string | null;
  readonly deltas: readonly StatDelta[];
}

/** Stat delta for one headline stat when previewing a passive node toggle. */
interface StatDelta {
  readonly stat: string;
  readonly before: StatNumber;
  readonly after: StatNumber;
  readonly delta: StatNumber;
  /** The change as text, for example `+33 Total Life (+0.8%)`. */
  readonly line: string;
  /** Whether the change is an improvement. */
  readonly improved: boolean;
}

/** Non-mutating stat preview for toggling one passive node. */
interface NodeDiffPreview {
  readonly node_id: number;
  readonly allocated: boolean;
  readonly deltas: readonly StatDelta[];
  readonly removed_nodes: readonly number[];
}

/** Non-mutating stat preview for equipping an item into a slot. */
interface ItemDiffPreview {
  readonly slot: string;
  readonly deltas: readonly StatDelta[];
}

export type {
  BuildDiff,
  ComparedItem,
  ItemComparison,
  ItemDiffPreview,
  NodeDiffPreview,
  NonFiniteKind,
  StatDelta,
  StatNumber,
  BuildStatDelta,
  ConfigInputDiff,
  DiffKind,
  GemDiff,
  ItemDiffSummary,
  ItemSlotDiff,
  LoadoutEdit,
  LoadoutSelection,
  MasteryChange,
  NamedLoadout,
  SkillGroupDiff,
  TreeSpecDiff,
  WeaponSetDiff,
};
