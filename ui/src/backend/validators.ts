// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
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
  NodeDiffPreview,
  SkillGroupView,
  StatDelta,
  TreeGraphView,
  TreeNodeKind,
  TreeNodeView,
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
  parseStatMap,
  parseStringArray,
  parseStringMap,
} from "./validator-primitives";

const EDGE_TUPLE_LEN = 2;
const EDGE_FROM_INDEX = 0;
const EDGE_TO_INDEX = 1;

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
    poe2: parseGameInfo(obj["poe2"], command, "poe2"),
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

function parseBuildView(value: unknown, command: string): BuildView {
  const obj = expectRecord(value, command, "response");
  return {
    allocated_nodes: parseNumberArray(obj, "allocated_nodes", command),
    ascend_class_name: expectNullableString(obj, "ascend_class_name", command),
    bandit: expectNullableString(obj, "bandit", command),
    can_redo: expectBoolean(obj, "can_redo", command),
    can_undo: expectBoolean(obj, "can_undo", command),
    class_name: expectNullableString(obj, "class_name", command),
    config: expectArray(obj, "config", command).map((entry, idx) =>
      parseConfigView(entry, command, idx),
    ),
    evaluated: expectBoolean(obj, "evaluated", command),
    flags: parseBooleanMap(obj, "flags", command),
    game: parseGameValue(obj["game"], command, "game"),
    items: expectArray(obj, "items", command).map((entry, idx) =>
      parseItemView(entry, command, idx),
    ),
    level: expectNumber(obj, "level", command),
    main_socket_group: expectNumber(obj, "main_socket_group", command),
    notes: expectString(obj, "notes", command),
    skills: expectArray(obj, "skills", command).map((entry, idx) =>
      parseSkillGroupView(entry, command, idx),
    ),
    stats: parseStatMap(obj, "stats", command),
    strings: parseStringMap(obj, "strings", command),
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

function parseTreeNodeKind(value: unknown, command: string, index: number): TreeNodeKind {
  if (
    value === "normal" ||
    value === "notable" ||
    value === "keystone" ||
    value === "mastery" ||
    value === "socket" ||
    value === "start"
  ) {
    return value;
  }
  throw invalidResponse(command, `expected 'nodes[${index}].kind' to be a valid node kind`);
}

function parseTreeNodeView(value: unknown, command: string, index: number): TreeNodeView {
  const obj = expectRecord(value, command, `nodes[${index}]`);
  return {
    ascendancy: expectBoolean(obj, "ascendancy", command),
    id: expectNumber(obj, "id", command),
    kind: parseTreeNodeKind(obj["kind"], command, index),
    name: expectString(obj, "name", command),
    stats: parseStringArray(obj, "stats", command),
    x: expectNumber(obj, "x", command),
    y: expectNumber(obj, "y", command),
  };
}

function parseEdge(value: unknown, command: string, index: number): readonly [number, number] {
  if (!Array.isArray(value) || value.length !== EDGE_TUPLE_LEN) {
    throw invalidResponse(command, `expected 'edges[${index}]' to be a 2-element tuple`);
  }
  const from: unknown = value[EDGE_FROM_INDEX];
  const to: unknown = value[EDGE_TO_INDEX];
  if (
    typeof from !== "number" ||
    !Number.isFinite(from) ||
    typeof to !== "number" ||
    !Number.isFinite(to)
  ) {
    throw invalidResponse(command, `expected 'edges[${index}]' elements to be finite numbers`);
  }
  return [from, to];
}

function parseOptionalTreeGraphView(value: unknown, command: string): TreeGraphView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return {
    edges: expectArray(obj, "edges", command).map((edge, idx) => parseEdge(edge, command, idx)),
    nodes: expectArray(obj, "nodes", command).map((node, idx) =>
      parseTreeNodeView(node, command, idx),
    ),
    version: expectString(obj, "version", command),
  };
}

function parseExportedBuild(value: unknown, command: string): ExportedBuild {
  const obj = expectRecord(value, command, "response");
  return {
    share_code: expectString(obj, "share_code", command),
    xml: expectString(obj, "xml", command),
  };
}

function parseStatDelta(value: unknown, command: string, index: number): StatDelta {
  const obj = expectRecord(value, command, `deltas[${index}]`);
  return {
    after: expectNumber(obj, "after", command),
    before: expectNumber(obj, "before", command),
    delta: expectNumber(obj, "delta", command),
    stat: expectString(obj, "stat", command),
  };
}

function parseNodeDiffPreview(value: unknown, command: string): NodeDiffPreview {
  const obj = expectRecord(value, command, "response");
  return {
    allocated: expectBoolean(obj, "allocated", command),
    deltas: expectArray(obj, "deltas", command).map((entry, idx) =>
      parseStatDelta(entry, command, idx),
    ),
    node_id: expectNumber(obj, "node_id", command),
  };
}

export {
  parseAppStatus,
  parseBuildImportSummary,
  parseBuildView,
  parseExportedBuild,
  parseNodeDiffPreview,
  parseOptionalBuildView,
  parseOptionalTreeGraphView,
  parseSavedBuildNames,
};
