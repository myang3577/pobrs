// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  BaseItemOption,
  BreakdownEntry,
  BreakdownModType,
  Game,
  GemColor,
  GemOption,
  StatBreakdown,
  StatMap,
  UniqueItemOption,
} from "./types";

type JsonObject = Readonly<Record<string, unknown>>;

function invalidResponse(command: string, detail: string): Error {
  return new Error(`Invalid IPC response for ${command}: ${detail}`);
}

function isRecord(value: unknown): value is JsonObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function expectRecord(value: unknown, command: string, field: string): JsonObject {
  if (!isRecord(value)) {
    throw invalidResponse(command, `expected ${field} to be an object`);
  }
  return value;
}

function expectString(obj: JsonObject, key: string, command: string): string {
  const val = obj[key];
  if (typeof val !== "string") {
    throw invalidResponse(command, `expected '${key}' to be a string`);
  }
  return val;
}

function expectNullableString(obj: JsonObject, key: string, command: string): string | null {
  const val = obj[key];
  if (val === null || val === undefined) {
    return null;
  }
  if (typeof val !== "string") {
    throw invalidResponse(command, `expected '${key}' to be a string or null`);
  }
  return val;
}

function expectNumber(obj: JsonObject, key: string, command: string): number {
  const val = obj[key];
  if (typeof val !== "number" || !Number.isFinite(val)) {
    throw invalidResponse(command, `expected '${key}' to be a finite number`);
  }
  return val;
}

function expectNullableNumber(obj: JsonObject, key: string, command: string): number | null {
  const val = obj[key];
  if (val === null || val === undefined) {
    return null;
  }
  if (typeof val !== "number" || !Number.isFinite(val)) {
    throw invalidResponse(command, `expected '${key}' to be a finite number or null`);
  }
  return val;
}

function expectBoolean(obj: JsonObject, key: string, command: string): boolean {
  const val = obj[key];
  if (typeof val !== "boolean") {
    throw invalidResponse(command, `expected '${key}' to be a boolean`);
  }
  return val;
}

function expectArray(obj: JsonObject, key: string, command: string): readonly unknown[] {
  const val = obj[key];
  if (!Array.isArray(val)) {
    throw invalidResponse(command, `expected '${key}' to be an array`);
  }
  return val;
}

function parseGameValue(value: unknown, command: string, field: string): Game {
  if (value === "poe1" || value === "poe2") {
    return value;
  }
  throw invalidResponse(command, `expected '${field}' to be 'poe1' or 'poe2'`);
}

function parseStringArray(obj: JsonObject, key: string, command: string): readonly string[] {
  return expectArray(obj, key, command).map((entry, index) => {
    if (typeof entry !== "string") {
      throw invalidResponse(command, `expected '${key}[${index}]' to be a string`);
    }
    return entry;
  });
}

function parseNumberArray(obj: JsonObject, key: string, command: string): readonly number[] {
  return expectArray(obj, key, command).map((entry, index) => {
    if (typeof entry !== "number" || !Number.isFinite(entry)) {
      throw invalidResponse(command, `expected '${key}[${index}]' to be a number`);
    }
    return entry;
  });
}

function parseStatMap(obj: JsonObject, key: string, command: string): StatMap {
  const record = expectRecord(obj[key], command, `'${key}'`);
  const result: Record<string, number | null> = {};
  for (const [stat, val] of Object.entries(record)) {
    if (val !== null && (typeof val !== "number" || !Number.isFinite(val))) {
      throw invalidResponse(command, `expected '${key}.${stat}' to be a finite number or null`);
    }
    result[stat] = val;
  }
  return result;
}

function parseBooleanMap(
  obj: JsonObject,
  key: string,
  command: string,
): Readonly<Record<string, boolean>> {
  const record = expectRecord(obj[key], command, `'${key}'`);
  const result: Record<string, boolean> = {};
  for (const [flag, val] of Object.entries(record)) {
    if (typeof val !== "boolean") {
      throw invalidResponse(command, `expected '${key}.${flag}' to be a boolean`);
    }
    result[flag] = val;
  }
  return result;
}

function parseStringMap(
  obj: JsonObject,
  key: string,
  command: string,
): Readonly<Record<string, string>> {
  const record = expectRecord(obj[key], command, `'${key}'`);
  const result: Record<string, string> = {};
  for (const [entryKey, val] of Object.entries(record)) {
    if (typeof val !== "string") {
      throw invalidResponse(command, `expected '${key}.${entryKey}' to be a string`);
    }
    result[entryKey] = val;
  }
  return result;
}

function parseNumberMap(
  obj: JsonObject,
  key: string,
  command: string,
): Readonly<Record<string, number>> {
  const record = expectRecord(obj[key], command, `'${key}'`);
  const result: Record<string, number> = {};
  for (const [entryKey, val] of Object.entries(record)) {
    if (typeof val !== "number" || !Number.isFinite(val)) {
      throw invalidResponse(command, `expected '${key}.${entryKey}' to be a finite number`);
    }
    result[entryKey] = val;
  }
  return result;
}

/** The entries of an array payload as records. `noun` is the singular name of an entry. */
function expectRecords(
  value: unknown,
  command: string,
  noun: string,
): readonly Readonly<Record<string, unknown>>[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, `expected an array of ${noun}s`);
  }
  return value.map((entry: unknown) => expectRecord(entry, command, noun));
}

function parseBaseItemOptions(value: unknown, command: string): readonly BaseItemOption[] {
  return expectRecords(value, command, "base item").map((obj) => ({
    default_slot: expectNullableString(obj, "default_slot", command),
    item_type: expectString(obj, "item_type", command),
    name: expectString(obj, "name", command),
    req_level: expectNumber(obj, "req_level", command),
    sub_type: expectNullableString(obj, "sub_type", command),
  }));
}

function parseUniqueItemOptions(value: unknown, command: string): readonly UniqueItemOption[] {
  return expectRecords(value, command, "unique item").map((obj) => ({
    base_name: expectString(obj, "base_name", command),
    default_slot: expectNullableString(obj, "default_slot", command),
    item_type: expectString(obj, "item_type", command),
    name: expectString(obj, "name", command),
    raw: expectString(obj, "raw", command),
  }));
}

const GEM_COLORS: readonly GemColor[] = ["dex", "int", "none", "str"];

function parseGemOptions(value: unknown, command: string): readonly GemOption[] {
  return expectRecords(value, command, "gem").map((obj) => {
    const color = GEM_COLORS.find((candidate) => candidate === obj["color"]);
    if (color === undefined) {
      throw invalidResponse(command, "expected 'color' to be str, dex, int, or none");
    }
    return {
      color,
      default_level: expectNumber(obj, "default_level", command),
      gem_id: expectString(obj, "gem_id", command),
      is_support: expectBoolean(obj, "is_support", command),
      name: expectString(obj, "name", command),
      skill_id: expectString(obj, "skill_id", command),
      tags: parseStringArray(obj, "tags", command),
    };
  });
}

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

export {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseBaseItemOptions,
  parseBooleanMap,
  parseGameValue,
  parseGemOptions,
  parseNumberArray,
  parseNumberMap,
  parseOptionalStatBreakdown,
  parseStatMap,
  parseStringArray,
  parseStringMap,
  parseUniqueItemOptions,
};
