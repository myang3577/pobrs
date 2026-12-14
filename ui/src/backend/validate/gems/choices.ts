// Validators of the skill choices and the monster libraries.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  MinionChoices,
  MinionSource,
  MonsterCategory,
  MonsterLevelBase,
  MonsterLibraryCatalog,
  MonsterOption,
  SkillChoices,
} from "../../types/skill-choices";
import {
  expectArray,
  expectBoolean,
  expectCount,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectRecords,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";
import type { JsonObject } from "../primitives";

const MINION_SOURCES: readonly MinionSource[] = ["beasts", "item_sets", "skill", "spectres"];

const MONSTER_CATEGORIES: readonly MonsterCategory[] = [
  "Beast",
  "Construct",
  "Demon",
  "Eldritch",
  "Humanoid",
  "Undead",
];

function parseMinionChoices(value: unknown, command: string): MinionChoices | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "skill_choices.minion");
  const source = MINION_SOURCES.find((entry) => entry === obj["source"]);
  if (source === undefined) {
    throw invalidResponse(command, "expected 'skill_choices.minion.source' to be a minion source");
  }
  return {
    options: expectArray(obj, "options", command).map((entry, idx) => {
      const option = expectRecord(entry, command, `options[${idx}]`);
      return {
        id: expectString(option, "id", command),
        name: expectString(option, "name", command),
      };
    }),
    selected: expectNullableString(obj, "selected", command),
    skill: expectCount(obj, "skill", command),
    skills: parseStringArray(obj, "skills", command),
    source,
    stat_set: expectCount(obj, "stat_set", command),
    stat_sets: parseStringArray(obj, "stat_sets", command),
  };
}

/** Validates the `skill_choices` of a build view or a Calcs view. */
function parseSkillChoices(obj: JsonObject, command: string): SkillChoices | null {
  const value = obj["skill_choices"];
  if (value === null) {
    return null;
  }
  const choices = expectRecord(value, command, "skill_choices");
  return {
    mines: expectNullableNumber(choices, "mines", command),
    minion: parseMinionChoices(choices["minion"], command),
    part: expectCount(choices, "part", command),
    parts: parseStringArray(choices, "parts", command),
    stages: expectNullableNumber(choices, "stages", command),
    stat_set: expectCount(choices, "stat_set", command),
    stat_sets: parseStringArray(choices, "stat_sets", command),
  };
}

function parseMonsterOption(obj: JsonObject, command: string): MonsterOption {
  const category = MONSTER_CATEGORIES.find((entry) => entry === obj["category"]);
  if (category === undefined) {
    throw invalidResponse(command, "expected 'category' to be a monster category");
  }
  return {
    armour: expectNullableNumber(obj, "armour", command),
    attack_time: expectNumber(obj, "attack_time", command),
    base_movement_speed: expectNullableNumber(obj, "base_movement_speed", command),
    block_chance: expectNumber(obj, "block_chance", command),
    category,
    chaos_resist: expectNumber(obj, "chaos_resist", command),
    cold_resist: expectNumber(obj, "cold_resist", command),
    companion_reservation: expectNullableNumber(obj, "companion_reservation", command),
    damage: expectNumber(obj, "damage", command),
    energy_shield: expectNullableNumber(obj, "energy_shield", command),
    evasion: expectNullableNumber(obj, "evasion", command),
    fire_resist: expectNumber(obj, "fire_resist", command),
    id: expectString(obj, "id", command),
    itemised_corpse: expectBoolean(obj, "itemised_corpse", command),
    life: expectNumber(obj, "life", command),
    lightning_resist: expectNumber(obj, "lightning_resist", command),
    name: expectString(obj, "name", command),
    recommended: expectBoolean(obj, "recommended", command),
    reservation: expectNullableNumber(obj, "reservation", command),
    skill_names: parseStringArray(obj, "skill_names", command),
    spawn_locations: parseStringArray(obj, "spawn_locations", command),
    spectre_reservation: expectNullableNumber(obj, "spectre_reservation", command),
    spell_block_chance: expectNumber(obj, "spell_block_chance", command),
  };
}

function parseLevelBase(obj: JsonObject, command: string): MonsterLevelBase {
  return {
    armour: expectNumber(obj, "armour", command),
    evasion: expectNumber(obj, "evasion", command),
    life: expectNumber(obj, "life", command),
  };
}

/** Validates the response of `list_monsters`. */
function parseMonsterLibraryCatalog(value: unknown, command: string): MonsterLibraryCatalog {
  const obj = expectRecord(value, command, "monster_library");
  return {
    es_ratio: expectNumber(obj, "es_ratio", command),
    level_tables: expectRecords(obj["level_tables"], command, "level_table").map((entry) =>
      parseLevelBase(entry, command),
    ),
    monsters: expectRecords(obj["monsters"], command, "monster").map((entry) =>
      parseMonsterOption(entry, command),
    ),
  };
}

export { parseMonsterLibraryCatalog, parseSkillChoices };
