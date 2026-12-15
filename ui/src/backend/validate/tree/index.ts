// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  BuildItemView,
  BuildView,
  ClusterGraphView,
  CustomModBlockView,
  EquippedSlot,
  ItemComparison,
  ItemDiffPreview,
  JewelItemView,
  NodeDiffPreview,
  StatDelta,
  TreeJewelSocketView,
  TreeVersions,
} from "../../types";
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
} from "../primitives";
import { expectStatNumber } from "../calcs/stat-number";
import { parseEdge } from "./graph";
import { parseItemControlsMeta } from "../items";
import { parseItemCraftState } from "../item-craft";
import { parseTreeAnnotations } from "./tree-annotations";
import { parseTreeNodeView } from "./node";

type JsonObject = Readonly<Record<string, unknown>>;

function parseStatDelta(value: unknown, command: string, index: number): StatDelta {
  const obj = expectRecord(value, command, `deltas[${index}]`);
  return {
    after: expectStatNumber(obj, "after", command),
    before: expectStatNumber(obj, "before", command),
    delta: expectStatNumber(obj, "delta", command),
    improved: expectBoolean(obj, "improved", command),
    line: expectString(obj, "line", command),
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

const ITEM_CHANGES: readonly ItemComparison["change"][] = [
  "activate",
  "deactivate",
  "equip",
  "remove",
];

function parseItemComparisons(value: unknown, command: string): readonly ItemComparison[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of comparisons");
  }
  return value.map((entry: unknown) => {
    const obj = expectRecord(entry, command, "comparison");
    const change = ITEM_CHANGES.find((name) => name === obj["change"]);
    if (change === undefined) {
      throw invalidResponse(command, "unknown item change");
    }
    return {
      change,
      deltas: expectArray(obj, "deltas", command).map((delta, index) =>
        parseStatDelta(delta, command, index),
      ),
      replaced: expectNullableString(obj, "replaced", command),
      slot: expectString(obj, "slot", command),
    };
  });
}

function parseJewelSockets(
  response: JsonObject,
  key: "jewel_sockets" | "unallocated_jewel_sockets",
  command: string,
): readonly TreeJewelSocketView[] {
  return expectArray(response, key, command).map((entry, index) => {
    const obj = expectRecord(entry, command, `${key}[${index}]`);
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

function parseFirstEquipped(value: unknown, command: string, field: string): EquippedSlot | null {
  if (value === null) {
    return value;
  }
  const obj = expectRecord(value, command, field);
  return {
    item_set: expectNullableNumber(obj, "item_set", command),
    label: expectString(obj, "label", command),
  };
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
      first_equipped: parseFirstEquipped(
        obj["first_equipped"],
        command,
        `all_items[${index}].first_equipped`,
      ),
      id: expectNumber(obj, "id", command),
      is_jewel: expectBoolean(obj, "is_jewel", command),
      name: expectString(obj, "name", command),
      raw: expectString(obj, "raw", command),
      title: expectString(obj, "title", command),
      used_in_sets: parseNumberArray(obj, "used_in_sets", command),
      used_in_specs: parseOptionalNumberArray(obj, "used_in_specs", command),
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

const WEAPON_SET_TUPLE_LENGTH = 3;

function parseWeaponSetNodes(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): BuildView["weapon_set_nodes"] {
  if (obj["weapon_set_nodes"] === undefined) {
    return [[], [], []];
  }
  const sets = expectArray(obj, "weapon_set_nodes", command);
  if (sets.length !== WEAPON_SET_TUPLE_LENGTH) {
    throw invalidResponse(command, "expected 'weapon_set_nodes' to have 3 entries");
  }
  const [first = [], second = [], third = []] = sets.map((entry, idx) =>
    parseNumberArray({ entry }, "entry", `${command}.weapon_set_nodes[${idx}]`),
  );
  return [first, second, third];
}

/** The `tree_versions` of a build view. `null` without game data. */
function parseTreeVersions(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): TreeVersions | null {
  const value = obj["tree_versions"];
  if (value === null) {
    return null;
  }
  const versions = expectRecord(value, command, "tree_versions");
  return {
    active: expectString(versions, "active", command),
    options: expectArray(versions, "options", command).map((entry, idx) => {
      const option = expectRecord(entry, command, `tree_versions.options[${idx}]`);
      return {
        label: expectString(option, "label", command),
        version: expectString(option, "version", command),
      };
    }),
    target: expectString(versions, "target", command),
  };
}

/**
 * The item pool, custom modifier blocks, jewel, weapon set, and tree version fields of a build
 * view.
 */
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
  | "unallocated_jewel_sockets"
  | "tree_versions"
  | "weapon_set_nodes"
> {
  return {
    all_items: parseAllItems(obj, command),
    cluster_graph: parseClusterGraph(obj, command),
    custom_mod_blocks: parseCustomModBlocks(obj, command),
    jewel_items: parseJewelItems(obj, command),
    jewel_sockets: parseJewelSockets(obj, "jewel_sockets", command),
    tree_annotations: parseTreeAnnotations(obj, command),
    tree_versions: parseTreeVersions(obj, command),
    unallocated_jewel_sockets: parseJewelSockets(obj, "unallocated_jewel_sockets", command),
    weapon_set_nodes: parseWeaponSetNodes(obj, command),
  };
}

/** Validates a list of stat changes. */
function parseStatDeltas(value: unknown, command: string): readonly StatDelta[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array of stat changes");
  }
  return value.map((entry: unknown, index) => parseStatDelta(entry, command, index));
}

export {
  parseItemComparisons,
  parseItemDiffPreview,
  parseNodeDiffPreview,
  parseStatDelta,
  parseStatDeltas,
  parseTreeFields,
};
export { parseOptionalTreeGraphView } from "./graph";
export { parseTreeChoices } from "./tree-choices";
export { parseSavedViewState, parseViewStateChanged } from "./view-state";
