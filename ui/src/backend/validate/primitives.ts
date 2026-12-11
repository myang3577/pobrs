// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

// Zero is the lowest count.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  BaseItemOption,
  Game,
  GemColor,
  GemOption,
  StatMap,
  UniqueItemOption,
} from "../types";
import type { GemListing } from "../types/gems";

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

/** A whole number that is zero or more, such as an index, a node ID, a level, or a quality. */
function expectCount(obj: JsonObject, key: string, command: string): number {
  const value = expectNumber(obj, key, command);
  if (!Number.isInteger(value) || value < 0) {
    throw invalidResponse(command, `expected '${key}' to be a non-negative integer`);
  }
  return value;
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

function expectNullableBoolean(obj: JsonObject, key: string, command: string): boolean | null {
  const val = obj[key];
  if (val === null || val === undefined) {
    return null;
  }
  if (typeof val !== "boolean") {
    throw invalidResponse(command, `expected '${key}' to be a boolean or null`);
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
    base_type_id: expectNullableString(obj, "base_type_id", command),
    default_slot: expectNullableString(obj, "default_slot", command),
    item_type: expectString(obj, "item_type", command),
    label: expectString(obj, "label", command),
    lines: parseStringArray(obj, "lines", command),
    name: expectString(obj, "name", command),
    req_level: expectNumber(obj, "req_level", command),
    sub_type: expectNullableString(obj, "sub_type", command),
  }));
}

function parseUniqueItemOptions(value: unknown, command: string): readonly UniqueItemOption[] {
  return expectRecords(value, command, "unique item").map((obj) => ({
    base_lines: parseStringArray(obj, "base_lines", command),
    base_name: expectString(obj, "base_name", command),
    default_slot: expectNullableString(obj, "default_slot", command),
    item_type: expectString(obj, "item_type", command),
    name: expectString(obj, "name", command),
    raw: expectString(obj, "raw", command),
  }));
}

const GEM_COLORS: readonly GemColor[] = ["dex", "int", "none", "str"];

function parseGemColor(obj: JsonObject, command: string): GemColor {
  const color = GEM_COLORS.find((candidate) => candidate === obj["color"]);
  if (color === undefined) {
    throw invalidResponse(command, "expected 'color' to be str, dex, int, or none");
  }
  return color;
}

const GEM_LISTINGS: readonly GemListing[] = ["imbued", "legacy", "listed"];

function parseGemListing(obj: JsonObject, command: string): GemListing {
  const listing = GEM_LISTINGS.find((candidate) => candidate === obj["listing"]);
  if (listing === undefined) {
    throw invalidResponse(command, "expected 'listing' to be imbued, legacy, or listed");
  }
  return listing;
}

function parseGemOptions(value: unknown, command: string): readonly GemOption[] {
  return expectRecords(value, command, "gem").map((obj) => ({
    can_imbue: expectBoolean(obj, "can_imbue", command),
    color: parseGemColor(obj, command),
    default_level: expectNumber(obj, "default_level", command),
    gem_id: expectString(obj, "gem_id", command),
    is_support: expectBoolean(obj, "is_support", command),
    listing: parseGemListing(obj, command),
    name: expectString(obj, "name", command),
    skill_id: expectString(obj, "skill_id", command),
    tags: parseStringArray(obj, "tags", command),
  }));
}

/** Validates an optional file/directory path returned by a native dialog plugin command. */
function parseOptionalPath(value: unknown, command: string): string | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  if (typeof value !== "string") {
    throw invalidResponse(command, "expected a path string or null");
  }
  return value;
}

export {
  expectArray,
  expectBoolean,
  expectCount,
  expectNullableBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectRecords,
  expectString,
  invalidResponse,
  parseBaseItemOptions,
  parseBooleanMap,
  parseGameValue,
  parseGemColor,
  parseGemListing,
  parseGemOptions,
  parseNumberArray,
  parseNumberMap,
  parseOptionalPath,
  parseStatMap,
  parseStringArray,
  parseStringMap,
  parseUniqueItemOptions,
};
export type { JsonObject };
