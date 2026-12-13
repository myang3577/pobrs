// Rust serializes optional fields as null.
/* oxlint-disable unicorn/no-null, eslint/no-magic-numbers, eslint/no-ternary */

import type {
  TimelessFinderCatalog,
  TimelessModFilter,
  TimelessSeedSearchResult,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectCount,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";
import type { TimelessNodeOption } from "../../types/timeless";

const LAST_JEWEL_TYPE = 11;
const MAX_U32 = 4_294_967_295;

type Field = Readonly<Record<string, unknown>>;

function readRecords(obj: Field, key: string, command: string): readonly Field[] {
  return expectArray(obj, key, command).map((value, index) =>
    expectRecord(value, command, `${key}[${index}]`),
  );
}

function readNullable(obj: Field, key: string, command: string): string | null {
  return obj[key] === null ? null : expectString(obj, key, command);
}

// The count bounds depend on the corresponding Rust type.
// oxlint-disable-next-line eslint/max-params
function readCount(
  obj: Field,
  key: string,
  command: string,
  max = Number.MAX_SAFE_INTEGER,
  min = 0,
): number {
  const count = expectCount(obj, key, command);
  if (count < min || count > max) {
    throw invalidResponse(command, `expected '${key}' to be between ${min} and ${max}`);
  }
  return count;
}

/** A list of passives with their names. */
function readNodes(obj: Field, key: string, command: string): readonly TimelessNodeOption[] {
  return readRecords(obj, key, command).map((node) => ({
    name: expectString(node, "name", command),
    node_id: readCount(node, "node_id", command, MAX_U32),
  }));
}

function readScore(obj: Field, key: string, command: string): number {
  const value = expectNumber(obj, key, command);
  if (value < 0) {
    throw invalidResponse(command, `expected '${key}' to be non-negative`);
  }
  return value;
}

function parseTimelessFinderCatalog(value: unknown, command: string): TimelessFinderCatalog {
  const obj = expectRecord(value, command, "catalog");
  return {
    ascendancy_notables: readNodes(obj, "ascendancy_notables", command),
    jewel_types: readRecords(obj, "jewel_types", command).map((jewel) => ({
      conquerors: readRecords(jewel, "conquerors", command).map((conqueror) => ({
        keystone: readNullable(conqueror, "keystone", command),
        lut_available: expectBoolean(conqueror, "lut_available", command),
        name: expectString(conqueror, "name", command),
        variant_text: expectString(conqueror, "variant_text", command),
      })),
      id: readCount(jewel, "id", command, LAST_JEWEL_TYPE, 1),
      item_name: expectString(jewel, "item_name", command),
      name: expectString(jewel, "name", command),
      seed_max: readCount(jewel, "seed_max", command, MAX_U32),
      seed_min: readCount(jewel, "seed_min", command, MAX_U32),
      seed_step: readCount(jewel, "seed_step", command, MAX_U32, 1),
    })),
    searchable_mods: readRecords(obj, "searchable_mods", command).map((mod) => ({
      id: expectString(mod, "id", command),
      is_replacement: expectBoolean(mod, "is_replacement", command),
      name: expectString(mod, "name", command),
      stat_lines: parseStringArray(mod, "stat_lines", command),
    })),
    sockets: readRecords(obj, "sockets", command).map((socket) => ({
      allocated: expectBoolean(socket, "allocated", command),
      allocated_notables: readNodes(socket, "allocated_notables", command),
      allocated_notables_in_radius: readCount(socket, "allocated_notables_in_radius", command),
      current_jewel: readNullable(socket, "current_jewel", command),
      label: expectString(socket, "label", command),
      node_id: readCount(socket, "node_id", command, MAX_U32),
      notables_in_radius: readCount(socket, "notables_in_radius", command),
    })),
  };
}

function parseTimelessSeedSearchResult(value: unknown, command: string): TimelessSeedSearchResult {
  const obj = expectRecord(value, command, "search result");
  return {
    jewel_type: readCount(obj, "jewel_type", command, LAST_JEWEL_TYPE, 1),
    results: readRecords(obj, "results", command).map((result) => ({
      matched_count: readCount(result, "matched_count", command),
      matches: readRecords(result, "matches", command).map((match) => ({
        allocated: expectBoolean(match, "allocated", command),
        is_replacement: expectBoolean(match, "is_replacement", command),
        mod_id: expectString(match, "mod_id", command),
        mod_name: expectString(match, "mod_name", command),
        node_id: readCount(match, "node_id", command, MAX_U32),
        original_name: expectString(match, "original_name", command),
        stat_lines: parseStringArray(match, "stat_lines", command),
        // A fallback weight can be negative.
        weight: expectNumber(match, "weight", command),
      })),
      seed: readCount(result, "seed", command, MAX_U32),
      total_score: readScore(result, "total_score", command),
    })),
    seeds_scanned: readCount(obj, "seeds_scanned", command),
    socket_node_id: readCount(obj, "socket_node_id", command, MAX_U32),
    total_matches: readCount(obj, "total_matches", command),
  };
}

/** Generated fallback weights: a finite weight for each Legion passive. */
function parseTimelessFallbackWeights(
  value: unknown,
  command: string,
): readonly TimelessModFilter[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of fallback weights");
  }
  return value.map((entry: unknown, index) => {
    const filter = expectRecord(entry, command, `weights[${index}]`);
    return {
      min_weight: expectNumber(filter, "min_weight", command),
      mod_id: expectString(filter, "mod_id", command),
      second_weight: expectNumber(filter, "second_weight", command),
      weight: expectNumber(filter, "weight", command),
    };
  });
}

export { parseTimelessFallbackWeights, parseTimelessFinderCatalog, parseTimelessSeedSearchResult };
