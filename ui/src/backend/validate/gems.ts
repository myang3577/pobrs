// Validators of the gem tooltip and support gem ranking payloads.

import type {
  GemCost,
  GemEffectTooltip,
  GemReservation,
  GemStatSet,
  GemStatValue,
  GemTooltip,
} from "../types/gems";
import type { SupportRankEntry, SupportRankStat, SupportRankingResult } from "../types";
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
} from "./primitives";
import type { JsonObject } from "./primitives";

const RANK_STATS: ReadonlySet<string> = new Set<SupportRankStat>([
  "combined_dps",
  "ehp",
  "full_dps",
  "hit_dps",
  "max_hit",
]);

function isSupportRankStat(value: unknown): value is SupportRankStat {
  return typeof value === "string" && RANK_STATS.has(value);
}

function parseSupportRankEntry(value: unknown, command: string, index: number): SupportRankEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    color: parseGemColor(obj, command),
    delta: expectNumber(obj, "delta", command),
    gem_id: expectString(obj, "gem_id", command),
    level: expectCount(obj, "level", command),
    name: expectString(obj, "name", command),
    quality: expectCount(obj, "quality", command),
    relative_delta: expectNumber(obj, "relative_delta", command),
    skill_id: expectString(obj, "skill_id", command),
    tags: parseStringArray(obj, "tags", command),
  };
}

/** Validates the response of `rank_support_gems`. */
function parseSupportRankingResult(value: unknown, command: string): SupportRankingResult {
  const obj = expectRecord(value, command, "response");
  const { stat } = obj;
  if (!isSupportRankStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be a support rank stat");
  }
  return {
    baseline_value: expectNumber(obj, "baseline_value", command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseSupportRankEntry(entry, command, idx),
    ),
    group_index: expectCount(obj, "group_index", command),
    stat,
  };
}

const TOOLTIP = "get_gem_tooltip";

/** Validates each record of an array field of a gem tooltip with `parse`. */
function parseRecords<TItem>(
  obj: JsonObject,
  key: string,
  parse: (entry: JsonObject) => TItem,
): readonly TItem[] {
  return expectArray(obj, key, TOOLTIP).map((entry, idx) =>
    parse(expectRecord(entry, TOOLTIP, `${key}[${idx}]`)),
  );
}

function parseStatValue(obj: JsonObject): GemStatValue {
  return { stat: expectString(obj, "stat", TOOLTIP), value: expectNumber(obj, "value", TOOLTIP) };
}

function parseCost(obj: JsonObject): GemCost {
  return {
    amount: expectNumber(obj, "amount", TOOLTIP),
    resource: expectString(obj, "resource", TOOLTIP),
  };
}

function parseReservation(obj: JsonObject): GemReservation {
  return {
    amount: expectNumber(obj, "amount", TOOLTIP),
    percent: expectBoolean(obj, "percent", TOOLTIP),
    resource: expectString(obj, "resource", TOOLTIP),
  };
}

function parseStatSet(obj: JsonObject): GemStatSet {
  return {
    label: expectNullableString(obj, "label", TOOLTIP),
    stats: parseRecords(obj, "stats", parseStatValue),
  };
}

function optional(obj: JsonObject, key: string): number | null {
  return expectNullableNumber(obj, key, TOOLTIP);
}

function parseEffect(obj: JsonObject): GemEffectTooltip {
  return {
    attack_damage_percent: optional(obj, "attack_damage_percent"),
    attack_speed_percent: optional(obj, "attack_speed_percent"),
    attack_time_secs: optional(obj, "attack_time_secs"),
    cast_time_secs: optional(obj, "cast_time_secs"),
    cooldown_secs: optional(obj, "cooldown_secs"),
    cost_multiplier: optional(obj, "cost_multiplier"),
    costs: parseRecords(obj, "costs", parseCost),
    crit_chance: optional(obj, "crit_chance"),
    damage_effectiveness_percent: optional(obj, "damage_effectiveness_percent"),
    is_support: expectBoolean(obj, "is_support", TOOLTIP),
    name: expectString(obj, "name", TOOLTIP),
    quality_stats: parseRecords(obj, "quality_stats", parseStatValue),
    reservations: parseRecords(obj, "reservations", parseReservation),
    skill_id: expectString(obj, "skill_id", TOOLTIP),
    stat_sets: parseRecords(obj, "stat_sets", parseStatSet),
    stored_uses: optional(obj, "stored_uses"),
  };
}

/** Validates the response of `get_gem_tooltip`. */
function parseGemTooltip(value: unknown, command: string): GemTooltip {
  const obj = expectRecord(value, command, "response");
  const requirements = expectRecord(obj["requirements"], command, "requirements");
  return {
    color: parseGemColor(obj, command),
    effects: parseRecords(obj, "effects", parseEffect),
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
    tags: parseStringArray(obj, "tags", command),
  };
}

export { parseGemTooltip, parseSupportRankingResult };
