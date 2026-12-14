// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  AppStatus,
  BuildImportSummary,
  BuildSummary,
  BuildView,
  ExportedBuild,
  GameInfo,
  ItemSetSummary,
  NamedSetSummary,
  RestoreError,
  TreeSpecSummary,
} from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  parseBooleanMap,
  parseGameValue,
  parseNumberArray,
  parseNumberMap,
  parseStatMap,
  parseStringArray,
  parseStringMap,
} from "./primitives";
import { parseBuildGemOptions, parseSkillChoices, parseSkillGroupView } from "./gems/groups";
import { parseConfigConditionSources, parseConfigView, parsePartyView } from "./config";
import { parseFullDpsSkillRows, parseNonFiniteStats } from "./calcs/breakdown";
import { parseSavedViewState, parseTreeChoices, parseTreeFields } from "./tree";
import { parseAllocationCounts } from "./tree/allocation-counts";
import { parseEquipment } from "./items";
import { parseLoadouts } from "./compare/loadouts";
import { parseSidebarView } from "./calcs/sidebar";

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
    dir: expectNullableString(obj, "dir", command),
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
    app_version: expectString(obj, "app_version", command),
    last_build_error: expectNullableString(obj, "last_build_error", command),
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

function parseTreeSpecSummaries(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly TreeSpecSummary[] {
  return expectArray(obj, "tree_specs", command).map((entry, idx) => {
    const spec = expectRecord(entry, command, `tree_specs[${idx}]`);
    return {
      id: expectNumber(spec, "id", command),
      older_version: expectNullableString(spec, "older_version", command),
      title: expectString(spec, "title", command),
    };
  });
}

function parseItemSetSummaries(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): readonly ItemSetSummary[] {
  return expectArray(obj, key, command).map((entry, idx) => {
    const set = expectRecord(entry, command, `${key}[${idx}]`);
    return {
      id: expectNumber(set, "id", command),
      slots: parseStringArray(set, "slots", command),
      title: expectString(set, "title", command),
    };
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
    beast_companions: parseStringArray(obj, "beast_companions", command),
    build_planner: {
      generated_item_text: expectBoolean(
        expectRecord(obj["build_planner"], command, "build_planner"),
        "generated_item_text",
        command,
      ),
    },
    can_redo: expectBoolean(obj, "can_redo", command),
    can_undo: expectBoolean(obj, "can_undo", command),
    class_name: expectNullableString(obj, "class_name", command),
    config: expectArray(obj, "config", command).map((entry, idx) =>
      parseConfigView(entry, command, idx),
    ),
    config_condition_sources: parseConfigConditionSources(obj["config_condition_sources"], command),
    config_placeholders: expectArray(obj, "config_placeholders", command).map((entry, idx) =>
      parseConfigView(entry, command, idx),
    ),
    config_sets: parseSetSummaries(obj, "config_sets", command),
    equipment_slots: parseStringArray(obj, "equipment_slots", command),
    evaluated: expectBoolean(obj, "evaluated", command),
    export_party: expectBoolean(obj, "export_party", command),
    flags: parseBooleanMap(obj, "flags", command),
    full_dps_skills: parseFullDpsSkillRows(obj, command),
    game: parseGameValue(obj["game"], command, "game"),
    gem_options: parseBuildGemOptions(obj, command),
    is_dirty: expectBoolean(obj, "is_dirty", command),
    item_sets: parseItemSetSummaries(obj, "item_sets", command),
    level: expectNumber(obj, "level", command),
    loadouts: parseLoadouts(obj, command),
    main_socket_group: expectNumber(obj, "main_socket_group", command),
    mastery_effects: parseNumberMap(obj, "mastery_effects", command),
    non_finite_stats: parseNonFiniteStats(obj, command),
    notes: expectString(obj, "notes", command),
    pantheon_major: expectNullableString(obj, "pantheon_major", command),
    pantheon_minor: expectNullableString(obj, "pantheon_minor", command),
    party: parsePartyView(obj["party"], command),
    sidebar: parseSidebarView(obj["sidebar"], command),
    skill_choices: parseSkillChoices(obj, command),
    skill_sets: parseSetSummaries(obj, "skill_sets", command),
    skills: expectArray(obj, "skills", command).map((entry, idx) =>
      parseSkillGroupView(entry, command, idx),
    ),
    spectres: parseStringArray(obj, "spectres", command),
    stats: parseStatMap(obj, "stats", command),
    strings: parseStringMap(obj, "strings", command),
    supported_breakdown_stats: parseStringArray(obj, "supported_breakdown_stats", command),
    tree_specs: parseTreeSpecSummaries(obj, command),
    tree_version: expectNullableString(obj, "tree_version", command),
    view_state: parseSavedViewState(obj["view_state"], command),
    visible_config_options: parseStringArray(obj, "visible_config_options", command),
    warnings: parseStringArray(obj, "warnings", command),
    weapon_set: expectNumber(obj, "weapon_set", command),
    weapon_set_count: expectNumber(obj, "weapon_set_count", command),
    ...parseEquipment(obj, command),
    ...parseTreeChoices(obj, command),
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
export { parseOptionalPath } from "./primitives";
export {
  parseCalcsInspectView,
  parseCellBreakdown,
  parseOptionalStatBreakdown,
} from "./calcs/breakdown";
export {
  parseConfigPreview,
  parseConfigSections,
  parseModBrowserEntries,
  parseModLineSupport,
} from "./config";
export {
  parseItemDiffPreview,
  parseNodeDiffPreview,
  parseOptionalTreeGraphView,
  parseStatDeltas,
  parseViewStateChanged,
} from "./tree";
export { parseTreeSpecRows, parseTreeSpecTooltip } from "./tree/specs";
