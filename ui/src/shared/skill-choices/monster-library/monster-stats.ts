// Minion stat calculations for the Monster Library stats panel (`Build.lua:1782-1835` PoE 1,
// `Build.lua:1749-1804` PoE 2).

// Level clamps and percentage/tenths divisors match upstream formulas verbatim.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  MonsterLevelBase,
  MonsterLibraryCatalog,
  MonsterOption,
} from "../../../backend/types/skill-choices";
import type { Game } from "../../../backend/types";

interface MonsterComputedStats {
  readonly life: number;
  readonly energyShield: number;
  readonly armour: number;
  readonly evasion: number;
  readonly block: string;
  readonly movementSpeed: string;
}

interface ComputeStatsOptions {
  readonly game: Game;
  readonly catalog: Pick<MonsterLibraryCatalog, "es_ratio" | "level_tables">;
  readonly gemLevel: number;
}

const DEFAULT_GEM_LEVEL = 20;

function movementSpeedText(baseSpeed: number | null): string {
  if (baseSpeed === null) {
    return "—";
  }
  return `${baseSpeed / 10} m/s`;
}

function scalePoe1(base: number, mult: number | null): number {
  if (mult === null) {
    return Math.round(base);
  }
  return Math.round(mult * base);
}

function computePoe2Stats(monster: MonsterOption, base: MonsterLevelBase): MonsterComputedStats {
  const rawLife = base.life * monster.life;
  const esShare = monster.energy_shield ?? 0;
  const totalEs = rawLife * esShare;
  return {
    armour: Math.round((1 + (monster.armour ?? 0)) * base.armour),
    block: String(monster.block_chance),
    energyShield: Math.round(totalEs),
    evasion: Math.round((1 + (monster.evasion ?? 0)) * base.evasion),
    life: Math.round(rawLife - totalEs),
    movementSpeed: movementSpeedText(monster.base_movement_speed),
  };
}

function computePoe1Stats(
  monster: MonsterOption,
  base: MonsterLevelBase,
  esRatio: number,
): MonsterComputedStats {
  const totalLife = base.life * monster.life;
  let totalEs = 0;
  if (monster.energy_shield !== null) {
    totalEs = totalLife * (monster.energy_shield * (esRatio / 100));
  }
  return {
    armour: scalePoe1(base.armour, monster.armour),
    block: `${monster.block_chance}% / ${monster.spell_block_chance}%`,
    energyShield: Math.floor(totalEs),
    evasion: scalePoe1(base.evasion, monster.evasion),
    life: Math.floor(totalLife),
    movementSpeed: movementSpeedText(monster.base_movement_speed),
  };
}

/** Computes displayed stats of `monster` at `gemLevel`, matching upstream `UpdateMinionDisplay`. */
function computeMonsterStats(
  monster: MonsterOption,
  { game, catalog, gemLevel }: ComputeStatsOptions,
): MonsterComputedStats {
  const maxLevel = Math.max(catalog.level_tables.length, 1);
  const clamped = Math.min(Math.max(Math.trunc(gemLevel) || 1, 1), maxLevel);
  const base = catalog.level_tables[clamped - 1] ?? { armour: 0, evasion: 0, life: 0 };
  if (game === "poe2") {
    return computePoe2Stats(monster, base);
  }
  return computePoe1Stats(monster, base, catalog.es_ratio);
}

export { DEFAULT_GEM_LEVEL, computeMonsterStats };
