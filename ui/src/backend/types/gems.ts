// Gem browser options, gem tooltips, gem ranking, and skill group copy payloads of the
// Rust commands.

import type { BuildView, Game } from "./index";
import type { GemTooltip, GemTooltipRequest } from "./skills/gem-tooltip";
import type { MonsterLibrary, MonsterLibraryCatalog, SkillChoicesUpdate } from "./skill-choices";
import type { CalcsSkillChoicesInput } from "./calcs";
import type { GroupGemStates } from "./skills/group-states";
import type { StatDelta } from "./compare";

/** Attribute color of a gem. `none` means no single highest requirement. */
type GemColor = "dex" | "int" | "none" | "str";

/**
 * Gem lists that offer a gem: every list, the list of imbued supports, or the list of gems that the
 * game does not drop any more.
 */
type GemListing = "imbued" | "legacy" | "listed";

/** A gem that the gem browser offers. `default_level` is its natural maximum level. */
interface GemOption {
  readonly name: string;
  readonly gem_id: string;
  readonly skill_id: string;
  readonly is_support: boolean;
  readonly color: GemColor;
  readonly default_level: number;
  /** Character level that the first gem level needs. Match Character Level hides the gem below. */
  readonly level_requirement: number;
  /** An exceptional or legacy awakened gem (PoE 1), or a lineage gem (PoE 2). */
  readonly is_exceptional: boolean;
  readonly tags: readonly string[];
  /** Whether the gem can be the imbued support of a skill group (PoE 1). */
  readonly can_imbue: boolean;
  readonly listing: GemListing;
}

/** Stat that the gem ranking compares. */
type GemRankStat =
  | "average_hit"
  | "bleed"
  | "combined_dps"
  | "dot"
  | "ehp"
  | "full_dps"
  | "hit_dps"
  | "ignite"
  | "max_hit"
  | "poison";

/** Stat change of choosing one gem in a gem slot. */
interface GemRankEntry {
  readonly gem_id: string;
  readonly name: string;
  /** A support of the group (`canSupport`). Else an active gem with a global effect. */
  readonly is_support: boolean;
  /** Finite stat change `after - before`. `null` when the build has no finite value of the stat. */
  readonly delta: number | null;
}

/**
 * The gems that can change the stat when chosen in one gem slot: the supports that can support
 * the group and the active gems with a global effect, by descending delta.
 */
interface GemRankingResult {
  readonly group_index: number;
  /** The gem slot. The gem count of the group is the slot after the last gem. */
  readonly gem_index: number;
  readonly stat: GemRankStat;
  readonly entries: readonly GemRankEntry[];
}

/** Parameters for `rankGems`. */
interface RankGemsInput {
  readonly groupIndex: number;
  /** The gem slot. The gem count of the group is the slot after the last gem. */
  readonly gemIndex: number;
  readonly stat: GemRankStat;
}

/** Weapon sets that a skill group uses (`set1`, `set2`, `set3`). PoE 2 only. */
interface SkillWeaponSets {
  readonly set1: boolean;
  readonly set2: boolean;
  readonly set3: boolean;
}

/** Reason that the user cannot choose the weapon sets of a skill group. */
type FixedWeaponSets = "default_attack" | "item" | "reserves_in_all_sets";

/** The weapon sets of a skill group, and which sets can use its main skill. */
interface GroupWeaponSets {
  readonly sets: SkillWeaponSets;
  /** Number of available weapon sets (`2` or `3`). */
  readonly count: number;
  readonly valid: readonly [boolean, boolean, boolean];
  /** `null` when the user can choose the sets. */
  readonly fixed: FixedWeaponSets | null;
}

/** A skill of a Vaal gem, which the user can disable. */
interface VaalSkill {
  readonly name: string;
  readonly enabled: boolean;
}

/** Corruption of a PoE 2 gem. */
type GemCorruption = "corrupted" | "level_down" | "level_up" | "none";

/** The item or the passive that grants a skill group. */
interface GroupSource {
  readonly name: string;
}

/** Parameters for `addGem`. */
interface AddGemInput {
  readonly groupIndex: number;
  readonly nameSpec: string;
  /** Gem id of the picked `GemOption`. An active and a support gem can share a name. */
  readonly gemId?: string;
  /** Skill id of the picked `GemOption`. Used when `gemId` is missing or unknown. */
  readonly skillId?: string;
}

/** Parameters for `replaceGem`: the gem that replaces gem `gemIndex` of the group. */
interface ReplaceGemInput extends AddGemInput {
  readonly gemIndex: number;
}

/** The level of a new gem (`defaultGemLevel`). PoE 2 has no `awakenedMaximum` or `levelOne`. */
type DefaultGemLevel =
  | "awakenedMaximum"
  | "characterLevel"
  | "corruptedMaximum"
  | "levelOne"
  | "normalMaximum";

/** The stat that sorts the gem list (`sortGemsByDPSField`): the output name of upstream. */
type GemSortField =
  | "AverageDamage"
  | "BleedDPS"
  | "CombinedDPS"
  | "FullDPS"
  | "IgniteDPS"
  | "TotalDPS"
  | "TotalDot"
  | "TotalEHP"
  | "TotalPoisonDPS";

/** Which supports the gem list shows. PoE 1 has `EXCEPTIONAL`, PoE 2 has `LINEAGE`. */
type SupportGemTypes = "ALL" | "EXCEPTIONAL" | "LINEAGE" | "NORMAL";

/** The Gem Options of the Skills tab, saved in the build. */
interface GemOptions {
  readonly default_gem_level: DefaultGemLevel;
  /** `0..=23`. */
  readonly default_gem_quality: number;
  readonly sort_gems_by_dps: boolean;
  readonly sort_gems_by_dps_field: GemSortField;
  readonly show_support_gem_types: SupportGemTypes;
  readonly show_legacy_gems: boolean;
}

/** Parameters for `updateGem`. At least one editable field must be provided. */
interface UpdateGemInput {
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly level?: number;
  readonly quality?: number;
  readonly count?: number;
  readonly enableGlobal1?: boolean;
  readonly enableGlobal2?: boolean;
  readonly corruption?: GemCorruption;
}

/** Parameters for `updateSkillGroup`. At least one editable field must be provided. */
interface UpdateSkillGroupInput {
  readonly groupIndex: number;
  readonly label?: string | null;
  readonly slot?: string | null;
  readonly groupCount?: number | null;
  readonly mainActiveSkill?: number;
  readonly weaponSets?: SkillWeaponSets;
}

/** One gem of a pasted skill group. */
interface SkillGroupPasteGem {
  readonly name_spec: string;
  readonly gem_id?: string | null;
  readonly skill_id?: string | null;
  readonly level: number;
  readonly quality: number;
  readonly enabled: boolean;
  readonly count: number;
  /** Only PoE 2 gems have a corruption. */
  readonly corruption: GemCorruption;
}

/** A skill group to append. A blank label or slot is removed. `gems` must not be empty. */
interface SkillGroupPaste {
  readonly label?: string | null;
  readonly slot?: string | null;
  readonly enabled: boolean;
  readonly include_in_full_dps: boolean;
  readonly weapon_sets: SkillWeaponSets;
  readonly gems: readonly SkillGroupPasteGem[];
}

/**
 * An edit of the active skill set whose stat changes a Skills tab tooltip shows: the toggle of a
 * group or a gem, or the quality of a gem set to 20.
 */
type SkillEditPreview =
  | { readonly kind: "toggle_group"; readonly group_index: number }
  | { readonly kind: "toggle_gem"; readonly group_index: number; readonly gem_index: number }
  | { readonly kind: "gem_quality"; readonly group_index: number; readonly gem_index: number }
  | {
      readonly kind: "choose_gem";
      readonly group_index: number;
      /** The gem slot. The gem count of the group is the slot after the last gem. */
      readonly gem_index: number;
      readonly gem_id: string;
    };

/**
 * Gem tooltip, skill choice, monster library, and skill group order commands. Each edit is one
 * undo entry.
 */
interface SkillCommands {
  /** The stat changes of an edit of the active skill set. It does not change the build. */
  previewSkillEdit: (edit: SkillEditPreview) => Promise<readonly StatDelta[]>;
  getGemTooltip: (request: GemTooltipRequest) => Promise<GemTooltip>;
  /** The states of the gems of a skill group of the active skill set and its active skills. */
  getSkillGroupGemStates: (groupIndex: number) => Promise<GroupGemStates>;
  /** Changes the choices of the main skill. */
  updateMainSkillChoices: (choices: SkillChoicesUpdate) => Promise<BuildView>;
  /** Changes the choices of the Calcs tab. The main output keeps its choices. */
  updateCalcsSkillChoices: (input: CalcsSkillChoicesInput) => Promise<BuildView>;
  /** The monsters that a library offers and their per-gem-level base tables. */
  listMonsters: (game: Game, library: MonsterLibrary) => Promise<MonsterLibraryCatalog>;
  /** Replaces the monsters of a library of the build. */
  setMonsterLibrary: (library: MonsterLibrary, ids: readonly string[]) => Promise<BuildView>;
  /** Moves a group by 0-based index. `toIndex` is the index after the move. */
  moveSkillGroup: (fromIndex: number, toIndex: number) => Promise<BuildView>;
  /** Appends a skill group. */
  pasteSkillGroup: (paste: SkillGroupPaste) => Promise<BuildView>;
  /** Deletes every skill group of the active skill set. Granted groups come back. */
  removeAllSkillGroups: () => Promise<BuildView>;
  /** Rebuilds the sockets of the PoE 1 item of the group's slot from the groups in the slot. */
  optimiseSockets: (groupIndex: number) => Promise<BuildView>;
  /** Replaces the Gem Options of the build. */
  setGemOptions: (options: GemOptions) => Promise<BuildView>;
}

export type {
  AddGemInput,
  DefaultGemLevel,
  FixedWeaponSets,
  GemColor,
  GemCorruption,
  GemListing,
  GemOption,
  GemOptions,
  GemSortField,
  GroupSource,
  GroupWeaponSets,
  RankGemsInput,
  ReplaceGemInput,
  SkillCommands,
  SkillEditPreview,
  SkillGroupPaste,
  SkillGroupPasteGem,
  SkillWeaponSets,
  SupportGemTypes,
  GemRankEntry,
  GemRankStat,
  GemRankingResult,
  UpdateGemInput,
  UpdateSkillGroupInput,
  VaalSkill,
};
export type {
  GemBonus,
  GemBonusSource,
  GemCost,
  GemEffectTooltip,
  GemRequirements,
  GemReservation,
  GemSocket,
  GemStatSet,
  GemStatValue,
  GemState,
  GemTooltip,
  GemTooltipRequest,
  InactiveGem,
} from "./skills/gem-tooltip";
export type { ActiveSkillEffects, GroupGemStates, SkillEffect } from "./skills/group-states";
export type { SkillChoices } from "./skill-choices";
export type { GemView, ItemSockets, OptimiseSockets, SkillGroupView } from "./skills/groups";
export type { GemSelectionCommands } from "./skills/selection-commands";
