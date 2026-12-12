// The hover compare of the Crucible node lists (upstream `ItemsTabClass:AddModComparisonTooltip`).
// It shows the item with one more modifier and its stat changes.

import { useCallback, useContext, useMemo } from "react";
import type { ItemAffixPreviews } from "../../../../../backend/types";
import { ItemCards } from "../../../card/computed/item-cards";
import type { ItemSlotDiff } from "../../../card/slot-diff";
import { useCrucibleQuery } from "./use-crucible-query";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

const NO_MODS = 0;
const NO_PREVIEWS: ItemAffixPreviews = { slot: "", texts: [] };

interface CrucibleCompare {
  /** The item text with the modifier. `undefined` without a modifier or until it loads. */
  readonly raw: string | undefined;
  readonly diffs: readonly ItemSlotDiff[];
}

/** The text of build item `itemId` with Crucible modifier `modId` added, and its stat changes. */
function useCrucibleCompare(itemId: number, modId: string | undefined): CrucibleCompare {
  const source = useContext(ItemCards);
  const query = source?.crucibleModPreviews;
  const modIds = useMemo(() => [modId].filter((id) => id !== undefined), [modId]);
  const load = useCallback(async () => {
    if (modIds.length === NO_MODS) {
      return NO_PREVIEWS;
    }
    return query?.(itemId, modIds);
  }, [query, itemId, modIds]);
  const previews = useCrucibleQuery(load, JSON.stringify([itemId, modId, source?.revision]));
  const raw = previews?.texts.find((text) => typeof text === "string");
  const diffs = useTextComparisons(raw, previews?.slot);
  return { diffs, raw };
}

export { useCrucibleCompare };
