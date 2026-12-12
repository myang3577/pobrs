// The choices of the Gem Options of each game, with the labels and descriptions of upstream
// (`SkillsTab.lua`, `defaultGemLevelList`, `showSupportGemTypeList`, `sortGemTypeList`).

import type {
  DefaultGemLevel,
  GemOptions,
  GemSortField,
  SupportGemTypes,
} from "../../../backend/types/gems";
import type { Game } from "../../../backend/types";

interface Choice<TValue extends string> {
  readonly value: TValue;
  readonly label: string;
  /** Hint of the choice. */
  readonly description?: string;
}

const NORMAL_MAXIMUM: Choice<DefaultGemLevel> = {
  description: "All gems default to their highest valid non-corrupted gem level.",
  label: "Normal Maximum",
  value: "normalMaximum",
};
const CORRUPTED_MAXIMUM: Choice<DefaultGemLevel> = {
  description:
    "Normal gems default to their highest valid corrupted gem level.\n" +
    "Awakened gems default to their highest valid non-corrupted gem level.",
  label: "Corrupted Maximum",
  value: "corruptedMaximum",
};
const CHARACTER_LEVEL: Choice<DefaultGemLevel> = {
  description:
    "All gems default to their highest valid non-corrupted gem level that your character meets " +
    "the level requirement for.\nThis hides gems with a minimum level requirement above your " +
    "character level, preventing them from showing up in the dropdown list.",
  label: "Match Character Level",
  value: "characterLevel",
};

const DEFAULT_LEVEL_CHOICES: Readonly<Record<Game, readonly Choice<DefaultGemLevel>[]>> = {
  poe1: [
    NORMAL_MAXIMUM,
    CORRUPTED_MAXIMUM,
    {
      description: "All gems default to their highest valid corrupted gem level.",
      label: "Awakened Maximum",
      value: "awakenedMaximum",
    },
    CHARACTER_LEVEL,
    { description: "All gems default to level 1.", label: "Level 1", value: "levelOne" },
  ],
  poe2: [NORMAL_MAXIMUM, CORRUPTED_MAXIMUM, CHARACTER_LEVEL],
};

const SUPPORT_TYPE_CHOICES: Readonly<Record<Game, readonly Choice<SupportGemTypes>[]>> = {
  poe1: [
    { label: "All", value: "ALL" },
    { label: "Non-Exceptional", value: "NORMAL" },
    { label: "Exceptional", value: "EXCEPTIONAL" },
  ],
  poe2: [
    { label: "All", value: "ALL" },
    { label: "Lineage", value: "LINEAGE" },
    { label: "Non-Lineage", value: "NORMAL" },
  ],
};

const SORT_FIELD_CHOICES: readonly Choice<GemSortField>[] = [
  { label: "Full DPS", value: "FullDPS" },
  { label: "Combined DPS", value: "CombinedDPS" },
  { label: "Hit DPS", value: "TotalDPS" },
  { label: "Average Hit", value: "AverageDamage" },
  { label: "DoT DPS", value: "TotalDot" },
  { label: "Bleed DPS", value: "BleedDPS" },
  { label: "Ignite DPS", value: "IgniteDPS" },
  { label: "Poison DPS", value: "TotalPoisonDPS" },
  { label: "Effective Hit Pool", value: "TotalEHP" },
];

/** Highest default gem quality that upstream accepts. */
const MAX_DEFAULT_GEM_QUALITY = 23;

/** The Gem Options of a new Skills tab, while no build is open. */
const NEW_TAB_GEM_OPTIONS: GemOptions = {
  default_gem_level: "normalMaximum",
  default_gem_quality: 0,
  show_legacy_gems: false,
  show_support_gem_types: "ALL",
  sort_gems_by_dps: true,
  sort_gems_by_dps_field: "CombinedDPS",
};

export {
  DEFAULT_LEVEL_CHOICES,
  MAX_DEFAULT_GEM_QUALITY,
  NEW_TAB_GEM_OPTIONS,
  SORT_FIELD_CHOICES,
  SUPPORT_TYPE_CHOICES,
};
export type { Choice };
