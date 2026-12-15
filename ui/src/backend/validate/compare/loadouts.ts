// Runtime validation of the loadouts of a build.

import {
  expectBoolean,
  expectCount,
  expectNumber,
  expectRecords,
  expectString,
} from "../primitives";
import type { NamedLoadout } from "../../types";

function parseLoadouts(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly NamedLoadout[] {
  return expectRecords(obj["loadouts"], command, "loadout").map((loadout) => ({
    class_label: expectString(loadout, "class_label", command),
    config_set: expectNumber(loadout, "config_set", command),
    item_set: expectNumber(loadout, "item_set", command),
    name: expectString(loadout, "name", command),
    points_used: expectCount(loadout, "points_used", command),
    skill_set: expectNumber(loadout, "skill_set", command),
    tagged: expectBoolean(loadout, "tagged", command),
    tree_spec: expectNumber(loadout, "tree_spec", command),
  }));
}

export { parseLoadouts };
