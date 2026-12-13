// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { BuildView, NodeOverrideView } from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  parseStringArray,
  parseStringMap,
} from "../primitives";
import { parsePassiveAttribute } from "./node-choices";

type JsonObject = Readonly<Record<string, unknown>>;

function parseNodeOverride(value: unknown, command: string, index: number): NodeOverrideView {
  const obj = expectRecord(value, command, `node_overrides[${index}]`);
  return {
    active_effect_image: expectNullableString(obj, "active_effect_image", command),
    icon: expectNullableString(obj, "icon", command),
    name: expectString(obj, "name", command),
    node_id: expectNumber(obj, "node_id", command),
    stats: parseStringArray(obj, "stats", command),
    ...(obj["variant_effect_id"] !== undefined && {
      variant_effect_id: expectNumber(obj, "variant_effect_id", command),
    }),
  };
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
    path_attribute: parsePassiveAttribute(obj["path_attribute"], command, "path_attribute"),
    secondary_ascendancy: expectNumber(obj, "secondary_ascendancy", command),
  };
}

export { parseTreeChoices };
