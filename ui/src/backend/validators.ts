// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  AllocationCounts,
  AppStatus,
  BaseItemOption,
  BuildImportSummary,
  BuildSummary,
  BuildView,
  ConfigKind,
  ConfigView,
  ExportedBuild,
  GameInfo,
  GemColor,
  GemOption,
  GemView,
  ItemView,
  NamedSetSummary,
  SkillGroupView,
  UniqueItemOption,
} from "./types";
import {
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
} from "./validator-primitives";
import { parseJewelItems, parseJewelSockets } from "./tree-validators";

function parseGameInfo(value: unknown, command: string, field: string): GameInfo {
  const obj = expectRecord(value, command, field);
  return {
    game: parseGameValue(obj["game"], command, `${field}.game`),
    target_tree_version: expectString(obj, "target_tree_version", command),
    upstream_repo: expectString(obj, "upstream_repo", command),
  };
}

function parseBuildSummary(value: unknown, command: string): BuildSummary | null {
  if (value === null || value === undefined) {
    return null;
  }
  const obj = expectRecord(value, command, "active_build");
  return {
    ascend_class_name: expectNullableString(obj, "ascend_class_name", command),
    class_name: expectNullableString(obj, "class_name", command),
    game: parseGameValue(obj["game"], command, "active_build.game"),
    level: expectNumber(obj, "level", command),
    target_version: expectNullableString(obj, "target_version", command),
  };
}

function parseAppStatus(value: unknown, command: string): AppStatus {
  const obj = expectRecord(value, command, "response");
  const loadedGames = expectArray(obj, "loaded_games", command).map((entry, index) =>
    parseGameValue(entry, command, `loaded_games[${index}]`),
  );
  return {
    active_build: parseBuildSummary(obj["active_build"], command),
    active_game: parseGameValue(obj["active_game"], command, "active_game"),
    loaded_games: loadedGames,
    poe1: parseGameInfo(obj["poe1"], command, "poe1"),
    poe1_data_dir: expectNullableString(obj, "poe1_data_dir", command),
    poe2: parseGameInfo(obj["poe2"], command, "poe2"),
    poe2_data_dir: expectNullableString(obj, "poe2_data_dir", command),
  };
}

function parseBuildImportSummary(value: unknown, command: string): BuildImportSummary {
  const obj = expectRecord(value, command, "response");
  return {
    ascend_class_name: expectNullableString(obj, "ascend_class_name", command),
    class_name: expectNullableString(obj, "class_name", command),
    evaluated: expectBoolean(obj, "evaluated", command),
    game: parseGameValue(obj["game"], command, "game"),
    level: expectNumber(obj, "level", command),
    stats: parseStatMap(obj, "stats", command),
    warnings: parseStringArray(obj, "warnings", command),
  };
}

function parseGemView(value: unknown, command: string, index: number): GemView {
  const obj = expectRecord(value, command, `gem[${index}]`);
  return {
    count: expectNumber(obj, "count", command),
    enabled: expectBoolean(obj, "enabled", command),
    level: expectNullableNumber(obj, "level", command),
    name_spec: expectString(obj, "name_spec", command),
    quality: expectNullableNumber(obj, "quality", command),
  };
}

function parseSkillGroupView(value: unknown, command: string, index: number): SkillGroupView {
  const obj = expectRecord(value, command, `skills[${index}]`);
  const gems = expectArray(obj, "gems", command).map((gem, gemIndex) =>
    parseGemView(gem, command, gemIndex),
  );
  return {
    enabled: expectBoolean(obj, "enabled", command),
    gems,
    include_in_full_dps: expectBoolean(obj, "include_in_full_dps", command),
    label: expectNullableString(obj, "label", command),
    slot: expectNullableString(obj, "slot", command),
  };
}

function parseItemView(value: unknown, command: string, index: number): ItemView {
  const obj = expectRecord(value, command, `items[${index}]`);
  return {
    active: expectBoolean(obj, "active", command),
    raw: expectString(obj, "raw", command),
    slot: expectString(obj, "slot", command),
    title: expectString(obj, "title", command),
  };
}

function parseConfigKind(value: unknown, command: string): ConfigKind {
  if (value === "bool" || value === "number" || value === "text") {
    return value;
  }
  throw invalidResponse(command, "expected config 'kind' to be 'bool', 'number', or 'text'");
}

function parseConfigView(value: unknown, command: string, index: number): ConfigView {
  const obj = expectRecord(value, command, `config[${index}]`);
  return {
    kind: parseConfigKind(obj["kind"], command),
    name: expectString(obj, "name", command),
    value: expectString(obj, "value", command),
  };
}

function parseAllocationCounts(value: unknown, command: string): AllocationCounts {
  const obj = expectRecord(value, command, "allocation_counts");
  return {
    ascendancy: expectNumber(obj, "ascendancy", command),
    points: expectNumber(obj, "points", command),
    total: expectNumber(obj, "total", command),
  };
}

function parseSetSummaries(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): readonly NamedSetSummary[] {
  return expectArray(obj, key, command).map((entry, idx) => {
    const set = expectRecord(entry, command, `${key}[${idx}]`);
    return { id: expectNumber(set, "id", command), title: expectString(set, "title", command) };
  });
}

function parseBuildView(value: unknown, command: string): BuildView {
  const obj = expectRecord(value, command, "response");
  return {
    active_config_set: expectNumber(obj, "active_config_set", command),
    active_item_set: expectNumber(obj, "active_item_set", command),
    active_skill_set: expectNumber(obj, "active_skill_set", command),
    active_spec: expectNumber(obj, "active_spec", command),
    allocated_nodes: parseNumberArray(obj, "allocated_nodes", command),
    allocation_counts: parseAllocationCounts(obj["allocation_counts"], command),
    ascend_class_name: expectNullableString(obj, "ascend_class_name", command),
    bandit: expectNullableString(obj, "bandit", command),
    can_redo: expectBoolean(obj, "can_redo", command),
    can_undo: expectBoolean(obj, "can_undo", command),
    class_name: expectNullableString(obj, "class_name", command),
    config: expectArray(obj, "config", command).map((entry, idx) =>
      parseConfigView(entry, command, idx),
    ),
    config_sets: parseSetSummaries(obj, "config_sets", command),
    evaluated: expectBoolean(obj, "evaluated", command),
    flags: parseBooleanMap(obj, "flags", command),
    game: parseGameValue(obj["game"], command, "game"),
    item_sets: parseSetSummaries(obj, "item_sets", command),
    items: expectArray(obj, "items", command).map((entry, idx) =>
      parseItemView(entry, command, idx),
    ),
    jewel_items: parseJewelItems(obj, command),
    jewel_sockets: parseJewelSockets(obj, command),
    level: expectNumber(obj, "level", command),
    main_socket_group: expectNumber(obj, "main_socket_group", command),
    mastery_effects: parseNumberMap(obj, "mastery_effects", command),
    notes: expectString(obj, "notes", command),
    pantheon_major: expectNullableString(obj, "pantheon_major", command),
    pantheon_minor: expectNullableString(obj, "pantheon_minor", command),
    skill_sets: parseSetSummaries(obj, "skill_sets", command),
    skills: expectArray(obj, "skills", command).map((entry, idx) =>
      parseSkillGroupView(entry, command, idx),
    ),
    stats: parseStatMap(obj, "stats", command),
    strings: parseStringMap(obj, "strings", command),
    tree_specs: parseSetSummaries(obj, "tree_specs", command),
    tree_version: expectNullableString(obj, "tree_version", command),
    use_second_weapon_set: expectBoolean(obj, "use_second_weapon_set", command),
    warnings: parseStringArray(obj, "warnings", command),
  };
}

function parseOptionalBuildView(value: unknown, command: string): BuildView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  return parseBuildView(value, command);
}

/** The names that a saved builds command returns. */
function parseSavedBuildNames(value: unknown, command: string): readonly string[] {
  if (
    !Array.isArray(value) ||
    !value.every((entry): entry is string => typeof entry === "string")
  ) {
    throw invalidResponse(command, "expected an array of build names");
  }
  return value;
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

function parseExportedBuild(value: unknown, command: string): ExportedBuild {
  const obj = expectRecord(value, command, "response");
  return {
    share_code: expectString(obj, "share_code", command),
    xml: expectString(obj, "xml", command),
  };
}

export {
  parseAppStatus,
  parseBaseItemOptions,
  parseBuildImportSummary,
  parseBuildView,
  parseExportedBuild,
  parseGemOptions,
  parseOptionalBuildView,
  parseSavedBuildNames,
  parseUniqueItemOptions,
};
export { parseNodeDiffPreview, parseOptionalTreeGraphView } from "./tree-validators";
