// Parsed items are read-only data; the rule still flags them.

import type { ItemDisplay, ResolvedBase } from "../item-display";
import { parseItemDisplay } from "../item-display";
import { useItemCard } from "./item-cards";
import { useMemo } from "react";
import { withComputedCard } from "./computed-display";

interface ItemDisplayInput {
  readonly raw: string;
  readonly base: ResolvedBase | undefined;
  readonly itemId: number | undefined;
  readonly ranges: boolean;
}

/** The sections of the card of an item, with the values that the backend computes. */
function useItemDisplay({ raw, base, itemId, ranges }: ItemDisplayInput): ItemDisplay {
  const card = useItemCard(raw, itemId);
  return useMemo(
    () => withComputedCard(parseItemDisplay(raw, base), card, ranges),
    [raw, base, card, ranges],
  );
}

export { useItemDisplay };
export type { ItemDisplay, ResolvedBase } from "../item-display";
