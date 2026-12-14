// Game formula constants from upstream `Modules/Data.lua` and `Modules/Build.lua`.
/* oxlint-disable eslint/no-magic-numbers */

const MAX_ENEMY_LEVEL = 85;
const MAX_AREA_LEVEL = MAX_ENEMY_LEVEL + 2;
const PENALTY_FREE_AREA_LEVEL = 70;
const AREA_PENALTY_MULTIPLIER = 0.06;
const FIRST_MAP_LEVEL = 68;
const MAP_TIER_OFFSET = 67;
const HIGH_LEVEL_START = 95;
const HIGH_LEVEL_BASE = 94;
const HIGH_LEVEL_PENALTIES: readonly number[] = [0.935, 0.885, 0.813, 0.7175, 0.6];
const MIN_DISPLAYED_MULTIPLIER = 0.01;
const PERCENT_SCALE = 100;

function triangular(count: number): number {
  return (count * (count + 1)) / 2;
}

/** Upstream `Data.lua` `effectiveMonsterLevel(areaLevel)`. */
function effectiveMonsterLevel(areaLevel: number): number {
  if (areaLevel <= PENALTY_FREE_AREA_LEVEL) {
    return areaLevel;
  }
  return areaLevel - triangular(areaLevel - PENALTY_FREE_AREA_LEVEL) * AREA_PENALTY_MULTIPLIER;
}

function highLevelPenalty(playerLevel: number): number {
  if (playerLevel < HIGH_LEVEL_START) {
    return 1;
  }
  const over = playerLevel - HIGH_LEVEL_BASE;
  const penalty = HIGH_LEVEL_PENALTIES[over - 1] ?? 0;
  return (1 / (1 + 0.1 * over)) * penalty;
}

function tierSuffix(areaLevel: number): string {
  if (areaLevel >= FIRST_MAP_LEVEL) {
    return ` (Tier ${areaLevel - MAP_TIER_OFFSET})`;
  }
  return "";
}

/**
 * Experience multiplier for `playerLevel` in an area of `areaLevel`, matching upstream
 * `Build.lua`.
 */
function experienceMultiplier(playerLevel: number, areaLevel: number): number {
  const safeZone = 3 + Math.floor(playerLevel / 16);
  const diff = Math.abs(playerLevel - effectiveMonsterLevel(areaLevel)) - safeZone;
  let mult = 1;
  if (diff > 0) {
    mult = ((playerLevel + 5) / (playerLevel + 5 + diff ** 2.5)) ** 1.5;
  }
  return mult * highLevelPenalty(playerLevel);
}

/**
 * Tooltip text for the top-bar character level input, matching upstream `Build.lua`:
 * `"Experience multiplier:"` followed by each area level (and map tier from 68) with > 1% XP.
 */
function experienceMultiplierTooltip(playerLevel: number): string {
  const lines = ["Experience multiplier:"];
  for (let level = 1; level <= MAX_AREA_LEVEL; level += 1) {
    const mult = experienceMultiplier(playerLevel, level);
    if (mult > MIN_DISPLAYED_MULTIPLIER) {
      lines.push(`${level}${tierSuffix(level)}: ${(mult * PERCENT_SCALE).toFixed(1)}%`);
    }
  }
  return lines.join("\n");
}

export { experienceMultiplier, experienceMultiplierTooltip };
