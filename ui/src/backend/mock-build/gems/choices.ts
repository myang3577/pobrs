// Demo skill choices and monster libraries.

// Demo levels and 1-based selections read clearer as literals, and null values mirror Rust.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, Game } from "../../types";
import type {
  MinionChoices,
  MonsterLevelBase,
  MonsterLibrary,
  MonsterLibraryCatalog,
  MonsterOption,
  SkillChoices,
  SkillChoicesUpdate,
} from "../../types/skill-choices";
import { DEFAULT_GEM_OPTIONS } from "./options";
import { demoSkillGroups } from "../skill-groups";

function monster(
  name: string,
  category: MonsterOption["category"],
  extra: Partial<MonsterOption> = {},
): MonsterOption {
  return {
    armour: 0.5,
    attack_time: 1.2,
    base_movement_speed: 35,
    block_chance: 0,
    category,
    chaos_resist: 0,
    cold_resist: 0,
    companion_reservation: 30,
    damage: 1.1,
    energy_shield: null,
    evasion: 0.25,
    fire_resist: 40,
    id: `Metadata/Monsters/${name.replaceAll(/\W/gu, "")}`,
    itemised_corpse: false,
    life: 2,
    lightning_resist: 0,
    name,
    recommended: true,
    reservation: 50,
    skill_names: ["Melee Attack"],
    spawn_locations: ["Demo Area (Act 1)"],
    spectre_reservation: 50,
    spell_block_chance: 0,
    ...extra,
  };
}

const MONSTERS: readonly MonsterOption[] = [
  monster("Bone Stalker", "Undead", {
    base_movement_speed: 42,
    block_chance: 15,
    fire_resist: 20,
    itemised_corpse: true,
    life: 1.5,
    recommended: false,
    skill_names: ["Bone Nova", "Melee Attack"],
    spawn_locations: ["The Crypt (Act 2)"],
  }),
  monster("Cinder Wolf", "Beast", {
    base_movement_speed: 48,
    damage: 1.6,
    energy_shield: 0.2,
    fire_resist: 40,
    life: 2.4,
    skill_names: ["Fire Breath", "Bite"],
    spawn_locations: ["The Den (Act 1)"],
  }),
  monster("Ember Priest", "Humanoid", {
    base_movement_speed: 30,
    cold_resist: 30,
    energy_shield: 0.5,
    fire_resist: 60,
    life: 1.8,
    skill_names: ["Flame Surge", "Curse Aura"],
    spawn_locations: ["The Temple (Act 3)"],
    spell_block_chance: 10,
  }),
];

const DEMO_LEVEL_TABLES: readonly MonsterLevelBase[] = Array.from(
  { length: 50 },
  (_item, index) => {
    const level = index + 1;
    return {
      armour: 100 + level * 25,
      evasion: 80 + level * 20,
      life: 500 + level * 150,
    };
  },
);

/** Empty catalog when game data is not loaded. */
const EMPTY_MONSTER_CATALOG: MonsterLibraryCatalog = {
  es_ratio: 40,
  level_tables: [],
  monsters: [],
};

function monstersForLibrary(library: MonsterLibrary): readonly MonsterOption[] {
  if (library === "beasts") {
    return MONSTERS.filter((entry) => entry.category === "Beast");
  }
  return MONSTERS;
}

/** The demo monsters that a library offers. */
function mockMonsters(game: Game, library: MonsterLibrary): MonsterLibraryCatalog {
  const monsters = monstersForLibrary(library);
  if (game === "poe1") {
    return {
      es_ratio: 40,
      level_tables: DEMO_LEVEL_TABLES.slice(0, 40),
      monsters,
    };
  }
  return {
    es_ratio: 100,
    level_tables: DEMO_LEVEL_TABLES,
    monsters,
  };
}

/** The choices of the demo main skill. Only the demo PoE 2 skill has some. */
function demoSkillChoices(game: Game, evaluated: boolean): SkillChoices | null {
  if (game !== "poe2" || !evaluated) {
    return null;
  }
  return {
    mines: null,
    minion: {
      options: [],
      selected: null,
      skill: 1,
      skills: [],
      source: "spectres",
      stat_set: 1,
      stat_sets: [],
    },
    part: 1,
    parts: [],
    stages: 1,
    stat_set: 1,
    stat_sets: ["Projectile", "Explosion"],
  };
}

/** The skill groups, skill choices, and monsters of the demo build. */
function demoSkills(
  game: Game,
  evaluated: boolean,
): Pick<BuildView, "beast_companions" | "gem_options" | "skill_choices" | "skills" | "spectres"> {
  return {
    beast_companions: [],
    gem_options: DEFAULT_GEM_OPTIONS,
    skill_choices: demoSkillChoices(game, evaluated),
    skills: demoSkillGroups(game, evaluated),
    spectres: [],
  };
}

function updateMinion(minion: MinionChoices, update: SkillChoicesUpdate): MinionChoices {
  return {
    ...minion,
    selected: update.minion ?? update.minion_item_set?.toString() ?? minion.selected,
    skill: update.minion_skill ?? minion.skill,
    stat_set: update.minion_stat_set ?? minion.stat_set,
  };
}

/** Mirrors `update_main_skill_choices`. */
function updateSkillChoices(build: BuildView, update: SkillChoicesUpdate): BuildView {
  const { skill_choices: choices } = build;
  if (choices === null) {
    throw new Error("the skill group has no active skill");
  }
  const minion = choices.minion && updateMinion(choices.minion, update);
  return {
    ...build,
    skill_choices: {
      ...choices,
      mines: update.mines ?? choices.mines,
      minion,
      part: update.skill_part ?? choices.part,
      stages: update.stages ?? choices.stages,
      stat_set: update.stat_set ?? choices.stat_set,
    },
  };
}

/** The minion choices of a skill that raises the monsters `ids`. */
function raisedMinions(minion: MinionChoices, ids: readonly string[]): MinionChoices {
  const options = MONSTERS.filter((entry) => ids.includes(entry.id));
  const selected = options.find(({ id }) => id === minion.selected) ?? options[0];
  return {
    ...minion,
    options: options.map(({ id, name }) => ({ id, name })),
    selected: selected?.id ?? null,
    skills: options.slice(0, 1).flatMap(() => ["Melee Attack", "Fire Breath"]),
  };
}

/** Mirrors `set_monster_library`. */
function setMonsterLibrary(
  build: BuildView,
  library: MonsterLibrary,
  ids: readonly string[],
): BuildView {
  if (library === "beasts") {
    return { ...build, beast_companions: ids };
  }
  const { skill_choices: choices } = build;
  if (!choices?.minion) {
    return { ...build, spectres: ids };
  }
  const minion = raisedMinions(choices.minion, ids);
  return { ...build, skill_choices: { ...choices, minion }, spectres: ids };
}

export { EMPTY_MONSTER_CATALOG, demoSkills, mockMonsters, setMonsterLibrary, updateSkillChoices };
