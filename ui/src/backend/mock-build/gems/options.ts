// Gem Options and Delete All of the mock backend.

// Levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// BuildView objects are mutable types that the rule rejects.

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { BuildView, Game, GemOption } from "../../types";
import type { DefaultGemLevel, GemOptions, GemState, SupportGemTypes } from "../../types/gems";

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

/** The gem states of a group: the own level and quality, and the disabled reasons. */
function mockGemStates(build: BuildView | undefined, groupIndex: number): readonly GemState[] {
  const group = build?.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`not found: skill group ${groupIndex}`);
  }
  return group.gems.map((gem) => {
    let inactive: GemState["inactive"] = null;
    if (!gem.enabled) {
      inactive = "disabled";
    } else if (!group.enabled) {
      inactive = "group_disabled";
    }
    const supporting: number[] = [];
    if (gem.is_support && inactive === null) {
      supporting.push(...group.active_skills.map((_name, index) => index));
    }
    return {
      inactive,
      level: gem.level ?? 1,
      level_bonuses: [],
      quality: gem.quality ?? 0,
      quality_bonuses: [],
      supporting,
    };
  });
}

export {
  DEFAULT_GEM_OPTIONS,
  mockDefaultGemLevel,
  mockGemStates,
  removeAllSkillGroups,
  setGemOptions,
};
