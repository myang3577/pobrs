// The affix list sorted by the change of a stat (upstream `ItemsTabClass:UpdateAffixControl`).

// The middle tier index and the equal-change comparison read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Affix groups and ranking maps are read-only; the rule still flags them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AffixGroupOption } from "../../../../../backend/types";
import type { Changes } from "../../../uniques/use-item-ranking";
import { useAffixPreviews } from "./use-affix-previews";
import { useItemRanking } from "../../../uniques/use-item-ranking";
import { useMemo } from "react";

interface AffixSort {
  readonly groups: readonly AffixGroupOption[];
  /** Whether changes are still missing. */
  readonly sorting: boolean;
  readonly error: string;
}

const NO_TIERS: readonly string[] = [];

/** The tier that stands for a group: the middle one, as upstream `pickModifierFromList`. */
function middleTierId(group: AffixGroupOption): string | undefined {
  const last = group.tiers.length - 1;
  // Tiers come highest level first; upstream counts from the lowest.
  return group.tiers[last - Math.round(last / 2)]?.id;
}

/** The change of the stat when the middle tier of `group` is added. */
function groupChange(
  group: AffixGroupOption,
  texts: ReadonlyMap<string, string | null>,
  changes: Changes,
): number {
  const text = texts.get(middleTierId(group) ?? "");
  return changes.get(text ?? "") ?? Number.NEGATIVE_INFINITY;
}

/**
 * The affix groups sorted by the change of `stat` when the middle tier of each group is added
 * to build item `itemId`. An empty `stat` keeps the order of the backend.
 */
function useAffixSort(
  itemId: number,
  groups: readonly AffixGroupOption[],
  stat: string,
): AffixSort {
  const tierIds = useMemo(() => {
    if (stat === "") {
      return NO_TIERS;
    }
    return groups.flatMap((group) => middleTierId(group) ?? []);
  }, [groups, stat]);
  const previews = useAffixPreviews(itemId, tierIds);
  const texts = useMemo(
    () => [...previews.texts.values()].filter((text) => text !== null),
    [previews.texts],
  );
  const { changes, error } = useItemRanking({ slot: previews.slot, stat, texts });
  const sorted = useMemo(() => {
    if (stat === "") {
      return groups;
    }
    return groups.toSorted((left, right) => {
      const before = groupChange(left, previews.texts, changes);
      const after = groupChange(right, previews.texts, changes);
      if (before === after) {
        return 0;
      }
      return after - before;
    });
  }, [changes, groups, previews.texts, stat]);
  const loading = previews.texts.size < tierIds.length;
  return {
    error,
    groups: sorted,
    sorting: stat !== "" && error === "" && (loading || texts.some((text) => !changes.has(text))),
  };
}

export { useAffixSort };
