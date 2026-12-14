// Validators of the gem tooltip, gem ranking, chosen gem level, and skill group weapon set
// Payloads.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  FixedWeaponSets,
  GemCorruption,
  GemCost,
  GemEffectTooltip,
  GemReservation,
  GemStatSet,
  GemStatValue,
  GemTooltip,
  GroupSource,
  GroupWeaponSets,
  SkillWeaponSets,
  VaalSkill,
} from "../../types/gems";
import type { GemRankEntry, GemRankStat, GemRankingResult } from "../../types";
import {
  expectArray,
  expectBoolean,
  expectCount,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseGemColor,
  parseStringArray,
} from "../primitives";
import type { JsonObject } from "../primitives";
import { parseGemState } from "./state";

const RANK_STATS: ReadonlySet<string> = new Set<GemRankStat>([
  "average_hit",
  "bleed",
  "combined_dps",
  "dot",
  "ehp",
  "full_dps",
  "hit_dps",
  "ignite",
  "max_hit",
  "poison",
]);

function isGemRankStat(value: unknown): value is GemRankStat {
  return typeof value === "string" && RANK_STATS.has(value);
}

function parseGemRankEntry(value: unknown, command: string, index: number): GemRankEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    delta: expectNullableNumber(obj, "delta", command),
    gem_id: expectString(obj, "gem_id", command),
    is_support: expectBoolean(obj, "is_support", command),
    name: expectString(obj, "name", command),
  };
}

/** Validates the response of `rank_gems`. */
function parseGemRankingResult(value: unknown, command: string): GemRankingResult {
  const obj = expectRecord(value, command, "response");
  const { stat } = obj;
  if (!isGemRankStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be a gem rank stat");
  }
  return {
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseGemRankEntry(entry, command, idx),
    ),
    gem_index: expectCount(obj, "gem_index", command),
    group_index: expectCount(obj, "group_index", command),
    stat,
  };
}

interface RecordField {
  readonly command: string;
  readonly key: string;
}

/** Validates each record of an array field of a gem tooltip with `parse`. */
function parseRecords<TItem>(
  obj: JsonObject,
  field: RecordField,
  parse: (entry: JsonObject, command: string) => TItem,
): readonly TItem[] {
  return expectArray(obj, field.key, field.command).map((entry, idx) =>
    parse(expectRecord(entry, field.command, `${field.key}[${idx}]`), field.command),
  );
}

function parseStatValue(obj: JsonObject, command: string): GemStatValue {
  return {
    stat: expectString(obj, "stat", command),
    value: expectNumber(obj, "value", command),
  };
}

function parseCost(obj: JsonObject, command: string): GemCost {
  return {
    amount: expectNumber(obj, "amount", command),
    resource: expectString(obj, "resource", command),
  };
}

function parseReservation(obj: JsonObject, command: string): GemReservation {
  return {
    amount: expectNumber(obj, "amount", command),
    percent: expectBoolean(obj, "percent", command),
    resource: expectString(obj, "resource", command),
  };
}

function parseStatSet(obj: JsonObject, command: string): GemStatSet {
  return {
    label: expectNullableString(obj, "label", command),
    stats: parseRecords(obj, { command, key: "stats" }, parseStatValue),
  };
}

function optional(obj: JsonObject, key: string, command: string): number | null {
  return expectNullableNumber(obj, key, command);
}

function parseEffect(obj: JsonObject, command: string): GemEffectTooltip {
  return {
    attack_damage_percent: optional(obj, "attack_damage_percent", command),
    attack_speed_percent: optional(obj, "attack_speed_percent", command),
    attack_time_secs: optional(obj, "attack_time_secs", command),
    cast_time_secs: optional(obj, "cast_time_secs", command),
    cooldown_secs: optional(obj, "cooldown_secs", command),
    cost_multiplier: optional(obj, "cost_multiplier", command),
    costs: parseRecords(obj, { command, key: "costs" }, parseCost),
    crit_chance: optional(obj, "crit_chance", command),
    damage_effectiveness_percent: optional(obj, "damage_effectiveness_percent", command),
    is_support: expectBoolean(obj, "is_support", command),
    name: expectString(obj, "name", command),
    quality_stats: parseRecords(obj, { command, key: "quality_stats" }, parseStatValue),
    reservations: parseRecords(obj, { command, key: "reservations" }, parseReservation),
    skill_id: expectString(obj, "skill_id", command),
    stat_sets: parseRecords(obj, { command, key: "stat_sets" }, parseStatSet),
    stored_uses: optional(obj, "stored_uses", command),
  };
}

/** Validates the response of `get_gem_tooltip`. */
function parseGemTooltip(value: unknown, command: string): GemTooltip {
  const obj = expectRecord(value, command, "response");
  const requirements = expectRecord(obj["requirements"], command, "requirements");
  return {
    color: parseGemColor(obj, command),
    effects: parseRecords(obj, { command, key: "effects" }, parseEffect),
    gem_id: expectNullableString(obj, "gem_id", command),
    is_support: expectBoolean(obj, "is_support", command),
    level: expectCount(obj, "level", command),
    max_level: expectCount(obj, "max_level", command),
    name: expectString(obj, "name", command),
    quality: expectCount(obj, "quality", command),
    requirements: {
      dex: expectCount(requirements, "dex", command),
      int: expectCount(requirements, "int", command),
      level: expectCount(requirements, "level", command),
      str: expectCount(requirements, "str", command),
    },
    skill_id: expectString(obj, "skill_id", command),
    state: parseGemState(obj["state"], command),
    tags: parseStringArray(obj, "tags", command),
  };
}

const WEAPON_SET_VALID_LENGTH = 3;

function parseSkillWeaponSets(value: unknown, command: string): SkillWeaponSets {
  const obj = expectRecord(value, command, "weapon_sets.sets");
  return {
    set1: expectBoolean(obj, "set1", command),
    set2: expectBoolean(obj, "set2", command),
    set3: expectBoolean(obj, "set3", command),
  };
}

function parseFixedWeaponSets(value: unknown, command: string): FixedWeaponSets | null {
  if (
    value === null ||
    value === "default_attack" ||
    value === "item" ||
    value === "reserves_in_all_sets"
  ) {
    return value;
  }
  throw invalidResponse(command, "expected 'weapon_sets.fixed' to be a known reason or null");
}

function parseValidWeaponSets(
  obj: JsonObject,
  command: string,
): readonly [boolean, boolean, boolean] {
  const raw = expectArray(obj, "valid", command);
  if (raw.length !== WEAPON_SET_VALID_LENGTH) {
    throw invalidResponse(command, "expected 'weapon_sets.valid' to have 3 entries");
  }
  const [first = true, second = true, third = true] = raw.map((entry, idx) =>
    expectBoolean({ entry }, "entry", `${command}.weapon_sets.valid[${idx}]`),
  );
  return [first, second, third];
}

function parseGroupWeaponSets(value: unknown, command: string): GroupWeaponSets | null {
  if (value === null || value === undefined) {
    return null;
  }
  const obj = expectRecord(value, command, "weapon_sets");
  return {
    count: expectCount(obj, "count", command),
    fixed: parseFixedWeaponSets(obj["fixed"], command),
    sets: parseSkillWeaponSets(obj["sets"], command),
    valid: parseValidWeaponSets(obj, command),
  };
}

const CORRUPTIONS: readonly GemCorruption[] = ["corrupted", "level_down", "level_up", "none"];

/** Validates the corruption of a gem. `null` for a gem that cannot have one. */
function parseGemCorruption(value: unknown, command: string): GemCorruption | null {
  if (value === null) {
    return null;
  }
  const corruption = CORRUPTIONS.find((entry) => entry === value);
  if (corruption === undefined) {
    throw invalidResponse(command, "expected 'corruption' to be a gem corruption or null");
  }
  return corruption;
}

/** Validates the skills of a Vaal gem. */
function parseVaalSkills(obj: JsonObject, command: string): readonly VaalSkill[] {
  return parseRecords(obj, { command, key: "vaal_skills" }, (skill) => ({
    enabled: expectBoolean(skill, "enabled", command),
    name: expectString(skill, "name", command),
  }));
}

/** Validates what grants a skill group. `null` for a group of the user. */
function parseGroupSource(value: unknown, command: string): GroupSource | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "granted_by");
  return {
    name: expectString(obj, "name", command),
  };
}

/** The lowest gem level. */
const MIN_GEM_LEVEL = 1;

/** Validates the level of a chosen gem (`get_chosen_gem_level`): a whole number of 1 or more. */
function parseGemLevel(value: unknown, command: string): number {
  if (typeof value !== "number" || !Number.isInteger(value) || value < MIN_GEM_LEVEL) {
    throw invalidResponse(command, "expected a gem level of 1 or more");
  }
  return value;
}

export {
  parseGemCorruption,
  parseGemLevel,
  parseGemTooltip,
  parseGroupSource,
  parseGroupWeaponSets,
  parseGemRankingResult,
  parseVaalSkills,
};
