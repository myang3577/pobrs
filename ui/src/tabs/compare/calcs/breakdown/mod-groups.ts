// The modifiers of a cell breakdown of both builds, split as upstream's Calcs comparison tooltip
// (`CompareCalcsHelpers.DrawCalcsTooltip`): common to both builds, or of one build only.

// The rule takes ReadonlySet and ReadonlyMap for mutable types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BreakdownEntry } from "../../../../backend/types";

/** A modifier of both builds, with the entry of each. */
interface CommonMod {
  readonly key: string;
  readonly primary: BreakdownEntry;
  readonly compared: BreakdownEntry;
}

interface ModGroups {
  readonly common: readonly CommonMod[];
  readonly primaryOnly: readonly BreakdownEntry[];
  readonly comparedOnly: readonly BreakdownEntry[];
}

/** The key that matches a modifier between two builds (`ModRowKey`). */
function modKey(entry: BreakdownEntry): string {
  return `${entry.source}|${entry.mod_name}|${entry.mod_type}`;
}

function byValue(left: BreakdownEntry, right: BreakdownEntry): number {
  return right.value - left.value;
}

/** The modifiers of `primary` that `comparedByKey` has too, with the entry of each build. */
function commonMods(
  primary: readonly BreakdownEntry[],
  comparedByKey: ReadonlyMap<string, BreakdownEntry>,
): CommonMod[] {
  const common: CommonMod[] = [];
  for (const entry of primary) {
    const key = modKey(entry);
    const other = comparedByKey.get(key);
    if (other !== undefined) {
      common.push({ compared: other, key, primary: entry });
    }
  }
  return common;
}

/** Splits the modifiers of both builds. Each list is in the order of its values, highest first. */
function groupMods(
  primary: readonly BreakdownEntry[],
  compared: readonly BreakdownEntry[],
): ModGroups {
  const comparedByKey = new Map(compared.map((entry) => [modKey(entry), entry]));
  const primaryKeys = new Set(primary.map((entry) => modKey(entry)));
  const common = commonMods(primary, comparedByKey);
  return {
    common: common.toSorted((left, right) => byValue(left.primary, right.primary)),
    comparedOnly: compared.filter((entry) => !primaryKeys.has(modKey(entry))).toSorted(byValue),
    primaryOnly: primary.filter((entry) => !comparedByKey.has(modKey(entry))).toSorted(byValue),
  };
}

export { groupMods };
export type { CommonMod };
