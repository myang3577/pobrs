// Stat formula components, Full DPS rows, and Calcs skill inspection payloads.

import type { NonFiniteKind, StatMap } from "./index";
import type { SkillChoices, SkillChoicesUpdate } from "./skill-choices";

/** Display unit of a stat formula component. */
type BreakdownUnit = "multiplier" | "number" | "per_second" | "percent";

/** One input or intermediate value of a stat formula. */
interface BreakdownComponent {
  readonly label: string;
  readonly value: number;
  readonly unit: BreakdownUnit;
  /** Context for the value. Absent when the label is enough. */
  readonly detail?: string | undefined;
}

/** Contribution of one skill to Full DPS. */
interface FullDpsSkillRow {
  /** Zero-based skill group index in the active skill set. */
  readonly group_index: number;
  readonly group_label: string;
  readonly skill_name: string;
  readonly count: number;
  readonly hit_dps: number;
  readonly dot_dps: number;
  readonly combined_dps: number;
  /** Percentage of Full DPS. */
  readonly share_percent: number;
}

/**
 * Skill that the Calcs tab calculates in place of the main skill. Absent fields keep the values
 * of the build.
 */
interface CalcsSkillTarget extends SkillChoicesUpdate {
  /** Zero-based skill group index in the active skill set. */
  readonly group_index?: number;
  /** 1-based index in the `active_skills` of the group. */
  readonly active_skill?: number;
}

/** Calculated stats of the build with the main skill of a `CalcsSkillTarget`. */
interface CalcsInspectView {
  readonly stats: StatMap;
  readonly non_finite_stats: Readonly<Record<string, NonFiniteKind>>;
  readonly flags: Readonly<Record<string, boolean>>;
  readonly strings: Readonly<Record<string, string>>;
  readonly full_dps_skills: readonly FullDpsSkillRow[];
  /** Choices of the skill. `null` when no gem grants it. */
  readonly skill_choices: SkillChoices | null;
  readonly warnings: readonly string[];
}

export type {
  BreakdownComponent,
  BreakdownUnit,
  CalcsInspectView,
  CalcsSkillTarget,
  FullDpsSkillRow,
};
