// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  AscendancyView,
  TattooView,
  TreeArcView,
  TreeClassBackgroundView,
  TreeGraphView,
  TreeGroupBackgroundView,
  TreeImageNodeView,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberArray,
  parseStringArray,
} from "../primitives";
import { parseAttributeOptions } from "./node-choices";
import { parseTreeNodeView } from "./node";

type JsonObject = Readonly<Record<string, unknown>>;

const EDGE_TUPLE_LEN = 2;
const EDGE_FROM_INDEX = 0;
const EDGE_TO_INDEX = 1;
const MIN_RADIUS = 0;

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

function parseImageNode(entry: unknown, command: string, idx: number): TreeImageNodeView {
  const obj = expectRecord(entry, command, `image_nodes[${idx}]`);
  return {
    image: expectString(obj, "image", command),
    ...(obj["unlock_nodes"] !== undefined && {
      unlock_nodes: parseNumberArray(obj, "unlock_nodes", command),
    }),
    x: expectNumber(obj, "x", command),
    y: expectNumber(obj, "y", command),
  };
}

function parseImageNodes(obj: JsonObject, command: string): Pick<TreeGraphView, "image_nodes"> {
  if (obj["image_nodes"] === undefined) {
    return {};
  }
  return {
    image_nodes: expectArray(obj, "image_nodes", command).map((entry, idx) =>
      parseImageNode(entry, command, idx),
    ),
  };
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

/** The choices that the tree offers: ascendancies, tattoos, and attribute options. */
function parseTreeChoiceLists(
  obj: JsonObject,
  command: string,
): Pick<TreeGraphView, "ascendancies" | "attribute_options" | "tattoo_groups"> {
  const lists = { ...parseTattooGroups(obj, command), ...parseAttributeOptions(obj, command) };
  if (obj["ascendancies"] === undefined) {
    return lists;
  }
  return {
    ...lists,
    ascendancies: expectArray(obj, "ascendancies", command).map((entry) =>
      parseAscendancy(entry, command),
    ),
  };
}

function parseFixedJewelRadii(
  obj: JsonObject,
  command: string,
): Pick<TreeGraphView, "fixed_jewel_radii"> {
  if (obj["fixed_jewel_radii"] === undefined) {
    return {};
  }
  const map = expectRecord(obj["fixed_jewel_radii"], command, "'fixed_jewel_radii'");
  const parsed: Record<string, number> = {};
  for (const [label, radius] of Object.entries(map)) {
    if (typeof radius !== "number" || !Number.isFinite(radius) || radius <= MIN_RADIUS) {
      throw invalidResponse(
        command,
        `expected 'fixed_jewel_radii.${label}' to be a positive finite number`,
      );
    }
    parsed[label] = radius;
  }
  return { fixed_jewel_radii: parsed };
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
    ...parseImageNodes(obj, command),
    nodes: expectArray(obj, "nodes", command).map((node, idx) =>
      parseTreeNodeView(node, command, idx),
    ),
    version: expectString(obj, "version", command),
    ...parseTreeChoiceLists(obj, command),
    ...parseFixedJewelRadii(obj, command),
  };
}

export { parseEdge, parseOptionalTreeGraphView };
