// Tauri IPC payloads use null for Option::None; integer bounds mirror Rust.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type {
  AffixGroupOption,
  AffixSource,
  AffixTierOption,
  AffixType,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelDef,
  ClusterJewelNotableOption,
  ClusterJewelSkillDef,
  ItemAffixPool,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";

const MAX_U8 = 255;
const MAX_U16 = 65_535;
const MAX_U32 = 4_294_967_295;

function expectBoundedInt(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  spec: { readonly command: string; readonly max: number },
): number {
  const val = obj[key];
  if (typeof val !== "number" || !Number.isSafeInteger(val) || val < 0 || val > spec.max) {
    throw invalidResponse(spec.command, `expected '${key}' to be an integer in 0..=${spec.max}`);
  }
  return val;
}

function expectNullableU16(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): number | null {
  const val = obj[key];
  if (val === null || val === undefined) {
    return null;
  }
  if (typeof val !== "number" || !Number.isSafeInteger(val) || val < 0 || val > MAX_U16) {
    throw invalidResponse(command, `expected '${key}' to be an integer in 0..=${MAX_U16} or null`);
  }
  return val;
}

function expectU8(obj: Readonly<Record<string, unknown>>, key: string, command: string): number {
  return expectBoundedInt(obj, key, { command, max: MAX_U8 });
}

function expectU16(obj: Readonly<Record<string, unknown>>, key: string, command: string): number {
  return expectBoundedInt(obj, key, { command, max: MAX_U16 });
}

function expectU32(obj: Readonly<Record<string, unknown>>, key: string, command: string): number {
  return expectBoundedInt(obj, key, { command, max: MAX_U32 });
}

function expectSafeCount(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): number {
  return expectBoundedInt(obj, key, { command, max: Number.MAX_SAFE_INTEGER });
}

const AFFIX_TYPES: ReadonlySet<string> = new Set<AffixType>([
  "corrupted",
  "eater",
  "enchant",
  "exarch",
  "implicit",
  "prefix",
  "scourge_downside",
  "scourge_upside",
  "suffix",
  "synthesis",
]);

const AFFIX_SOURCES: ReadonlySet<string> = new Set<AffixSource>([
  "abyss_jewel",
  "beastcraft",
  "charm",
  "cluster_jewel",
  "corrupted",
  "delve",
  "desecrated",
  "eldritch",
  "emotion",
  "enchantment",
  "essence",
  "explicit",
  "flask",
  "fossil",
  "glimpse_of_chaos",
  "graft",
  "incursion",
  "jewel",
  "master",
  "necropolis",
  "prosperos_coin",
  "rune_influenced",
  "scourge",
  "synthesis",
  "tincture",
  "veiled",
]);

function isAffixType(value: unknown): value is AffixType {
  return typeof value === "string" && AFFIX_TYPES.has(value);
}

function isAffixSource(value: unknown): value is AffixSource {
  return typeof value === "string" && AFFIX_SOURCES.has(value);
}

function expectAffixType(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): AffixType {
  const raw = obj[key];
  if (!isAffixType(raw)) {
    throw invalidResponse(command, `expected '${key}' to be an affix type`);
  }
  return raw;
}

function parseAffixSource(value: unknown, key: string, command: string): AffixSource {
  if (!isAffixSource(value)) {
    throw invalidResponse(command, `expected '${key}' to be an affix source`);
  }
  return value;
}

function parseAffixTier(value: unknown, command: string, field: string): AffixTierOption {
  const obj = expectRecord(value, command, field);
  return {
    affix_name: expectString(obj, "affix_name", command),
    id: expectString(obj, "id", command),
    level: expectU16(obj, "level", command),
    lines: parseStringArray(obj, "lines", command),
    weight: expectU32(obj, "weight", command),
  };
}

function parseAffixGroup(value: unknown, command: string, field: string): AffixGroupOption {
  const obj = expectRecord(value, command, field);
  return {
    affix_type: expectAffixType(obj, "affix_type", command),
    display_label: expectString(obj, "display_label", command),
    group: expectString(obj, "group", command),
    mod_tags: parseStringArray(obj, "mod_tags", command),
    source: parseAffixSource(obj["source"], "source", command),
    tiers: expectArray(obj, "tiers", command).map((entry, idx) =>
      parseAffixTier(entry, command, `${field}.tiers[${idx}]`),
    ),
  };
}

/** Validates the response of `available_item_affixes`. */
function parseItemAffixPool(value: unknown, command: string): ItemAffixPool {
  const obj = expectRecord(value, command, "response");
  return {
    active_groups: parseStringArray(obj, "active_groups", command),
    base_name: expectString(obj, "base_name", command),
    groups: expectArray(obj, "groups", command).map((entry, idx) =>
      parseAffixGroup(entry, command, `groups[${idx}]`),
    ),
    item_id: expectU32(obj, "item_id", command),
    item_level: expectNullableU16(obj, "item_level", command),
    max_prefixes: expectSafeCount(obj, "max_prefixes", command),
    max_suffixes: expectSafeCount(obj, "max_suffixes", command),
    prefix_count: expectSafeCount(obj, "prefix_count", command),
    sources: expectArray(obj, "sources", command).map((entry) =>
      parseAffixSource(entry, "sources", command),
    ),
    suffix_count: expectSafeCount(obj, "suffix_count", command),
    total_groups: expectSafeCount(obj, "total_groups", command),
    truncated: expectBoolean(obj, "truncated", command),
  };
}

function parseClusterSkill(value: unknown, command: string, field: string): ClusterJewelSkillDef {
  const obj = expectRecord(value, command, field);
  return {
    enchant: parseStringArray(obj, "enchant", command),
    id: expectString(obj, "id", command),
    name: expectString(obj, "name", command),
    stats: parseStringArray(obj, "stats", command),
    tag: expectString(obj, "tag", command),
  };
}

function parseClusterJewelDef(value: unknown, command: string, field: string): ClusterJewelDef {
  const obj = expectRecord(value, command, field);
  return {
    base_name: expectString(obj, "base_name", command),
    max_nodes: expectU8(obj, "max_nodes", command),
    max_notables: expectU8(obj, "max_notables", command),
    max_sockets: expectU8(obj, "max_sockets", command),
    min_nodes: expectU8(obj, "min_nodes", command),
    size: expectString(obj, "size", command),
    skills: expectArray(obj, "skills", command).map((entry, idx) =>
      parseClusterSkill(entry, command, `${field}.skills[${idx}]`),
    ),
  };
}

/** Validates the response of `cluster_jewel_catalog`. */
function parseClusterJewelCatalog(value: unknown, command: string): ClusterJewelCatalog {
  const obj = expectRecord(value, command, "response");
  return {
    jewels: expectArray(obj, "jewels", command).map((entry, idx) =>
      parseClusterJewelDef(entry, command, `jewels[${idx}]`),
    ),
  };
}

function parseClusterNotable(
  value: unknown,
  command: string,
  field: string,
): ClusterJewelNotableOption {
  const obj = expectRecord(value, command, field);
  return {
    affix_type: expectAffixType(obj, "affix_type", command),
    id: expectString(obj, "id", command),
    level: expectU16(obj, "level", command),
    mod_tags: parseStringArray(obj, "mod_tags", command),
    name: expectString(obj, "name", command),
    weight: expectU32(obj, "weight", command),
  };
}

/** Validates the response of `cluster_jewel_affixes`. */
function parseClusterJewelAffixPool(value: unknown, command: string): ClusterJewelAffixPool {
  const obj = expectRecord(value, command, "response");
  return {
    base_name: expectString(obj, "base_name", command),
    notables: expectArray(obj, "notables", command).map((entry, idx) =>
      parseClusterNotable(entry, command, `notables[${idx}]`),
    ),
    prefixes: expectArray(obj, "prefixes", command).map((entry, idx) =>
      parseAffixGroup(entry, command, `prefixes[${idx}]`),
    ),
    skill_id: expectString(obj, "skill_id", command),
    skill_name: expectString(obj, "skill_name", command),
    suffixes: expectArray(obj, "suffixes", command).map((entry, idx) =>
      parseAffixGroup(entry, command, `suffixes[${idx}]`),
    ),
  };
}

export { parseClusterJewelAffixPool, parseClusterJewelCatalog, parseItemAffixPool };
