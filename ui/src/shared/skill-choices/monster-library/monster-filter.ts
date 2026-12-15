// Filter, search-mode, and sort logic matching upstream `MinionSearchListControl.lua`.

// Zero, one, and 100 for percentage scaling read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  MonsterCategory,
  MonsterLibrary,
  MonsterOption,
} from "../../../backend/types/skill-choices";
import type { Game } from "../../../backend/types";

const MONSTER_CATEGORIES: readonly MonsterCategory[] = [
  "Beast",
  "Humanoid",
  "Eldritch",
  "Construct",
  "Demon",
  "Undead",
];

type MonsterSearchMode = "both" | "names" | "skills";

type MonsterSortMode =
  | "attack_speed"
  | "chaos_resist"
  | "cold_resist"
  | "companion_reservation"
  | "damage"
  | "energy_shield"
  | "fire_resist"
  | "life"
  | "lightning_resist"
  | "movement_speed"
  | "name"
  | "spectre_reservation"
  | "total_hp"
  | "total_resist";

interface MonsterSortOption {
  readonly value: MonsterSortMode;
  readonly label: string;
}

const SORT_PREFIX: readonly MonsterSortOption[] = [
  { label: "Sort by Names", value: "name" },
  { label: "Sort by Life + ES", value: "total_hp" },
  { label: "Sort by Life", value: "life" },
  { label: "Sort by Energy Shield", value: "energy_shield" },
  { label: "Sort by Attack Speed", value: "attack_speed" },
  { label: "Sort by Base Damage", value: "damage" },
];

const POE2_RESERVATION_SORTS: readonly MonsterSortOption[] = [
  { label: "Sort by Companion Reservation", value: "companion_reservation" },
  { label: "Sort by Spectre Reservation", value: "spectre_reservation" },
];

const SORT_SUFFIX: readonly MonsterSortOption[] = [
  { label: "Sort by Fire Resistance", value: "fire_resist" },
  { label: "Sort by Cold Resistance", value: "cold_resist" },
  { label: "Sort by Lightning Resistance", value: "lightning_resist" },
  { label: "Sort by Chaos Resistance", value: "chaos_resist" },
  { label: "Sort by Total Resistance", value: "total_resist" },
  { label: "Sort by Movement Speed", value: "movement_speed" },
];

const POE1_SORT_OPTIONS: readonly MonsterSortOption[] = [...SORT_PREFIX, ...SORT_SUFFIX];
const POE2_SORT_OPTIONS: readonly MonsterSortOption[] = [
  ...SORT_PREFIX,
  ...POE2_RESERVATION_SORTS,
  ...SORT_SUFFIX,
];

function sortOptionsForGame(game: Game): readonly MonsterSortOption[] {
  if (game === "poe2") {
    return POE2_SORT_OPTIONS;
  }
  return POE1_SORT_OPTIONS;
}

const ALL_CATEGORIES: Readonly<Record<MonsterCategory, boolean>> = {
  Beast: true,
  Construct: true,
  Demon: true,
  Eldritch: true,
  Humanoid: true,
  Undead: true,
};

interface MonsterFilter {
  readonly query: string;
  readonly searchMode: MonsterSearchMode;
  readonly sortMode: MonsterSortMode;
  readonly categories: Readonly<Record<MonsterCategory, boolean>>;
  /** Whether the list also shows monsters that upstream does not recommend. */
  readonly showAll: boolean;
  /** Whether the list shows only corpses that players trade (PoE 1). */
  readonly corpsesOnly: boolean;
}

interface FilterOptions {
  readonly game: Game;
  readonly library: MonsterLibrary;
  readonly esRatio: number;
}

const DEFAULT_FILTER_OPTIONS: FilterOptions = {
  esRatio: 40,
  game: "poe1",
  library: "spectres",
};

const INITIAL_MONSTER_FILTER: MonsterFilter = {
  categories: ALL_CATEGORIES,
  corpsesOnly: false,
  query: "",
  searchMode: "names",
  showAll: false,
  sortMode: "name",
};

function matchesQuery(monster: MonsterOption, query: string, mode: MonsterSearchMode): boolean {
  const needle = query.trim().toLowerCase();
  if (needle === "") {
    return true;
  }
  const matchName = monster.name.toLowerCase().includes(needle);
  if (mode === "names") {
    return matchName;
  }
  const matchSkill = monster.skill_names.some((skill) => skill.toLowerCase().includes(needle));
  if (mode === "skills") {
    return matchSkill;
  }
  return matchName || matchSkill;
}

function poe1HitPointKey(
  monster: MonsterOption,
  mode: "energy_shield" | "life" | "total_hp",
  esRatio: number,
): number {
  const esValue = (monster.energy_shield ?? 0) * (esRatio / 100) * monster.life;
  if (mode === "life") {
    return monster.life;
  }
  if (mode === "energy_shield") {
    return esValue;
  }
  return monster.life + esValue;
}

function poe2HitPointKey(
  monster: MonsterOption,
  mode: "energy_shield" | "life" | "total_hp",
): number {
  const es = monster.energy_shield ?? 0;
  if (mode === "life") {
    return monster.life * (1 - es);
  }
  if (mode === "energy_shield") {
    return es * monster.life;
  }
  return monster.life;
}

function hitPointKey(
  monster: MonsterOption,
  mode: "energy_shield" | "life" | "total_hp",
  options: FilterOptions,
): number {
  if (options.game === "poe1") {
    return poe1HitPointKey(monster, mode, options.esRatio);
  }
  return poe2HitPointKey(monster, mode);
}

function resistKey(
  monster: MonsterOption,
  mode: "chaos_resist" | "cold_resist" | "fire_resist" | "lightning_resist" | "total_resist",
): number {
  switch (mode) {
    case "fire_resist": {
      return monster.fire_resist;
    }
    case "cold_resist": {
      return monster.cold_resist;
    }
    case "lightning_resist": {
      return monster.lightning_resist;
    }
    case "chaos_resist": {
      return monster.chaos_resist;
    }
    case "total_resist": {
      return (
        monster.fire_resist + monster.cold_resist + monster.lightning_resist + monster.chaos_resist
      );
    }
    default: {
      return 0;
    }
  }
}

function numericSortKey(
  monster: MonsterOption,
  mode: MonsterSortMode,
  options: FilterOptions,
): number {
  switch (mode) {
    case "name": {
      return 0;
    }
    case "total_hp":
    case "life":
    case "energy_shield": {
      return hitPointKey(monster, mode, options);
    }
    case "fire_resist":
    case "cold_resist":
    case "lightning_resist":
    case "chaos_resist":
    case "total_resist": {
      return resistKey(monster, mode);
    }
    case "attack_speed": {
      return monster.attack_time;
    }
    case "damage": {
      return monster.damage;
    }
    case "companion_reservation": {
      return monster.companion_reservation ?? Number.POSITIVE_INFINITY;
    }
    case "spectre_reservation": {
      return monster.spectre_reservation ?? Number.POSITIVE_INFINITY;
    }
    case "movement_speed": {
      return monster.base_movement_speed ?? 0;
    }
    default: {
      return 0;
    }
  }
}

const ASCENDING_SORTS: ReadonlySet<MonsterSortMode> = new Set([
  "attack_speed",
  "companion_reservation",
  "name",
  "spectre_reservation",
]);

function compareByKey(leftVal: number, rightVal: number, ascending: boolean): number {
  if (ascending) {
    return leftVal - rightVal;
  }
  return rightVal - leftVal;
}

/**
 * Filters and sorts monsters according to upstream `OpenSpectreLibrary` and
 * `MinionSearchListControl`.
 */
function filterMonsters(
  monsters: readonly MonsterOption[],
  filter: MonsterFilter,
  options: FilterOptions = DEFAULT_FILTER_OPTIONS,
): readonly MonsterOption[] {
  const filtered = monsters.filter(
    (monster) =>
      (filter.showAll || monster.recommended) &&
      (!filter.corpsesOnly || monster.itemised_corpse) &&
      (options.library === "beasts" || filter.categories[monster.category]) &&
      matchesQuery(monster, filter.query, filter.searchMode),
  );
  const ascending = ASCENDING_SORTS.has(filter.sortMode);
  return filtered.toSorted((left, right) => {
    if (filter.sortMode === "name") {
      return left.name.localeCompare(right.name);
    }
    const leftVal = numericSortKey(left, filter.sortMode, options);
    const rightVal = numericSortKey(right, filter.sortMode, options);
    if (leftVal === rightVal) {
      return left.name.localeCompare(right.name);
    }
    return compareByKey(leftVal, rightVal, ascending);
  });
}

export {
  ALL_CATEGORIES,
  INITIAL_MONSTER_FILTER,
  MONSTER_CATEGORIES,
  filterMonsters,
  sortOptionsForGame,
};
export type { MonsterFilter, MonsterSearchMode };
