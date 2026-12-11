// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  AltVariantControl,
  ItemCraftState,
  ItemRankStat,
  TaggedModLine,
  UniqueRankEntry,
  UniqueRankingResult,
  VariantOption,
} from "../../types";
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
} from "../primitives";

const ITEM_RANK_STATS: ReadonlySet<string> = new Set<ItemRankStat>([
  "combined_dps",
  "ehp",
  "es",
  "full_dps",
  "life",
]);

function isItemRankStat(value: unknown): value is ItemRankStat {
  return typeof value === "string" && ITEM_RANK_STATS.has(value);
}

/** Validates a named item variant option (`{ id, label }`). */
function parseVariantOption(value: unknown, command: string, field: string): VariantOption {
  const obj = expectRecord(value, command, field);
  return {
    id: expectNumber(obj, "id", command),
    label: expectString(obj, "label", command),
  };
}

/** Validates one alternate or base variant selector. */
function parseAltVariantControl(value: unknown, command: string, field: string): AltVariantControl {
  const obj = expectRecord(value, command, field);
  return {
    options: expectArray(obj, "options", command).map((entry, idx) =>
      parseVariantOption(entry, command, `${field}.options[${idx}]`),
    ),
    selected: expectNullableNumber(obj, "selected", command),
    slot: expectNumber(obj, "slot", command),
  };
}

function parseTaggedModLine(value: unknown, command: string, field: string): TaggedModLine {
  const obj = expectRecord(value, command, field);
  return {
    tag: expectString(obj, "tag", command),
    text: expectString(obj, "text", command),
  };
}

/** Validates `ItemCraftState` attached to `ItemView` and `BuildItemView`. */
function parseItemCraftState(value: unknown, command: string, field: string): ItemCraftState {
  const obj = expectRecord(value, command, field);
  return {
    anoint: expectNullableString(obj, "anoint", command),
    base_lines: parseStringArray(obj, "base_lines", command),
    base_name: expectString(obj, "base_name", command),
    can_anoint: expectBoolean(obj, "can_anoint", command),
    can_catalyst: expectBoolean(obj, "can_catalyst", command),
    can_influence: expectBoolean(obj, "can_influence", command),
    can_socket: expectBoolean(obj, "can_socket", command),
    catalyst: expectNullableString(obj, "catalyst", command),
    catalyst_quality: expectNullableNumber(obj, "catalyst_quality", command),
    corrupted: expectBoolean(obj, "corrupted", command),
    influences: parseStringArray(obj, "influences", command),
    mirrored: expectBoolean(obj, "mirrored", command),
    mods: expectArray(obj, "mods", command).map((entry, idx) =>
      parseTaggedModLine(entry, command, `${field}.mods[${idx}]`),
    ),
    name: expectString(obj, "name", command),
    quality: expectNullableNumber(obj, "quality", command),
    rarity: expectString(obj, "rarity", command),
    sockets: expectString(obj, "sockets", command),
    synthesised: expectBoolean(obj, "synthesised", command),
    twice_corrupted: expectBoolean(obj, "twice_corrupted", command),
  };
}

function parseUniqueRankEntry(value: unknown, command: string, index: number): UniqueRankEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    base_lines: parseStringArray(obj, "base_lines", command),
    base_name: expectString(obj, "base_name", command),
    delta: expectNumber(obj, "delta", command),
    item_type: expectString(obj, "item_type", command),
    name: expectString(obj, "name", command),
    raw: expectString(obj, "raw", command),
    relative_delta: expectNumber(obj, "relative_delta", command),
  };
}

/** Validates the response of `rank_uniques_for_slot`. */
function parseUniqueRankingResult(value: unknown, command: string): UniqueRankingResult {
  const obj = expectRecord(value, command, "response");
  const { stat } = obj;
  if (!isItemRankStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be an item rank stat");
  }
  return {
    baseline_value: expectNumber(obj, "baseline_value", command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseUniqueRankEntry(entry, command, idx),
    ),
    slot: expectString(obj, "slot", command),
    stat,
    total_candidates: expectNumber(obj, "total_candidates", command),
    truncated: expectBoolean(obj, "truncated", command),
  };
}

export {
  parseAltVariantControl,
  parseItemCraftState,
  parseUniqueRankingResult,
  parseVariantOption,
};
