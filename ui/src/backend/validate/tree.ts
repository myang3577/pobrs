// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  BuildItemView,
  BuildView,
  ClusterGraphView,
  CustomModBlockView,
  ItemDiffPreview,
  JewelItemView,
  MasteryEffectView,
  NodeDiffPreview,
  StatDelta,
  TreeArcView,
  TreeGraphView,
  TreeJewelSocketView,
  TreeNodeKind,
  TreeNodeView,
} from "../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberArray,
  parseStringArray,
} from "./primitives";
import { parseItemControlsMeta } from "./items";
import { parseItemCraftState } from "./item-craft";
import { parseTreeAnnotations } from "./tree-annotations";

type JsonObject = Readonly<Record<string, unknown>>;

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
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): readonly string[] | undefined {
  if (obj[key] === undefined) {
    return undefined;
  }
  return parseStringArray(obj, key, command);
}

function parseTreeNodeView(value: unknown, command: string, index: number): TreeNodeView {
  const obj = expectRecord(value, command, `nodes[${index}]`);
  const recipe = parseOptionalStringArray(obj, "recipe", command);
  return {
    ascendancy: expectBoolean(obj, "ascendancy", command),
    ascendancy_name: expectNullableString(obj, "ascendancy_name", command),
    id: expectNumber(obj, "id", command),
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

const PAIR_LEN = 2;
const PAIR_FIRST = 0;
const PAIR_SECOND = 1;

function parseNumberPair(
  value: unknown,
  command: string,
  field: string,
): readonly [number, number] {
  if (!Array.isArray(value) || value.length !== PAIR_LEN) {
    throw invalidResponse(command, `expected '${field}' to be a 2-element tuple`);
  }
  const first: unknown = value[PAIR_FIRST];
  const second: unknown = value[PAIR_SECOND];
  if (
    typeof first !== "number" ||
    !Number.isFinite(first) ||
    typeof second !== "number" ||
    !Number.isFinite(second)
  ) {
    throw invalidResponse(command, `expected '${field}' elements to be finite numbers`);
  }
  return [first, second];
}

function parseEdge(value: unknown, command: string, index: number): readonly [number, number] {
  return parseNumberPair(value, command, `edges[${index}]`);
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

function parseOptionalTreeGraphView(value: unknown, command: string): TreeGraphView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return {
    // An older backend sends no arcs. Its edges draw as straight lines.
    arcs: parseArcs(obj, command),
    edges: expectArray(obj, "edges", command).map((edge, idx) => parseEdge(edge, command, idx)),
    nodes: expectArray(obj, "nodes", command).map((node, idx) =>
      parseTreeNodeView(node, command, idx),
    ),
    version: expectString(obj, "version", command),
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
    removed_nodes: parseNumberArray(obj, "removed_nodes", command),
  };
}

function parseItemDiffPreview(value: unknown, command: string): ItemDiffPreview {
  const obj = expectRecord(value, command, "response");
  return {
    deltas: expectArray(obj, "deltas", command).map((entry, idx) =>
      parseStatDelta(entry, command, idx),
    ),
    slot: expectString(obj, "slot", command),
  };
}

function parseJewelSockets(response: JsonObject, command: string): readonly TreeJewelSocketView[] {
  return expectArray(response, "jewel_sockets", command).map((entry, index) => {
    const obj = expectRecord(entry, command, `jewel_sockets[${index}]`);
    return {
      item_id: expectNullableNumber(obj, "item_id", command),
      item_title: expectNullableString(obj, "item_title", command),
      node_id: expectNumber(obj, "node_id", command),
      node_name: expectString(obj, "node_name", command),
    };
  });
}

function parseJewelItems(response: JsonObject, command: string): readonly JewelItemView[] {
  return expectArray(response, "jewel_items", command).map((entry, index) => {
    const obj = expectRecord(entry, command, `jewel_items[${index}]`);
    return {
      id: expectNumber(obj, "id", command),
      raw: expectString(obj, "raw", command),
      title: expectString(obj, "title", command),
    };
  });
}

/** A number array that older backends omit. An absent array is empty. */
function parseOptionalNumberArray(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): readonly number[] {
  if (obj[key] === undefined) {
    return [];
  }
  return parseNumberArray(obj, key, command);
}

function parseAllItems(response: JsonObject, command: string): readonly BuildItemView[] {
  return expectArray(response, "all_items", command).map((entry, index) => {
    const obj = expectRecord(entry, command, `all_items[${index}]`);
    return {
      compatible_slots: parseStringArray(obj, "compatible_slots", command),
      controls: parseItemControlsMeta(obj["controls"], command, `all_items[${index}].controls`),
      craft_state: parseItemCraftState(
        obj["craft_state"],
        command,
        `all_items[${index}].craft_state`,
      ),
      equipped_slot: expectNullableString(obj, "equipped_slot", command),
      id: expectNumber(obj, "id", command),
      is_jewel: expectBoolean(obj, "is_jewel", command),
      raw: expectString(obj, "raw", command),
      title: expectString(obj, "title", command),
      used_in_sets: parseNumberArray(obj, "used_in_sets", command),
    };
  });
}

function parseCustomModBlocks(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly CustomModBlockView[] {
  return expectArray(obj, "custom_mod_blocks", command).map((entry, index) => {
    const block = expectRecord(entry, command, `custom_mod_blocks[${index}]`);
    return {
      enabled: expectBoolean(block, "enabled", command),
      text: expectString(block, "text", command),
      title: expectString(block, "title", command),
    };
  });
}

function parseClusterGraph(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): ClusterGraphView {
  const graph = expectRecord(obj["cluster_graph"], command, "'cluster_graph'");
  return {
    edges: expectArray(graph, "edges", command).map((edge, idx) => parseEdge(edge, command, idx)),
    nodes: expectArray(graph, "nodes", command).map((node, idx) =>
      parseTreeNodeView(node, command, idx),
    ),
  };
}

/** The item pool, custom modifier blocks, jewel, and weapon set fields of a build view. */
function parseTreeFields(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): Pick<
  BuildView,
  | "all_items"
  | "cluster_graph"
  | "custom_mod_blocks"
  | "jewel_items"
  | "jewel_sockets"
  | "tree_annotations"
  | "weapon_set1_nodes"
  | "weapon_set2_nodes"
> {
  return {
    all_items: parseAllItems(obj, command),
    cluster_graph: parseClusterGraph(obj, command),
    custom_mod_blocks: parseCustomModBlocks(obj, command),
    jewel_items: parseJewelItems(obj, command),
    jewel_sockets: parseJewelSockets(obj, command),
    tree_annotations: parseTreeAnnotations(obj, command),
    weapon_set1_nodes: parseOptionalNumberArray(obj, "weapon_set1_nodes", command),
    weapon_set2_nodes: parseOptionalNumberArray(obj, "weapon_set2_nodes", command),
  };
}

export { parseItemDiffPreview, parseNodeDiffPreview, parseOptionalTreeGraphView, parseTreeFields };
