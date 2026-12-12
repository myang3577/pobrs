// Parsed items are read-only data; the rule still flags them.

import type { ItemDisplay, ItemMod, ResolvedBase } from "../item-display";
import { useItemCard, useLineToggler } from "./item-cards";
import type { CardLineRef } from "../../../../backend/types/commands";
import { parseItemDisplay } from "../item-display";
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

/** The reference of `mod` among all modifier lines of `item`. */
function lineRef(item: ItemDisplay, mod: ItemMod): CardLineRef {
  const all = [...item.enchants, ...item.implicits, ...item.explicits];
  const position = all.indexOf(mod);
  return {
    occurrence: all.filter((other, at) => at < position && other.rangeText === mod.rangeText)
      .length,
    range_text: mod.rangeText,
    text: mod.rolledText,
  };
}

/**
 * Turns a line of the card of build item `itemId` off or on. `undefined` when the card is not
 * `toggleable` or not of a build item.
 */
function useLineToggle(
  item: ItemDisplay,
  itemId: number | undefined,
  toggleable: boolean,
): ((mod: ItemMod) => void) | undefined {
  const toggler = useLineToggler(itemId);
  if (!toggleable || toggler === undefined) {
    return undefined;
  }
  return (mod) => {
    toggler(lineRef(item, mod));
  };
}

export { useItemDisplay, useLineToggle };
export type { ItemDisplay, ResolvedBase } from "../item-display";
