// Demo skill choices and monster libraries.

// Demo levels and 1-based selections read clearer as literals, and null values mirror Rust.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, Game } from "../../types";
import type {
  MinionChoices,
  MonsterLibrary,
  MonsterOption,
  SkillChoices,
  SkillChoicesUpdate,
} from "../../types/skill-choices";
import { DEFAULT_GEM_OPTIONS } from "./options";
import { demoSkillGroups } from "../skill-groups";

function monster(
  name: string,
  category: MonsterOption["category"],
  recommended: boolean,
): MonsterOption {
  return {
    category,
    chaos_resist: 0,
    cold_resist: 0,
    fire_resist: 40,
    id: `Metadata/Monsters/${name.replaceAll(/\W/gu, "")}`,
    itemised_corpse: false,
    lightning_resist: 0,
    name,
    recommended,
    reservation: 50,
    spawn_locations: ["Demo Area (Act 1)"],
  };
}

const MONSTERS: readonly MonsterOption[] = [
  monster("Bone Stalker", "Undead", false),
  monster("Cinder Wolf", "Beast", true),
  monster("Ember Priest", "Humanoid", true),
];

/** The demo monsters that a library offers. */
function mockMonsters(library: MonsterLibrary): readonly MonsterOption[] {
  if (library === "beasts") {
    return MONSTERS.filter((entry) => entry.category === "Beast");
  }
  return MONSTERS;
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

export { demoSkills, mockMonsters, setMonsterLibrary, updateSkillChoices };
