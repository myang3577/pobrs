// Tauri payloads serialize Rust Option::None as JSON null.

// Weapon sets are numbered 0, 1, and 2, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AllocMode,
  AnointRankEntry,
  AnointRankResult,
  ClusterNotablePower,
  NodePowerEntry,
  NodePowerRequest,
  NodePowerResult,
  PowerMetric,
  PowerStat,
} from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "./primitives";

const POWER_STATS: ReadonlySet<string> = new Set<PowerStat>([
  "chaos_max_hit",
  "cold_max_hit",
  "combined_dps",
  "dps",
  "ehp",
  "es",
  "fire_max_hit",
  "full_dps",
  "life",
  "lightning_max_hit",
  "physical_max_hit",
]);

function isPowerStat(value: unknown): value is PowerStat {
  return typeof value === "string" && POWER_STATS.has(value);
}

function parsePowerStat(obj: Readonly<Record<string, unknown>>, command: string): PowerStat {
  const { stat } = obj;
  if (!isPowerStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be a power stat");
  }
  return stat;
}

function parsePowerMetric(value: unknown, command: string): PowerMetric {
  const obj = expectRecord(value, command, "request.metric");
  const { kind } = obj;
  if (kind === "offence_defence") {
    return { kind };
  }
  if (kind === "stat") {
    return { kind, stat: expectString(obj, "stat", command) };
  }
  throw invalidResponse(command, "expected 'request.metric' to be a power metric");
}

function parseWeaponSet(obj: Readonly<Record<string, unknown>>, command: string): AllocMode {
  const set = expectNumber(obj, "weapon_set", command);
  if (set === 0 || set === 1 || set === 2 || set === 3) {
    return set;
  }
  throw invalidResponse(command, "expected 'weapon_set' to be 0, 1, 2, or 3");
}

function parseNodePowerRequest(value: unknown, command: string): NodePowerRequest {
  const obj = expectRecord(value, command, "request");
  return {
    max_depth: expectNullableNumber(obj, "max_depth", command),
    metric: parsePowerMetric(obj["metric"], command),
    weapon_set: parseWeaponSet(obj, command),
  };
}

function parseNodePowerEntry(value: unknown, command: string, index: number): NodePowerEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    allocated: expectBoolean(obj, "allocated", command),
    defence: expectNullableNumber(obj, "defence", command),
    mastery_effect: expectNullableNumber(obj, "mastery_effect", command),
    node_id: expectNumber(obj, "node_id", command),
    per_point: expectNumber(obj, "per_point", command),
    per_point_text: expectString(obj, "per_point_text", command),
    points: expectNullableNumber(obj, "points", command),
    power: expectNumber(obj, "power", command),
    power_text: expectString(obj, "power_text", command),
  };
}

function parseClusterKind(value: unknown, command: string, index: number): "keystone" | "notable" {
  if (value === "keystone" || value === "notable") {
    return value;
  }
  throw invalidResponse(command, `expected 'clusters[${index}].kind' to be notable or keystone`);
}

function parseClusterNotablePower(
  value: unknown,
  command: string,
  index: number,
): ClusterNotablePower {
  const obj = expectRecord(value, command, `clusters[${index}]`);
  return {
    kind: parseClusterKind(obj["kind"], command, index),
    name: expectString(obj, "name", command),
    node_id: expectNumber(obj, "node_id", command),
    power: expectNumber(obj, "power", command),
    power_text: expectString(obj, "power_text", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

function parseNodePowerResult(value: unknown, command: string): NodePowerResult {
  const obj = expectRecord(value, command, "response");
  return {
    clusters: expectArray(obj, "clusters", command).map((cluster, idx) =>
      parseClusterNotablePower(cluster, command, idx),
    ),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseNodePowerEntry(entry, command, idx),
    ),
    lower_is_better: expectBoolean(obj, "lower_is_better", command),
    request: parseNodePowerRequest(obj["request"], command),
  };
}

function parseAnointRankEntry(value: unknown, command: string, index: number): AnointRankEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    delta: expectNumber(obj, "delta", command),
    name: expectString(obj, "name", command),
    node_id: expectNumber(obj, "node_id", command),
    recipe: parseStringArray(obj, "recipe", command),
    relative_delta: expectNullableNumber(obj, "relative_delta", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

function parseAnointRankResult(value: unknown, command: string): AnointRankResult {
  const obj = expectRecord(value, command, "response");
  return {
    baseline_value: expectNumber(obj, "baseline_value", command),
    current_anoint: expectNullableString(obj, "current_anoint", command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseAnointRankEntry(entry, command, idx),
    ),
    stat: parsePowerStat(obj, command),
    used_recipe_filter: expectBoolean(obj, "used_recipe_filter", command),
  };
}

function parseTreeUrl(value: unknown, command: string): string {
  if (typeof value !== "string") {
    throw invalidResponse(command, "expected a tree URL string");
  }
  return value;
}

export { parseAnointRankResult, parseNodePowerResult, parseTreeUrl };
