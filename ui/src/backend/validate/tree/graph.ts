// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  AscendancyView,
  MasteryEffectView,
  TattooView,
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
  if (obj[key] === undefined || obj[key] === null) {
    return undefined;
  }
  return parseStringArray(obj, key, command);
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

function parseNodeChoice(value: unknown, command: string): Pick<TreeNodeView, "choice"> {
  if (value === undefined) {
    return {};
  }
  const obj = expectRecord(value, command, "choice");
  if (obj["kind"] === "attribute") {
    return { choice: { kind: "attribute" } };
  }
  if (obj["kind"] === "tattoo") {
    return { choice: { group: expectNumber(obj, "group", command), kind: "tattoo" } };
  }
  throw invalidResponse(command, "expected 'choice' to be a node choice");
}

function parseNodeMetadata(obj: JsonObject, command: string): Partial<TreeNodeView> {
  const recipe = parseOptionalStringArray(obj, "recipe", command);
  const reminderText = parseOptionalStringArray(obj, "reminder_text", command);
  const flavourText = parseOptionalStringArray(obj, "flavour_text", command);
  const icon = expectNullableString(obj, "icon", command) ?? undefined;
  const inactiveIcon = expectNullableString(obj, "inactive_icon", command) ?? undefined;
  const activeIcon = expectNullableString(obj, "active_icon", command) ?? undefined;
  const activeEffectImage = expectNullableString(obj, "active_effect_image", command) ?? undefined;
  const isExpansionSocket = parseOptionalBoolean(obj, "is_expansion_socket", command);
  const unlockConstraint = parseOptionalBoolean(obj, "unlock_constraint", command);
  return {
    ...(activeEffectImage !== undefined && { active_effect_image: activeEffectImage }),
    ...(activeIcon !== undefined && { active_icon: activeIcon }),
    ...(flavourText !== undefined && { flavour_text: flavourText }),
    ...(icon !== undefined && { icon }),
    ...(inactiveIcon !== undefined && { inactive_icon: inactiveIcon }),
    ...(isExpansionSocket !== undefined && { is_expansion_socket: isExpansionSocket }),
    ...(recipe !== undefined && { recipe }),
    ...(reminderText !== undefined && { reminder_text: reminderText }),
    ...(unlockConstraint !== undefined && { unlock_constraint: unlockConstraint }),
  };
}

function parseTreeNodeView(value: unknown, command: string, index: number): TreeNodeView {
  const obj = expectRecord(value, command, `nodes[${index}]`);
  return {
    ...parseNodeMetadata(obj, command),
    ...parseNodeChoice(obj["choice"], command),
    ascendancy: expectBoolean(obj, "ascendancy", command),
    ascendancy_name: expectNullableString(obj, "ascendancy_name", command),
    id: expectNumber(obj, "id", command),
    kind: parseTreeNodeKind(obj["kind"], command, index),
    mastery_effects: expectArray(obj, "mastery_effects", command).map((effect, effectIdx) =>
      parseMasteryEffectView(effect, command, `nodes[${index}].mastery_effects[${effectIdx}]`),
    ),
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
  const ascendancyName = expectNullableString(bg, "ascendancy_name", command) ?? undefined;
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

function parseTattoo(value: unknown, command: string): TattooView {
  const obj = expectRecord(value, command, "tattoo");
  return {
    legacy: expectBoolean(obj, "legacy", command),
    name: expectString(obj, "name", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

function parseTattooGroups(obj: JsonObject, command: string): Pick<TreeGraphView, "tattoo_groups"> {
  if (obj["tattoo_groups"] === undefined) {
    return {};
  }
  return {
    tattoo_groups: expectArray(obj, "tattoo_groups", command).map((group) => {
      if (!Array.isArray(group)) {
        throw invalidResponse(command, "expected 'tattoo_groups' to be arrays");
      }
      return group.map((tattoo: unknown) => parseTattoo(tattoo, command));
    }),
  };
}

function parseAscendancy(value: unknown, command: string): AscendancyView {
  const obj = expectRecord(value, command, "ascendancy");
  const names = {
    name: expectString(obj, "name", command),
    node_name: expectString(obj, "node_name", command),
  };
  if (obj["kind"] === "class") {
    return { ...names, class_name: expectString(obj, "class_name", command), kind: "class" };
  }
  return {
    ...names,
    id: expectNumber(obj, "id", command),
    kind: "bloodline",
    legacy: expectBoolean(obj, "legacy", command),
  };
}

/** The choices that the tree offers: ascendancies and tattoos. */
function parseTreeChoiceLists(
  obj: JsonObject,
  command: string,
): Pick<TreeGraphView, "ascendancies" | "tattoo_groups"> {
  const tattoos = parseTattooGroups(obj, command);
  if (obj["ascendancies"] === undefined) {
    return tattoos;
  }
  return {
    ...tattoos,
    ascendancies: expectArray(obj, "ascendancies", command).map((entry) =>
      parseAscendancy(entry, command),
    ),
  };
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
    ...parseTreeChoiceLists(obj, command),
  };
}

export { parseEdge, parseOptionalTreeGraphView, parseTreeNodeView };
