// Demo fixtures mirror the JSON that the Rust commands return, including field order.
/* oxlint-disable eslint/sort-keys */

// Demo effects, levels, and qualities read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type {
  BuildView,
  Game,
  GemColor,
  GemOption,
  GemRankEntry,
  GemRankStat,
  GemRankingResult,
  RankGemsInput,
} from "../../types";

function gemOption(name: string, color: GemColor, tags: readonly string[]): GemOption {
  return {
    name,
    gem_id: `Gems/${name.replaceAll(/\W/gu, "")}`,
    skill_id: name.replaceAll(/\W/gu, ""),
    is_support: false,
    color,
    default_level: 20,
    level_requirement: 1,
    is_exceptional: tags.includes("exceptional") || tags.includes("lineage"),
    tags,
    can_imbue: false,
    listing: "listed",
  };
}

function active(name: string, color: GemColor, tags: readonly string[]): GemOption {
  return gemOption(name, color, ["grants_active_skill", ...tags]);
}

function support(name: string, color: GemColor, tags: readonly string[]): GemOption {
  const base = gemOption(name, color, tags);
  return {
    ...base,
    default_level: 5,
    gem_id: `${base.gem_id}Support`,
    is_support: true,
    can_imbue: !tags.includes("exceptional"),
    skill_id: `${base.skill_id}Support`,
  };
}

const POE1_GEMS: readonly GemOption[] = [
  active("Cleave", "str", ["attack", "area", "melee", "strength"]),
  active("Fireball", "int", ["spell", "projectile", "fire", "intelligence"]),
  active("Arc", "int", ["spell", "chaining", "lightning", "intelligence"]),
  active("Spectral Throw", "dex", ["attack", "projectile", "dexterity"]),
  active("Vaal Grace", "none", ["aura", "vaal"]),
  support("Added Fire Damage Support", "int", ["support", "fire"]),
  support("Melee Physical Damage Support", "str", ["support", "melee"]),
  support("Faster Attacks Support", "dex", ["support", "attack"]),
  support("Awakened Added Fire Damage Support", "int", ["support", "fire", "awakened"]),
  support("Enlighten Support", "int", ["support", "exceptional"]),
];

const POE2_GEMS: readonly GemOption[] = [
  active("Ball Lightning", "int", ["spell", "projectile", "lightning"]),
  active("Falling Thunder", "dex", ["attack", "melee", "lightning"]),
  active("Hammer of the Gods", "str", ["attack", "melee", "slam"]),
  active("Defiance", "none", ["buff", "persistent"]),
  support("Chain I", "none", ["support", "chaining"]),
  support("Fire Infusion", "int", ["support", "fire"]),
  support("Rapid Attacks I", "dex", ["support", "attack"]),
  support("Heirloom Flame", "str", ["support", "fire", "lineage"]),
];

/** Sample gems, sorted like the Rust command: name, then active before support. */
function mockGems(game: Game): readonly GemOption[] {
  let gems = POE1_GEMS;
  if (game === "poe2") {
    gems = POE2_GEMS;
  }
  return gems.toSorted(
    (left, right) =>
      left.name.localeCompare(right.name) || Number(left.is_support) - Number(right.is_support),
  );
}

/** How a command names a gem. The Rust backend resolves by gem ID, then skill ID, then name. */
interface MockGemPick {
  readonly nameSpec: string;
  readonly gemId?: string | null | undefined;
  readonly skillId?: string | null | undefined;
}

/** The sample gem that `pick` names, or `undefined` for an unknown gem. */
function findMockGem(game: Game, pick: MockGemPick): GemOption | undefined {
  const catalog = mockGems(game);
  return (
    catalog.find((gem) => gem.gem_id === pick.gemId) ??
    catalog.find((gem) => gem.skill_id === pick.skillId) ??
    catalog.find((gem) => gem.name === pick.nameSpec.trim())
  );
}

/** Skill part counts of multi-part sample gems. The Rust backend reads them from game data. */
const PART_COUNTS: ReadonlyMap<string, number> = new Map([["Spectral Throw", 2]]);

/** The skill part count of a sample gem, or 0 when the gem has no selectable parts. */
function mockGemPartCount(name: string): number {
  return PART_COUNTS.get(name) ?? 0;
}

/** Calculation output keys of each stat. The first key that the build has gives the value. */
const RANK_STAT_KEYS: Readonly<Record<GemRankStat, readonly string[]>> = {
  combined_dps: ["CombinedDPS", "TotalDPS"],
  hit_dps: ["TotalDPS"],
  full_dps: ["FullDPS"],
  average_hit: ["AverageDamage"],
  dot: ["TotalDot"],
  bleed: ["BleedDPS"],
  ignite: ["IgniteDPS"],
  poison: ["TotalPoisonDPS"],
  ehp: ["TotalEHP"],
  max_hit: ["SecondMinimalMaximumHitTaken", "PhysicalMaximumHitTaken"],
};

/** A fixed effect of each support on each stat: -6% to +30% damage, -2% to +2% defence. */
function mockEffect(gem: GemOption, stat: GemRankStat): number {
  const seed = new TextEncoder().encode(gem.name).reduce((sum, byte) => sum + byte, 0);
  if (stat === "ehp" || stat === "max_hit") {
    return ((seed % 5) - 2) / 100;
  }
  return ((seed % 37) - 6) / 100;
}

function baselineOf(build: BuildView, stat: GemRankStat): number | undefined {
  return RANK_STAT_KEYS[stat]
    .map((key) => build.stats[key])
    .find((value): value is number => typeof value === "number" && Number.isFinite(value));
}

/** The supports of the game that the group does not hold yet, by name or name spec. */
function candidateSupports(build: BuildView, input: RankGemsInput): readonly GemOption[] {
  const group = build.skills[input.groupIndex];
  if (group === undefined) {
    throw new Error(`skill group ${input.groupIndex} not found`);
  }
  if (input.gemIndex > group.gems.length) {
    throw new Error(`gem slot ${input.gemIndex} of skill group ${input.groupIndex} not found`);
  }
  const socketed = new Set(group.gems.map((gem) => gem.name_spec));
  return mockGems(build.game).filter(
    (gem) =>
      gem.is_support &&
      !socketed.has(gem.name) &&
      !socketed.has(gem.name.replace(/ Support$/u, "")),
  );
}

/** The demo stat change of a gem. Without a baseline, the gem has none. */
function mockDelta(gem: GemOption, stat: GemRankStat, baseline: number | undefined): number | null {
  if (baseline === undefined) {
    return null;
  }
  return baseline * mockEffect(gem, stat);
}

/**
 * Demo gem ranking: every support that the group does not hold yet, with a fixed effect per
 * gem and stat. Without a baseline, no gem has a delta. It checks its input like the Rust command.
 */
function mockGemRanking(build: BuildView, input: RankGemsInput): GemRankingResult {
  const baseline = baselineOf(build, input.stat);
  const entries: readonly GemRankEntry[] = candidateSupports(build, input)
    .map((gem): GemRankEntry => ({
      gem_id: gem.gem_id,
      name: gem.name,
      is_support: gem.is_support,
      delta: mockDelta(gem, input.stat, baseline),
    }))
    .toSorted(
      (left, right) =>
        (right.delta ?? -Infinity) - (left.delta ?? -Infinity) ||
        left.name.localeCompare(right.name),
    );
  return {
    group_index: input.groupIndex,
    gem_index: input.gemIndex,
    stat: input.stat,
    entries,
  };
}

export { findMockGem, mockGemPartCount, mockGems, mockGemRanking };
export { mockSkillEditPreview } from "./skill-preview";
