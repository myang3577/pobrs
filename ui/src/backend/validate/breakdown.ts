// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { BreakdownEntry, BreakdownModType, StatBreakdown } from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
} from "./primitives";

const BREAKDOWN_MOD_TYPES: ReadonlySet<unknown> = new Set([
  "BASE",
  "FLAG",
  "INC",
  "LIST",
  "MAX",
  "MIN",
  "MORE",
  "OVERRIDE",
]);

function isBreakdownModType(value: unknown): value is BreakdownModType {
  return BREAKDOWN_MOD_TYPES.has(value);
}

function parseBreakdownEntry(value: unknown, command: string, index: number): BreakdownEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  const modType = obj["mod_type"];
  if (!isBreakdownModType(modType)) {
    throw invalidResponse(command, `expected 'entries[${index}].mod_type' to be a valid mod type`);
  }
  return {
    mod_name: expectString(obj, "mod_name", command),
    mod_type: modType,
    primary: expectBoolean(obj, "primary", command),
    source: expectString(obj, "source", command),
    value: expectNumber(obj, "value", command),
  };
}

/** Validates an optional `StatBreakdown` returned by `get_stat_breakdown`. */
function parseOptionalStatBreakdown(value: unknown, command: string): StatBreakdown | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return {
    base_total: expectNumber(obj, "base_total", command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseBreakdownEntry(entry, command, idx),
    ),
    final_value: expectNumber(obj, "final_value", command),
    inc_total: expectNumber(obj, "inc_total", command),
    more_mult: expectNumber(obj, "more_mult", command),
    override_value: expectNullableNumber(obj, "override_value", command),
    post_scaling_total: expectNumber(obj, "post_scaling_total", command),
    stat_key: expectString(obj, "stat_key", command),
  };
}

export { parseOptionalStatBreakdown };
