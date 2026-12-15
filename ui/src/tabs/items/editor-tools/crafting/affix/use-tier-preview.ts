// The item with one more affix tier and its stat changes, as upstream affix tooltips show them.

import type { CardLayout } from "../../../card/CardLayout";
import type { ComponentProps } from "react";
import { useAffixPreviews } from "./use-affix-previews";
import { useMemo } from "react";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

const NO_TIERS: readonly string[] = [];

/** The text of build item `itemId` with tier `tierId`, and its stat changes. */
function useTierPreview(
  itemId: number,
  tierId: string | undefined,
): Pick<ComponentProps<typeof CardLayout>, "diffs" | "raw"> {
  const tierIds = useMemo(() => {
    if (tierId === undefined) {
      return NO_TIERS;
    }
    return [tierId];
  }, [tierId]);
  const previews = useAffixPreviews(itemId, tierIds);
  const raw = previews.texts.get(tierId ?? "") ?? undefined;
  const diffs = useTextComparisons(raw, previews.slot);
  return { diffs, raw };
}

export { useTierPreview };
