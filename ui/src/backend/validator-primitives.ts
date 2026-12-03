// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type { Game, StatMap } from "./types";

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

export {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseBooleanMap,
  parseGameValue,
  parseNumberArray,
  parseNumberMap,
  parseStatMap,
  parseStringArray,
  parseStringMap,
};
