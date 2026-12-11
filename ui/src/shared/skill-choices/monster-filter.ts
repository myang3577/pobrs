import type { MonsterCategory, MonsterOption } from "../../backend/types/skill-choices";

const MONSTER_CATEGORIES: readonly MonsterCategory[] = [
  "Beast",
  "Humanoid",
  "Eldritch",
  "Construct",
  "Demon",
  "Undead",
];

interface MonsterFilter {
  readonly query: string;
  readonly category: MonsterCategory | "all";
  /** Whether the list also shows monsters that upstream does not recommend. */
  readonly showAll: boolean;
  /** Whether the list shows only corpses that players trade (PoE 1). */
  readonly corpsesOnly: boolean;
}

function matchesQuery(monster: MonsterOption, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return [monster.name, ...monster.spawn_locations].some((text) =>
    text.toLowerCase().includes(needle),
  );
}

/** The monsters that the filter shows. */
function filterMonsters(
  monsters: readonly MonsterOption[],
  filter: MonsterFilter,
): readonly MonsterOption[] {
  return monsters.filter(
    (monster) =>
      (filter.showAll || monster.recommended) &&
      (!filter.corpsesOnly || monster.itemised_corpse) &&
      (filter.category === "all" || monster.category === filter.category) &&
      matchesQuery(monster, filter.query),
  );
}

export { MONSTER_CATEGORIES, filterMonsters };
export type { MonsterFilter };
