// Gem browser options, gem tooltips, gem ranking, and skill group copy payloads of the
// Rust commands.

import type { BuildView, Game } from "./index";
import type { MonsterLibrary, MonsterOption, SkillChoicesUpdate } from "./skill-choices";

/** Attribute color of a gem. `none` means no single highest requirement. */
type GemColor = "dex" | "int" | "none" | "str";

/** A gem that the gem browser offers. `default_level` is the level that a new gem starts at. */
interface GemOption {
  readonly name: string;
  readonly gem_id: string;
  readonly skill_id: string;
  readonly is_support: boolean;
  readonly color: GemColor;
  readonly default_level: number;
  readonly tags: readonly string[];
  /** Whether the gem can be a gem of a skill group. */
  readonly can_socket: boolean;
  /** Whether the gem can be the imbued support of a skill group (PoE 1). */
  readonly can_imbue: boolean;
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

/** Stat change of adding one gem to a skill group. */
interface GemRankEntry {
  readonly gem_id: string;
  readonly skill_id: string;
  readonly name: string;
  readonly is_support: boolean;
  readonly color: GemColor;
  /** Gem level of the evaluation. */
  readonly level: number;
  /** Gem quality of the evaluation. */
  readonly quality: number;
  readonly tags: readonly string[];
  /** Finite stat change `after - before`. */
  readonly delta: number;
  /** `delta / before` when the baseline is positive, else `0`. */
  readonly relative_delta: number;
}

/** Gems of one skill group by descending delta. */
interface GemRankingResult {
  readonly group_index: number;
  readonly stat: GemRankStat;
  /** Stat value without a new gem, or `0` when the build has no finite value. */
  readonly baseline_value: number;
  readonly entries: readonly GemRankEntry[];
}

/** Parameters for `rankGems`. `null` uses the default level or quality. */
interface RankGemsInput {
  readonly groupIndex: number;
  readonly stat: GemRankStat;
  /** Level of every candidate, `1..=40`. `null` uses the natural maximum level of each gem. */
  readonly level: number | null;
  /** Quality of every candidate, `0..=30`. `null` uses quality 0. */
  readonly quality: number | null;
}

/** Attribute and level requirements of a gem. `0` means no requirement. */
interface GemRequirements {
  readonly level: number;
  readonly str: number;
  readonly dex: number;
  readonly int: number;
}

/** One resource cost of a skill use, for example `Mana` or `ManaPerMinute`. */
interface GemCost {
  readonly resource: string;
  readonly amount: number;
}

/** One reservation of a skill. `percent` marks a percentage of the resource. */
interface GemReservation {
  readonly resource: string;
  readonly amount: number;
  readonly percent: boolean;
}

/** A raw engine stat key and its value. */
interface GemStatValue {
  readonly stat: string;
  readonly value: number;
}

/** The stats of one stat set of a skill. `label` is `null` for the only or default set. */
interface GemStatSet {
  readonly label: string | null;
  readonly stats: readonly GemStatValue[];
}

/** One granted skill of a gem at the requested level and quality. */
interface GemEffectTooltip {
  readonly skill_id: string;
  readonly name: string;
  readonly is_support: boolean;
  /** Cost and reservation multiplier of a support, for example `130`. */
  readonly cost_multiplier: number | null;
  readonly costs: readonly GemCost[];
  readonly reservations: readonly GemReservation[];
  /** Cast time of a non-attack active skill. `0` is instant. */
  readonly cast_time_secs: number | null;
  readonly attack_speed_percent: number | null;
  readonly attack_time_secs: number | null;
  readonly attack_damage_percent: number | null;
  readonly cooldown_secs: number | null;
  readonly stored_uses: number | null;
  readonly crit_chance: number | null;
  readonly damage_effectiveness_percent: number | null;
  readonly quality_stats: readonly GemStatValue[];
  readonly stat_sets: readonly GemStatSet[];
}

/** Hover tooltip data of a gem. The gem resolves by gem ID, then skill ID, then name. */
interface GemTooltip {
  readonly name: string;
  /** `null` when only a skill matches, for example an item-granted skill. */
  readonly gem_id: string | null;
  readonly skill_id: string;
  readonly color: GemColor;
  readonly is_support: boolean;
  readonly tags: readonly string[];
  readonly level: number;
  readonly max_level: number;
  readonly quality: number;
  readonly requirements: GemRequirements;
  /** Granted skills in upstream order. A Vaal gem lists its base skill first. */
  readonly effects: readonly GemEffectTooltip[];
}

/** Parameters for `getGemTooltip`. `null` IDs resolve the gem by its name. */
interface GemTooltipRequest {
  readonly game: Game;
  readonly nameSpec: string;
  readonly gemId: string | null;
  readonly skillId: string | null;
  readonly level: number;
  readonly quality: number;
}

/** Weapon sets that a skill group uses. PoE 2 only. */
type SkillWeaponSets = "both" | "set1" | "set2";

/** Reason that the user cannot choose the weapon sets of a skill group. */
type FixedWeaponSets = "default_attack" | "item" | "reserves_in_all_sets";

/** The weapon sets of a skill group, and which sets can use its main skill. */
interface GroupWeaponSets {
  readonly sets: SkillWeaponSets;
  readonly set1_valid: boolean;
  readonly set2_valid: boolean;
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
  /** Whether the build still has the item or the passive in use. */
  readonly in_use: boolean;
}

/** Parameters for `addGem`. */
interface AddGemInput {
  readonly groupIndex: number;
  readonly nameSpec: string;
  /** Gem id of the picked `GemOption`. An active and a support gem can share a name. */
  readonly gemId?: string;
  /** Skill id of the picked `GemOption`. Used when `gemId` is missing or unknown. */
  readonly skillId?: string;
  readonly level: number;
  readonly quality: number;
}

/** Parameters for `updateGem`. At least one editable field must be provided. */
interface UpdateGemInput {
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly level?: number;
  readonly quality?: number;
  readonly count?: number;
  readonly skillMineCount?: number | null;
  readonly skillStageCount?: number | null;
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
 * Gem tooltip, skill choice, monster library, and skill group order commands. Each edit is one
 * undo entry.
 */
interface SkillCommands {
  getGemTooltip: (request: GemTooltipRequest) => Promise<GemTooltip>;
  /** Changes the choices of the main skill. */
  updateMainSkillChoices: (choices: SkillChoicesUpdate) => Promise<BuildView>;
  /** The monsters that a library offers, sorted by name. Empty when the data is not loaded. */
  listMonsters: (game: Game, library: MonsterLibrary) => Promise<readonly MonsterOption[]>;
  /** Replaces the monsters of a library of the build. */
  setMonsterLibrary: (library: MonsterLibrary, ids: readonly string[]) => Promise<BuildView>;
  /** Moves a group by 0-based index. `toIndex` is the index after the move. */
  moveSkillGroup: (fromIndex: number, toIndex: number) => Promise<BuildView>;
  /** Inserts a copy of the group at `groupIndex + 1`. */
  duplicateSkillGroup: (groupIndex: number) => Promise<BuildView>;
  /** Appends a skill group. */
  pasteSkillGroup: (paste: SkillGroupPaste) => Promise<BuildView>;
}

export type {
  AddGemInput,
  FixedWeaponSets,
  GemColor,
  GemCorruption,
  GemCost,
  GemEffectTooltip,
  GemOption,
  GemRequirements,
  GemReservation,
  GemStatSet,
  GemStatValue,
  GemTooltip,
  GemTooltipRequest,
  GroupSource,
  GroupWeaponSets,
  RankGemsInput,
  SkillCommands,
  SkillGroupPaste,
  SkillGroupPasteGem,
  SkillWeaponSets,
  GemRankEntry,
  GemRankStat,
  GemRankingResult,
  UpdateGemInput,
  UpdateSkillGroupInput,
  VaalSkill,
};
export type { SkillChoices } from "./skill-choices";
