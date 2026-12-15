// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  AffixType,
  CorruptModOption,
  CorruptRollRangeLine,
  CorruptSourceOptions,
  EnchantmentSkillGroup,
  EnchantmentSourceEntry,
  ImplicitGroupOption,
  ImplicitModOption,
  ImplicitSourceId,
  ImplicitSourceOptions,
  ItemCorruptOptions,
  ItemEnchantmentCatalog,
  ItemImplicitOptions,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";

const CORRUPT_AFFIX_TYPES: ReadonlyMap<string, AffixType> = new Map<string, AffixType>([
  ["corrupted", "corrupted"],
  ["scourge_downside", "scourge_downside"],
  ["scourge_upside", "scourge_upside"],
]);

const IMPLICIT_SOURCES: ReadonlyMap<string, ImplicitSourceId> = new Map<string, ImplicitSourceId>([
  ["custom", "custom"],
  ["eater", "eater"],
  ["exarch", "exarch"],
  ["vestigial", "vestigial"],
]);

function parseEnchantmentSource(value: unknown, command: string): EnchantmentSourceEntry {
  const obj = expectRecord(value, command, "sources");
  return {
    label: expectString(obj, "label", command),
    lines: parseStringArray(obj, "lines", command),
    source_id: expectString(obj, "source_id", command),
  };
}

function parseEnchantmentSkill(value: unknown, command: string): EnchantmentSkillGroup {
  const obj = expectRecord(value, command, "skills");
  return {
    skill: expectString(obj, "skill", command),
    sources: expectArray(obj, "sources", command).map((entry) =>
      parseEnchantmentSource(entry, command),
    ),
    used_in_build: expectBoolean(obj, "used_in_build", command),
  };
}

/** Validates `ItemEnchantmentCatalog` returned by `item_enchantments`. */
function parseItemEnchantments(value: unknown, command: string): ItemEnchantmentCatalog {
  const obj = expectRecord(value, command, "response");
  return {
    skills: expectArray(obj, "skills", command).map((entry) =>
      parseEnchantmentSkill(entry, command),
    ),
    sources: expectArray(obj, "sources", command).map((entry) =>
      parseEnchantmentSource(entry, command),
    ),
  };
}

function parseCorruptAffixType(obj: Readonly<Record<string, unknown>>, command: string): AffixType {
  const raw = expectString(obj, "affix_type", command);
  const parsed = CORRUPT_AFFIX_TYPES.get(raw);
  if (parsed === undefined) {
    throw invalidResponse(command, `unexpected corrupt affix_type '${raw}'`);
  }
  return parsed;
}

function parseCorruptMod(value: unknown, command: string): CorruptModOption {
  const obj = expectRecord(value, command, "mods");
  return {
    affix_type: parseCorruptAffixType(obj, command),
    group: expectString(obj, "group", command),
    id: expectString(obj, "id", command),
    label: expectString(obj, "label", command),
    level: expectNumber(obj, "level", command),
    lines: parseStringArray(obj, "lines", command),
  };
}

function parseCorruptSource(value: unknown, command: string): CorruptSourceOptions {
  const obj = expectRecord(value, command, "sources");
  return {
    downside_mods: expectArray(obj, "downside_mods", command).map((entry) =>
      parseCorruptMod(entry, command),
    ),
    implicits_locked: expectBoolean(obj, "implicits_locked", command),
    mods: expectArray(obj, "mods", command).map((entry) => parseCorruptMod(entry, command)),
    slot_count: expectNumber(obj, "slot_count", command),
    source: expectString(obj, "source", command),
  };
}

function parseRollRangeLine(value: unknown, command: string): CorruptRollRangeLine {
  const obj = expectRecord(value, command, "roll_ranges");
  return {
    current: expectNumber(obj, "current", command),
    explicit_index: expectNumber(obj, "explicit_index", command),
    labels: parseStringArray(obj, "labels", command),
  };
}

/** Validates `ItemCorruptOptions` returned by `item_corrupt_options`. */
function parseItemCorruptOptions(value: unknown, command: string): ItemCorruptOptions {
  const obj = expectRecord(value, command, "response");
  return {
    can_roll_ranges: expectBoolean(obj, "can_roll_ranges", command),
    default_source: expectString(obj, "default_source", command),
    roll_ranges: expectArray(obj, "roll_ranges", command).map((entry) =>
      parseRollRangeLine(entry, command),
    ),
    sources: expectArray(obj, "sources", command).map((entry) =>
      parseCorruptSource(entry, command),
    ),
  };
}

function parseImplicitMod(value: unknown, command: string): ImplicitModOption {
  const obj = expectRecord(value, command, "mods");
  const title = obj["unique_title"];
  if (title !== undefined && title !== null && typeof title !== "string") {
    throw invalidResponse(command, "expected 'unique_title' to be a string or null");
  }
  return {
    id: expectString(obj, "id", command),
    label: expectString(obj, "label", command),
    lines: parseStringArray(obj, "lines", command),
    unique_title: title ?? null,
  };
}

function parseImplicitGroup(value: unknown, command: string): ImplicitGroupOption {
  const obj = expectRecord(value, command, "groups");
  return {
    label: expectString(obj, "label", command),
    mods: expectArray(obj, "mods", command).map((entry) => parseImplicitMod(entry, command)),
  };
}

function parseImplicitSource(value: unknown, command: string): ImplicitSourceOptions {
  const obj = expectRecord(value, command, "sources");
  const rawId = expectString(obj, "id", command);
  const id = IMPLICIT_SOURCES.get(rawId);
  if (id === undefined) {
    throw invalidResponse(command, `unexpected implicit source '${rawId}'`);
  }
  return {
    groups: expectArray(obj, "groups", command).map((entry) => parseImplicitGroup(entry, command)),
    id,
    label: expectString(obj, "label", command),
  };
}

/** Validates `ItemImplicitOptions` returned by `item_implicit_options`. */
function parseItemImplicitOptions(value: unknown, command: string): ItemImplicitOptions {
  const obj = expectRecord(value, command, "response");
  return {
    sources: expectArray(obj, "sources", command).map((entry) =>
      parseImplicitSource(entry, command),
    ),
  };
}

export { parseItemCorruptOptions, parseItemEnchantments, parseItemImplicitOptions };
