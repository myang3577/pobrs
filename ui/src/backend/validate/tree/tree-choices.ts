// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { BuildView, NodeOverrideView, PassiveAttribute } from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
  parseStringMap,
} from "../primitives";

type JsonObject = Readonly<Record<string, unknown>>;

function parseNodeOverride(value: unknown, command: string, index: number): NodeOverrideView {
  const obj = expectRecord(value, command, `node_overrides[${index}]`);
  return {
    active_effect_image: expectNullableString(obj, "active_effect_image", command),
    icon: expectNullableString(obj, "icon", command),
    name: expectString(obj, "name", command),
    node_id: expectNumber(obj, "node_id", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

function parsePassiveAttribute(value: unknown, command: string): PassiveAttribute {
  if (value === "strength" || value === "dexterity" || value === "intelligence") {
    return value;
  }
  throw invalidResponse(command, "expected 'path_attribute' to be an attribute");
}

/** The fields of a build view that the choices on the passive tree set. */
function parseTreeChoices(
  obj: JsonObject,
  command: string,
): Pick<
  BuildView,
  | "connected_classes"
  | "level_auto"
  | "node_notes"
  | "node_overrides"
  | "path_attribute"
  | "secondary_ascendancy"
> {
  return {
    connected_classes: parseStringArray(obj, "connected_classes", command),
    level_auto: expectBoolean(obj, "level_auto", command),
    node_notes: parseStringMap(obj, "node_notes", command),
    node_overrides: expectArray(obj, "node_overrides", command).map((entry, idx) =>
      parseNodeOverride(entry, command, idx),
    ),
    path_attribute: parsePassiveAttribute(obj["path_attribute"], command),
    secondary_ascendancy: expectNumber(obj, "secondary_ascendancy", command),
  };
}

export { parseTreeChoices };
