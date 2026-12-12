// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { AllocationCounts, WeaponSetCounts } from "../../types";
import type { Labyrinth, PlayerProgress } from "../../types/tree";
import {
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  invalidResponse,
} from "../primitives";
import type { JsonObject } from "../primitives";

const NO_BUDGET = 0;

/** A count that older payloads leave out. */
function optionalCount(obj: JsonObject, key: string, command: string): number | undefined {
  if (obj[key] === undefined) {
    return undefined;
  }
  return expectNumber(obj, key, command);
}

function parseWeaponSetCounts(value: unknown, command: string): WeaponSetCounts | undefined {
  if (value === undefined || value === null) {
    return undefined;
  }
  const obj = expectRecord(value, command, "weapon_sets");
  return {
    max: expectNumber(obj, "max", command),
    set1: expectNumber(obj, "set1", command),
    set2: expectNumber(obj, "set2", command),
  };
}

const LABYRINTHS: ReadonlySet<string> = new Set<Labyrinth>([
  "Cruel Lab",
  "Merciless Lab",
  "Normal Lab",
  "Uber Lab",
]);

function isLabyrinth(value: string): value is Labyrinth {
  return LABYRINTHS.has(value);
}

function parseLabyrinth(obj: JsonObject, command: string): Labyrinth | null {
  const value = expectNullableString(obj, "labyrinth", command);
  if (value === null || isLabyrinth(value)) {
    return value;
  }
  throw invalidResponse(command, `unknown labyrinth '${value}'`);
}

function parsePlayerProgress(value: unknown, command: string): PlayerProgress {
  const obj = expectRecord(value, command, "progress");
  return {
    act: expectNullableNumber(obj, "act", command),
    extra_points: expectNumber(obj, "extra_points", command),
    labyrinth: parseLabyrinth(obj, command),
    quest_points: expectNullableNumber(obj, "quest_points", command),
    required_level: expectNumber(obj, "required_level", command),
  };
}

/** Validates `allocation_counts`. Older payloads without budgets get none. */
function parseAllocationCounts(value: unknown, command: string): AllocationCounts {
  const obj = expectRecord(value, command, "allocation_counts");
  const points = expectNumber(obj, "points", command);
  const weaponSets = parseWeaponSetCounts(obj["weapon_sets"], command);
  return {
    ascendancy: expectNumber(obj, "ascendancy", command),
    budget_points: optionalCount(obj, "budget_points", command) ?? points,
    gold_per_point: expectNumber(obj, "gold_per_point", command),
    max_ascendancy: optionalCount(obj, "max_ascendancy", command) ?? NO_BUDGET,
    max_points: optionalCount(obj, "max_points", command) ?? NO_BUDGET,
    points,
    progress: parsePlayerProgress(obj["progress"], command),
    total: expectNumber(obj, "total", command),
    ...(weaponSets !== undefined && { weapon_sets: weaponSets }),
  };
}

export { parseAllocationCounts };
