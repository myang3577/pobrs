// Gem Options and Delete All of the mock backend.

// Levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// BuildView objects are mutable types that the rule rejects.

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { BuildView, Game, GemOption, GemView } from "../../types";
import type {
  DefaultGemLevel,
  GemOptions,
  GroupGemStates,
  SkillEffect,
  SupportGemTypes,
} from "../../types/gems";
import type { GemState } from "../../types/skills/group-states";

/** The Gem Options of a new Skills tab, as the Rust default. */
const DEFAULT_GEM_OPTIONS: GemOptions = {
  default_gem_level: "normalMaximum",
  default_gem_quality: 0,
  show_legacy_gems: false,
  show_support_gem_types: "ALL",
  sort_gems_by_dps: true,
  sort_gems_by_dps_field: "CombinedDPS",
};

const LEVEL_CHOICES: Readonly<Record<Game, readonly DefaultGemLevel[]>> = {
  poe1: ["normalMaximum", "corruptedMaximum", "awakenedMaximum", "characterLevel", "levelOne"],
  poe2: ["normalMaximum", "corruptedMaximum", "characterLevel"],
};

const SUPPORT_CHOICES: Readonly<Record<Game, readonly SupportGemTypes[]>> = {
  poe1: ["ALL", "NORMAL", "EXCEPTIONAL"],
  poe2: ["ALL", "LINEAGE", "NORMAL"],
};

/** Replaces the Gem Options. Rejects a choice of the other game, as the Rust command does. */
function setGemOptions(build: BuildView, options: GemOptions): BuildView {
  const valid =
    LEVEL_CHOICES[build.game].includes(options.default_gem_level) &&
    SUPPORT_CHOICES[build.game].includes(options.show_support_gem_types) &&
    options.default_gem_quality >= 0 &&
    options.default_gem_quality <= 23;
  if (!valid) {
    throw new Error("invalid Gem Options");
  }
  return { ...build, gem_options: options };
}

/** The level of a new gem: a simple form of the Rust rule, without level requirements. */
function mockDefaultGemLevel(build: BuildView, gem: GemOption | undefined): number {
  const natural = gem?.default_level ?? 20;
  const awakened = gem?.tags.includes("awakened") ?? false;
  const corruptedPlus = Number(build.game === "poe1" && !awakened);
  const levels: Readonly<Record<DefaultGemLevel, number>> = {
    awakenedMaximum: natural + 1,
    characterLevel: natural,
    corruptedMaximum: natural + corruptedPlus,
    levelOne: 1,
    normalMaximum: natural,
  };
  return levels[build.gem_options.default_gem_level];
}

/** Deletes every group. The groups that items grant stay, as the Rust sync adds them again. */
function removeAllSkillGroups(build: BuildView): BuildView {
  return { ...build, skills: build.skills.filter((group) => group.granted_by !== null) };
}

/** The mock row of a gem of a group. */
function mockEffect(gem: GemView, index: number, name: string): SkillEffect {
  const level = gem.level ?? 1;
  const quality = gem.quality ?? 0;
  const color = gem.color ?? null;
  return { base_level: level, base_quality: quality, color, gem: index, level, name, quality };
}

/**
 * The gem states of a group: the own level and quality, and the disabled reasons. Each active
 * skill whose gem does something has every support that does something.
 */
function mockGemStates(build: BuildView | undefined, groupIndex: number): GroupGemStates {
  const group = build?.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`not found: skill group ${groupIndex}`);
  }
  const gems = group.gems.map((gem): GemState => {
    let inactive: GemState["inactive"] = null;
    if (!gem.enabled) {
      inactive = "disabled";
    } else if (!group.enabled) {
      inactive = "group_disabled";
    }
    const [level, quality] = [gem.level ?? 1, gem.quality ?? 0];
    return { inactive, level, level_bonuses: [], quality, quality_bonuses: [] };
  });
  const supports = group.gems.flatMap((gem, index) => {
    if (!gem.is_support || gems[index]?.inactive !== null) {
      return [];
    }
    return [mockEffect(gem, index, gem.name_spec)];
  });
  const active_skills = group.active_skills.flatMap((name, skill) => {
    const index = group.active_skill_gems[skill] ?? -1;
    const gem = group.gems[index];
    if (gem === undefined || gems[index]?.inactive !== null) {
      return [];
    }
    return [{ effects: [mockEffect(gem, index, name), ...supports], minion: null }];
  });
  return { active_skills, gems };
}

export {
  DEFAULT_GEM_OPTIONS,
  mockDefaultGemLevel,
  mockGemStates,
  removeAllSkillGroups,
  setGemOptions,
};
