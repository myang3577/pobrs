// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { AllocationCounts, WeaponSetCounts } from "../../types";
import { expectNumber, expectRecord } from "../primitives";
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

/** Validates `allocation_counts`. Older payloads without budgets get none. */
function parseAllocationCounts(value: unknown, command: string): AllocationCounts {
  const obj = expectRecord(value, command, "allocation_counts");
  const points = expectNumber(obj, "points", command);
  const weaponSets = parseWeaponSetCounts(obj["weapon_sets"], command);
  return {
    ascendancy: expectNumber(obj, "ascendancy", command),
    budget_points: optionalCount(obj, "budget_points", command) ?? points,
    max_ascendancy: optionalCount(obj, "max_ascendancy", command) ?? NO_BUDGET,
    max_points: optionalCount(obj, "max_points", command) ?? NO_BUDGET,
    points,
    total: expectNumber(obj, "total", command),
    ...(weaponSets !== undefined && { weapon_sets: weaponSets }),
  };
}

export { parseAllocationCounts };
