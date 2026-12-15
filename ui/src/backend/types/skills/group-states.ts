// The gem states and the active skill effects of a skill group (`AddSocketGroupTooltip`).

import type { GemColor } from "../gems";

/** Where a level or quality bonus comes from. */
type GemBonusSource = "corruption" | "global" | "item" | "socket" | "supports";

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
}

/** An effect of an active skill: an entry of upstream `activeSkill.effectList`. */
interface SkillEffect {
  readonly name: string;
  /** `null` for an effect without a color. */
  readonly color: GemColor | null;
  /**
   * Index of the gem of the group that gives the effect. `null` when an item, the imbued support,
   * or a gem of another group gives it, and for the skill of a minion.
   */
  readonly gem: number | null;
  /** Level and quality of the gem that gives the effect, or of the effect without a gem. */
  readonly base_level: number;
  readonly base_quality: number;
  /** Level and quality with the bonuses. */
  readonly level: number;
  readonly quality: number;
}

/** An active skill of a group with the effects that apply to it. */
interface ActiveSkillEffects {
  /** The active effect, then the supports that apply, in upstream order. */
  readonly effects: readonly SkillEffect[];
  /** The active effect of the skill of the main minion. `null` for a skill without a minion. */
  readonly minion: SkillEffect | null;
}

/** The gems of a skill group and its active skills. */
interface GroupGemStates {
  /** The state of each gem, in gem order. */
  readonly gems: readonly GemState[];
  /** The active skills that do something, in skill order. */
  readonly active_skills: readonly ActiveSkillEffects[];
  /** Display names of the sources that grant enemy explosions (`explodeSources`). */
  readonly explode_sources?: readonly string[] | undefined;
  /** Whether no support applies to the skill that an item grants to the group (`noSupports`). */
  readonly no_supports?: true | undefined;
}

export type {
  ActiveSkillEffects,
  GemBonus,
  GemBonusSource,
  GemState,
  GroupGemStates,
  InactiveGem,
  SkillEffect,
};
