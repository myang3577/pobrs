// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { MasteryEffectView, TreeNodeKind, TreeNodeView } from "../../types";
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
import { parseVariantChoice, parseVariantRequirement } from "./node-choices";

type JsonObject = Readonly<Record<string, unknown>>;
type NodeGrantedSkill = TreeNodeView["granted_skills"][number];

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
    unsupported_lines: parseNumberArray(obj, "unsupported_lines", command),
  };
}

function parseGrantedSkill(value: unknown, command: string, field: string): NodeGrantedSkill {
  const obj = expectRecord(value, command, field);
  return {
    level: expectNumber(obj, "level", command),
    skill_id: expectString(obj, "skill_id", command),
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

function parseOptionalNumberArray(
  obj: JsonObject,
  key: string,
  command: string,
): readonly number[] | undefined {
  if (obj[key] === undefined || obj[key] === null) {
    return undefined;
  }
  return parseNumberArray(obj, key, command);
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

/** The choice of a node, by its `kind`. */
function parseChoiceOfKind(obj: JsonObject, command: string): NonNullable<TreeNodeView["choice"]> {
  switch (obj["kind"]) {
    case "attribute": {
      return { kind: "attribute" };
    }
    case "variant": {
      return { kind: "variant", variants: parseVariantChoice(obj, command) };
    }
    case "class": {
      return { class_name: expectString(obj, "class_name", command), kind: "class" };
    }
    case "tattoo": {
      return { group: expectNumber(obj, "group", command), kind: "tattoo" };
    }
    default: {
      throw invalidResponse(command, "expected 'choice' to be a node choice");
    }
  }
}

function parseNodeChoice(value: unknown, command: string): Pick<TreeNodeView, "choice"> {
  if (value === undefined) {
    return {};
  }
  return { choice: parseChoiceOfKind(expectRecord(value, command, "choice"), command) };
}

/** The frame art of a `PoE` 2 node whose frame differs from the frame of its node type. */
function parseNodeOverlay(value: unknown, command: string): Pick<TreeNodeView, "node_overlay"> {
  if (value === undefined || value === null) {
    return {};
  }
  const obj = expectRecord(value, command, "node_overlay");
  return {
    node_overlay: {
      alloc: expectString(obj, "alloc", command),
      path: expectString(obj, "path", command),
      unalloc: expectString(obj, "unalloc", command),
    },
  };
}

/** The `PoE` 2 unlock constraint: its nodes, and whether it selects the Oracle art. */
function parseUnlockConstraint(
  obj: JsonObject,
  command: string,
): Pick<TreeNodeView, "unlock_ascendancy" | "unlock_nodes"> {
  const unlockAscendancy = expectNullableString(obj, "unlock_ascendancy", command) ?? undefined;
  const unlockNodes = parseOptionalNumberArray(obj, "unlock_nodes", command);
  return {
    ...(unlockAscendancy !== undefined && { unlock_ascendancy: unlockAscendancy }),
    ...(unlockNodes !== undefined && { unlock_nodes: unlockNodes }),
  };
}

/** The art of the node: its icons, frames, connectors, and socket kind. */
function parseNodeArt(obj: JsonObject, command: string): Partial<TreeNodeView> {
  const icon = expectNullableString(obj, "icon", command) ?? undefined;
  const inactiveIcon = expectNullableString(obj, "inactive_icon", command) ?? undefined;
  const activeIcon = expectNullableString(obj, "active_icon", command) ?? undefined;
  const activeEffectImage = expectNullableString(obj, "active_effect_image", command) ?? undefined;
  const connectionArt = expectNullableString(obj, "connection_art", command) ?? undefined;
  const isExpansionSocket = parseOptionalBoolean(obj, "is_expansion_socket", command);
  const containJewelSocket = parseOptionalBoolean(obj, "contain_jewel_socket", command);
  return {
    ...(activeEffectImage !== undefined && { active_effect_image: activeEffectImage }),
    ...(activeIcon !== undefined && { active_icon: activeIcon }),
    ...(connectionArt !== undefined && { connection_art: connectionArt }),
    ...(containJewelSocket !== undefined && { contain_jewel_socket: containJewelSocket }),
    ...(icon !== undefined && { icon }),
    ...(inactiveIcon !== undefined && { inactive_icon: inactiveIcon }),
    ...(isExpansionSocket !== undefined && { is_expansion_socket: isExpansionSocket }),
    ...parseNodeOverlay(obj["node_overlay"], command),
  };
}

function parseNodeMetadata(obj: JsonObject, command: string): Partial<TreeNodeView> {
  const recipe = parseOptionalStringArray(obj, "recipe", command);
  const reminderText = parseOptionalStringArray(obj, "reminder_text", command);
  const flavourText = parseOptionalStringArray(obj, "flavour_text", command);
  return {
    ...parseNodeArt(obj, command),
    ...(flavourText !== undefined && { flavour_text: flavourText }),
    ...(recipe !== undefined && { recipe }),
    ...(reminderText !== undefined && { reminder_text: reminderText }),
    ...parseUnlockConstraint(obj, command),
    ...parseVariantRequirement(obj, command),
  };
}

function parseTreeNodeView(value: unknown, command: string, index: number): TreeNodeView {
  const obj = expectRecord(value, command, `nodes[${index}]`);
  return {
    ...parseNodeMetadata(obj, command),
    ...parseNodeChoice(obj["choice"], command),
    ascendancy: expectBoolean(obj, "ascendancy", command),
    ascendancy_name: expectNullableString(obj, "ascendancy_name", command),
    granted_skills: expectArray(obj, "granted_skills", command).map((skill, skillIdx) =>
      parseGrantedSkill(skill, command, `nodes[${index}].granted_skills[${skillIdx}]`),
    ),
    id: expectNumber(obj, "id", command),
    kind: parseTreeNodeKind(obj["kind"], command, index),
    mastery_effects: expectArray(obj, "mastery_effects", command).map((effect, effectIdx) =>
      parseMasteryEffectView(effect, command, `nodes[${index}].mastery_effects[${effectIdx}]`),
    ),
    name: expectString(obj, "name", command),
    stats: parseStringArray(obj, "stats", command),
    unsupported_lines: parseNumberArray(obj, "unsupported_lines", command),
    x: expectNumber(obj, "x", command),
    y: expectNumber(obj, "y", command),
  };
}

export { parseTreeNodeView };
