// Hover tooltip of a gem, with its state in the build.

import type { Game } from "../index";
import type { GemColor } from "../gems";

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

/** Where a level or quality bonus comes from. */
type GemBonusSource = "corruption" | "modifiers" | "socket" | "supports";

/** A bonus to the level or the quality of a gem. It can be negative. */
interface GemBonus {
  readonly source: GemBonusSource;
  readonly amount: number;
}

/** Why a gem does nothing. */
type InactiveGem =
  | "cannot_apply"
  | "disabled"
  | "group_disabled"
  | "superseded"
  | "unsupported"
  | "unusable"
  | "weapon_set";

/** The state of a gem of a skill group. */
interface GemState {
  /** Level and quality with the bonuses. */
  readonly level: number;
  readonly quality: number;
  readonly level_bonuses: readonly GemBonus[];
  readonly quality_bonuses: readonly GemBonus[];
  /** `null` for a gem that does something. */
  readonly inactive: InactiveGem | null;
  /** Indices of the active skills in this group that this gem supports. */
  readonly supporting: readonly number[];
}

/** Position of a gem in the active skill set. */
interface GemSocket {
  readonly group_index: number;
  readonly gem_index: number;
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
  /** `null` for a gem that is not in a skill group. The effects have its level and quality. */
  readonly state: GemState | null;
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
  /** The gem in the active build, for its bonuses. `null` for a gem that is in no group. */
  readonly socket: GemSocket | null;
}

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
};
