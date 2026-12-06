// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  MasteryEffectView,
  TreeArcView,
  TreeClassBackgroundView,
  TreeGraphView,
  TreeGroupBackgroundView,
  TreeNodeKind,
  TreeNodeView,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";

type JsonObject = Readonly<Record<string, unknown>>;

const EDGE_TUPLE_LEN = 2;
const EDGE_FROM_INDEX = 0;
const EDGE_TO_INDEX = 1;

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

function parseMasteryEffectView(value: unknown, command: string, field: string): MasteryEffectView {
  const obj = expectRecord(value, command, field);
  return {
    id: expectNumber(obj, "id", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

function parseOptionalStringArray(
  obj: JsonObject,
  key: string,
  command: string,
): readonly string[] | undefined {
  if (obj[key] === undefined) {
    return undefined;
  }
  return parseStringArray(obj, key, command);
}

function parseOptionalString(obj: JsonObject, key: string, command: string): string | undefined {
  const val = obj[key];
  if (val === undefined || val === null) {
    return undefined;
  }
  if (typeof val !== "string") {
    throw invalidResponse(command, `expected '${key}' to be a string`);
  }
  return val;
}

function parseOptionalBoolean(obj: JsonObject, key: string, command: string): boolean | undefined {
  const val = obj[key];
  if (val === undefined || val === null) {
    return undefined;
  }
  if (typeof val !== "boolean") {
    throw invalidResponse(command, `expected '${key}' to be a boolean`);
  }
  return val;
}

function parseTreeNodeView(value: unknown, command: string, index: number): TreeNodeView {
  const obj = expectRecord(value, command, `nodes[${index}]`);
  const recipe = parseOptionalStringArray(obj, "recipe", command);
  const icon = parseOptionalString(obj, "icon", command);
  const inactiveIcon = parseOptionalString(obj, "inactive_icon", command);
  const activeIcon = parseOptionalString(obj, "active_icon", command);
  const activeEffectImage = parseOptionalString(obj, "active_effect_image", command);
  const isExpansionSocket = parseOptionalBoolean(obj, "is_expansion_socket", command);
  return {
    ...(activeEffectImage !== undefined && { active_effect_image: activeEffectImage }),
    ...(activeIcon !== undefined && { active_icon: activeIcon }),
    ascendancy: expectBoolean(obj, "ascendancy", command),
    ascendancy_name: expectNullableString(obj, "ascendancy_name", command),
    ...(icon !== undefined && { icon }),
    id: expectNumber(obj, "id", command),
    ...(inactiveIcon !== undefined && { inactive_icon: inactiveIcon }),
    ...(isExpansionSocket !== undefined && { is_expansion_socket: isExpansionSocket }),
    kind: parseTreeNodeKind(obj["kind"], command, index),
    mastery_effects: expectArray(obj, "mastery_effects", command).map((effect, effectIdx) =>
      parseMasteryEffectView(effect, command, `nodes[${index}].mastery_effects[${effectIdx}]`),
    ),
    name: expectString(obj, "name", command),
    ...(recipe !== undefined && { recipe }),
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

function parseTreeArc(value: unknown, command: string, index: number): TreeArcView {
  const obj = expectRecord(value, command, `arcs[${index}]`);
  return {
    from: expectNumber(obj, "from", command),
    radius: expectNumber(obj, "radius", command),
    to: expectNumber(obj, "to", command),
    x: expectNumber(obj, "x", command),
    y: expectNumber(obj, "y", command),
  };
}

function parseArcs(obj: JsonObject, command: string): readonly TreeArcView[] {
  if (obj["arcs"] === undefined) {
    return [];
  }
  return expectArray(obj, "arcs", command).map((arc, idx) => parseTreeArc(arc, command, idx));
}

function parseGroupBackground(
  entry: unknown,
  command: string,
  idx: number,
): TreeGroupBackgroundView {
  const bg = expectRecord(entry, command, `group_backgrounds[${idx}]`);
  return {
    image: expectString(bg, "image", command),
    is_half_image: expectBoolean(bg, "is_half_image", command),
    x: expectNumber(bg, "x", command),
    y: expectNumber(bg, "y", command),
  };
}

function parseGroupBackgrounds(
  obj: JsonObject,
  command: string,
): readonly TreeGroupBackgroundView[] | undefined {
  if (obj["group_backgrounds"] === undefined) {
    return undefined;
  }
  return expectArray(obj, "group_backgrounds", command).map((entry, idx) =>
    parseGroupBackground(entry, command, idx),
  );
}

function parseClassBackground(
  entry: unknown,
  command: string,
  idx: number,
): TreeClassBackgroundView {
  const bg = expectRecord(entry, command, `class_backgrounds[${idx}]`);
  const ascendancyName = parseOptionalString(bg, "ascendancy_name", command);
  return {
    ...(ascendancyName !== undefined && { ascendancy_name: ascendancyName }),
    class_name: expectString(bg, "class_name", command),
    height: expectNumber(bg, "height", command),
    image: expectString(bg, "image", command),
    width: expectNumber(bg, "width", command),
    x: expectNumber(bg, "x", command),
    y: expectNumber(bg, "y", command),
  };
}

function parseClassBackgrounds(
  obj: JsonObject,
  command: string,
): readonly TreeClassBackgroundView[] | undefined {
  if (obj["class_backgrounds"] === undefined) {
    return undefined;
  }
  return expectArray(obj, "class_backgrounds", command).map((entry, idx) =>
    parseClassBackground(entry, command, idx),
  );
}

function parseOptionalTreeGraphView(value: unknown, command: string): TreeGraphView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  const groupBackgrounds = parseGroupBackgrounds(obj, command);
  const classBackgrounds = parseClassBackgrounds(obj, command);
  return {
    // An older backend sends no arcs. Its edges draw as straight lines.
    arcs: parseArcs(obj, command),
    ...(classBackgrounds !== undefined && { class_backgrounds: classBackgrounds }),
    edges: expectArray(obj, "edges", command).map((edge, idx) => parseEdge(edge, command, idx)),
    ...(groupBackgrounds !== undefined && { group_backgrounds: groupBackgrounds }),
    nodes: expectArray(obj, "nodes", command).map((node, idx) =>
      parseTreeNodeView(node, command, idx),
    ),
    version: expectString(obj, "version", command),
  };
}

export { parseEdge, parseOptionalTreeGraphView, parseTreeNodeView };
