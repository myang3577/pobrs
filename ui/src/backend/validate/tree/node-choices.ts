// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  AttributeOptionView,
  NodeVariantView,
  PassiveAttribute,
  TreeGraphView,
  TreeNodeView,
  VariantRequirement,
} from "../../types";
import {
  expectArray,
  expectNullableNumber,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberArray,
  parseStringArray,
} from "../primitives";
import type { JsonObject } from "../primitives";

const PASSIVE_ATTRIBUTES: ReadonlySet<unknown> = new Set<PassiveAttribute>([
  "cost_efficiency",
  "damage",
  "defences",
  "dexterity",
  "intelligence",
  "strength",
]);

function isPassiveAttribute(value: unknown): value is PassiveAttribute {
  return PASSIVE_ATTRIBUTES.has(value);
}

function parsePassiveAttribute(value: unknown, command: string, field: string): PassiveAttribute {
  if (isPassiveAttribute(value)) {
    return value;
  }
  throw invalidResponse(command, `expected '${field}' to be an attribute`);
}

function parseNodeVariant(value: unknown, command: string): NodeVariantView {
  const obj = expectRecord(value, command, "variant");
  return {
    effect_id: expectNumber(obj, "effect_id", command),
    name: expectString(obj, "name", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

/** The variants of a `variant` node choice. */
function parseVariantChoice(obj: JsonObject, command: string): readonly NodeVariantView[] {
  return expectArray(obj, "variants", command).map((variant) => parseNodeVariant(variant, command));
}

/** The variant that a node needs to show, when it has a requirement. */
function parseVariantRequirement(
  obj: JsonObject,
  command: string,
): Pick<TreeNodeView, "variant_requirement"> {
  if (obj["variant_requirement"] === undefined) {
    return {};
  }
  const requirement = expectRecord(obj["variant_requirement"], command, "variant_requirement");
  const parsed: VariantRequirement = {
    effect_id: expectNullableNumber(requirement, "effect_id", command),
    node_id: expectNumber(requirement, "node_id", command),
  };
  return { variant_requirement: parsed };
}

function parseAttributeOption(value: unknown, command: string): AttributeOptionView {
  const obj = expectRecord(value, command, "attribute_options");
  return {
    attribute: parsePassiveAttribute(obj["attribute"], command, "attribute"),
    unlocked_by: parseNumberArray(obj, "unlocked_by", command),
  };
}

/** The options of the attribute nodes of a tree, when it has them. */
function parseAttributeOptions(
  obj: JsonObject,
  command: string,
): Pick<TreeGraphView, "attribute_options"> {
  if (obj["attribute_options"] === undefined) {
    return {};
  }
  return {
    attribute_options: expectArray(obj, "attribute_options", command).map((option) =>
      parseAttributeOption(option, command),
    ),
  };
}

export {
  parseAttributeOptions,
  parsePassiveAttribute,
  parseVariantChoice,
  parseVariantRequirement,
};
