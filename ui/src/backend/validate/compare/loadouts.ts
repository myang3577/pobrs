// Runtime validation of the loadouts of a build.

import { expectNumber, expectRecords, expectString } from "../primitives";
import type { NamedLoadout } from "../../types";

function parseLoadouts(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly NamedLoadout[] {
  return expectRecords(obj["loadouts"], command, "loadout").map((loadout) => ({
    config_set: expectNumber(loadout, "config_set", command),
    item_set: expectNumber(loadout, "item_set", command),
    name: expectString(loadout, "name", command),
    skill_set: expectNumber(loadout, "skill_set", command),
    tree_spec: expectNumber(loadout, "tree_spec", command),
  }));
}

export { parseLoadouts };
