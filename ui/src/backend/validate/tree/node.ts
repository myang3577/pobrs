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

type JsonObject = Readonly<Record<string, unknown>>;
type NodeGrantedSkill = TreeNodeView["granted_skills"][number];
type ThresholdAttribute = TreeNodeView["threshold_attributes"][number];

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

function parseThresholdAttribute(value: unknown, command: string): ThresholdAttribute {
  if (value === "strength" || value === "dexterity" || value === "intelligence") {
    return value;
  }
  throw invalidResponse(command, "expected 'threshold_attributes' to hold attributes");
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
    threshold_attributes: expectArray(obj, "threshold_attributes", command).map((attribute) =>
      parseThresholdAttribute(attribute, command),
    ),
    unsupported_lines: parseNumberArray(obj, "unsupported_lines", command),
    x: expectNumber(obj, "x", command),
    y: expectNumber(obj, "y", command),
  };
}

export { parseTreeNodeView };
