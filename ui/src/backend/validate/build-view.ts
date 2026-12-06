// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable eslint/max-lines, unicorn/no-null */

import type {
  AllocationCounts,
  AppStatus,
  BuildImportSummary,
  BuildSummary,
  BuildView,
  ConfigKind,
  ConfigView,
  ExportedBuild,
  GameInfo,
  GemView,
  ItemView,
  NamedSetSummary,
  RestoreError,
  SkillGroupView,
} from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableBoolean,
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
} from "./primitives";
import { parseFullDpsSkillRows, parseNonFiniteStats } from "./breakdown";
import { parseItemCraftState } from "./item-craft";
import { parseTreeFields } from "./tree";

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

function parseRestoreError(value: unknown, command: string, index: number): RestoreError {
  const obj = expectRecord(value, command, `restore_errors[${index}]`);
  return {
    dir: expectString(obj, "dir", command),
    game: parseGameValue(obj["game"], command, `restore_errors[${index}].game`),
    message: expectString(obj, "message", command),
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
    restore_errors: expectArray(obj, "restore_errors", command).map((entry, index) =>
      parseRestoreError(entry, command, index),
    ),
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

function parseOptionalNullableString(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): string | null | undefined {
  if (obj[key] === undefined) {
    return undefined;
  }
  return expectNullableString(obj, key, command);
}

function parseGemView(value: unknown, command: string, index: number): GemView {
  const obj = expectRecord(value, command, `gem[${index}]`);
  const skillId = parseOptionalNullableString(obj, "skill_id", command);
  return {
    count: expectNumber(obj, "count", command),
    enabled: expectBoolean(obj, "enabled", command),
    is_support: expectBoolean(obj, "is_support", command),
    level: expectNullableNumber(obj, "level", command),
    name_spec: expectString(obj, "name_spec", command),
    part_count: expectNumber(obj, "part_count", command),
    quality: expectNullableNumber(obj, "quality", command),
    ...(skillId !== undefined && { skill_id: skillId }),
    skill_mine_count: expectNullableNumber(obj, "skill_mine_count", command),
    skill_part: expectNullableNumber(obj, "skill_part", command),
    skill_stage_count: expectNullableNumber(obj, "skill_stage_count", command),
  };
}

const MIN_PART_COUNT = 0;

function parseActiveSkillPartCounts(
  obj: Readonly<Record<string, unknown>>,
  activeCount: number,
  command: string,
): readonly number[] {
  const counts = expectArray(obj, "active_skill_part_counts", command).map((entry, idx) => {
    if (typeof entry !== "number" || !Number.isSafeInteger(entry) || entry < MIN_PART_COUNT) {
      throw invalidResponse(
        command,
        `expected 'active_skill_part_counts[${idx}]' to be a non-negative integer`,
      );
    }
    return entry;
  });
  if (counts.length !== activeCount) {
    throw invalidResponse(
      command,
      `expected 'active_skill_part_counts' length (${counts.length}) to match 'active_skills' length (${activeCount})`,
    );
  }
  return counts;
}

function parseSkillGroupView(value: unknown, command: string, index: number): SkillGroupView {
  const obj = expectRecord(value, command, `skills[${index}]`);
  const gems = expectArray(obj, "gems", command).map((gem, gemIndex) =>
    parseGemView(gem, command, gemIndex),
  );
  const activeSkills = parseStringArray(obj, "active_skills", command);
  const activeSkillPartCounts = parseActiveSkillPartCounts(obj, activeSkills.length, command);
  return {
    active_skill_gems: parseNumberArray(obj, "active_skill_gems", command),
    active_skill_part_counts: activeSkillPartCounts,
    active_skills: activeSkills,
    enabled: expectBoolean(obj, "enabled", command),
    gems,
    group_count: expectNullableNumber(obj, "group_count", command),
    imbued_support: expectNullableString(obj, "imbued_support", command),
    include_in_full_dps: expectBoolean(obj, "include_in_full_dps", command),
    is_persistent_buff: expectBoolean(obj, "is_persistent_buff", command),
    label: expectNullableString(obj, "label", command),
    main_active_skill: expectNumber(obj, "main_active_skill", command),
    slot: expectNullableString(obj, "slot", command),
    source: expectNullableString(obj, "source", command),
    spirit_reservation_active: expectNullableBoolean(obj, "spirit_reservation_active", command),
    spirit_reserved_flat: expectNullableNumber(obj, "spirit_reserved_flat", command),
    spirit_reserved_percent: expectNullableNumber(obj, "spirit_reserved_percent", command),
  };
}

function parseItemView(value: unknown, command: string, index: number): ItemView {
  const obj = expectRecord(value, command, `items[${index}]`);
  return {
    active: expectBoolean(obj, "active", command),
    craft_state: parseItemCraftState(obj["craft_state"], command, `items[${index}].craft_state`),
    id: expectNumber(obj, "id", command),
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
    active_build_name: expectNullableString(obj, "active_build_name", command),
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
    full_dps_skills: parseFullDpsSkillRows(obj, command),
    game: parseGameValue(obj["game"], command, "game"),
    is_dirty: expectBoolean(obj, "is_dirty", command),
    item_sets: parseSetSummaries(obj, "item_sets", command),
    items: expectArray(obj, "items", command).map((entry, idx) =>
      parseItemView(entry, command, idx),
    ),
    level: expectNumber(obj, "level", command),
    main_socket_group: expectNumber(obj, "main_socket_group", command),
    mastery_effects: parseNumberMap(obj, "mastery_effects", command),
    non_finite_stats: parseNonFiniteStats(obj, command),
    notes: expectString(obj, "notes", command),
    pantheon_major: expectNullableString(obj, "pantheon_major", command),
    pantheon_minor: expectNullableString(obj, "pantheon_minor", command),
    skill_sets: parseSetSummaries(obj, "skill_sets", command),
    skills: expectArray(obj, "skills", command).map((entry, idx) =>
      parseSkillGroupView(entry, command, idx),
    ),
    stats: parseStatMap(obj, "stats", command),
    strings: parseStringMap(obj, "strings", command),
    supported_breakdown_stats: parseStringArray(obj, "supported_breakdown_stats", command),
    tree_specs: parseSetSummaries(obj, "tree_specs", command),
    tree_version: expectNullableString(obj, "tree_version", command),
    use_second_weapon_set: expectBoolean(obj, "use_second_weapon_set", command),
    warnings: parseStringArray(obj, "warnings", command),
    ...parseTreeFields(obj, command),
  };
}

function parseOptionalBuildView(value: unknown, command: string): BuildView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  return parseBuildView(value, command);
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
  parseBuildImportSummary,
  parseBuildView,
  parseExportedBuild,
  parseOptionalBuildView,
};
export { parseOptionalPath, parseSavedBuildNames } from "./primitives";
export { parseCalcsInspectView, parseOptionalStatBreakdown } from "./breakdown";
export { parseItemDiffPreview, parseNodeDiffPreview, parseOptionalTreeGraphView } from "./tree";
