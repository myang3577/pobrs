// Validators of the item lists and of the item ranking.

import type { BaseItemOption, RareItemOption, UniqueItemOption } from "../../types";
import {
  expectNullableString,
  expectNumber,
  expectRecords,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";

/** Validates the response of `list_rares`. */
function parseRareItems(value: unknown, command: string): readonly RareItemOption[] {
  return expectRecords(value, command, "rare item").map((obj) => ({
    base_name: expectString(obj, "base_name", command),
    default_slot: expectNullableString(obj, "default_slot", command),
    item_type: expectString(obj, "item_type", command),
    name: expectString(obj, "name", command),
    raw: expectString(obj, "raw", command),
  }));
}

/** Validates the response of `rank_items`. */
function parseRanking(value: unknown, command: string): readonly (number | null)[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array");
  }
  return value.map((entry: unknown) => {
    if (entry !== null && typeof entry !== "number") {
      throw invalidResponse(command, "expected numbers");
    }
    return entry;
  });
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
    league: expectNullableString(obj, "league", command),
    name: expectString(obj, "name", command),
    raw: expectString(obj, "raw", command),
    req_dex: expectNumber(obj, "req_dex", command),
    req_int: expectNumber(obj, "req_int", command),
    req_level: expectNumber(obj, "req_level", command),
    req_str: expectNumber(obj, "req_str", command),
    source: expectNullableString(obj, "source", command),
  }));
}

export { parseBaseItemOptions, parseRanking, parseRareItems, parseUniqueItemOptions };
export { parseRuneOptions } from "../items";
