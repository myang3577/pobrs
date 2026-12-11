// Gem browser options, gem tooltips, gem ranking, and skill group copy payloads of the
// Rust commands.

import type { BuildView, Game } from "./index";
import type { GemTooltip, GemTooltipRequest } from "./gem-tooltip";
import type { MonsterLibrary, MonsterOption, SkillChoicesUpdate } from "./skill-choices";
import type { CalcsSkillChoicesInput } from "./calcs";

/** Attribute color of a gem. `none` means no single highest requirement. */
type GemColor = "dex" | "int" | "none" | "str";

/**
 * Gem lists that offer a gem: every list, the list of imbued supports, or the list of gems that the
 * game does not drop any more.
 */
type GemListing = "imbued" | "legacy" | "listed";

/** A gem that the gem browser offers. `default_level` is the level that a new gem starts at. */
interface GemOption {
  readonly name: string;
  readonly gem_id: string;
  readonly skill_id: string;
  readonly is_support: boolean;
  readonly color: GemColor;
  readonly default_level: number;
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

/** Stat change of adding one gem to a skill group. */
interface GemRankEntry {
  readonly gem_id: string;
  readonly skill_id: string;
  readonly name: string;
  readonly is_support: boolean;
  readonly listing: GemListing;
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
 * Gem tooltip, skill choice, monster library, and skill group order commands. Each edit is one
 * undo entry.
 */
interface SkillCommands {
  getGemTooltip: (request: GemTooltipRequest) => Promise<GemTooltip>;
  /** Changes the choices of the main skill. */
  updateMainSkillChoices: (choices: SkillChoicesUpdate) => Promise<BuildView>;
  /** Changes the choices of the Calcs tab. The main output keeps its choices. */
  updateCalcsSkillChoices: (input: CalcsSkillChoicesInput) => Promise<BuildView>;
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
  GemListing,
  GemOption,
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
} from "./gem-tooltip";
export type { SkillChoices } from "./skill-choices";
