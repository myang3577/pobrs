import type { JSX, ReactNode } from "react";
import type { ItemCardSource } from "./item-cards";
import { ItemCards } from "./item-cards";
import { useMemo } from "react";

interface ItemCardsProviderProps extends ItemCardSource {
  readonly children: ReactNode;
}

/** Gives the items below it the card values and stat changes that the backend computes. */
function ItemCardsProvider({
  cards,
  children,
  compareItem,
  corruptItemPreview,
  corruptModPreviews,
  crucibleModPreviews,
  crucibleNodes,
  cruciblePreview,
  enchantItemPreviews,
  implicitModPreviews,
  itemAffixPreviews,
  itemCard,
  itemCorruptOptions,
  itemEnchantments,
  itemImplicitOptions,
  rankItems,
  revision,
  onToggleLine,
}: ItemCardsProviderProps): JSX.Element {
  const source = useMemo(
    () => ({
      cards,
      compareItem,
      corruptItemPreview,
      corruptModPreviews,
      crucibleModPreviews,
      crucibleNodes,
      cruciblePreview,
      enchantItemPreviews,
      implicitModPreviews,
      itemAffixPreviews,
      itemCard,
      itemCorruptOptions,
      itemEnchantments,
      itemImplicitOptions,
      onToggleLine,
      rankItems,
      revision,
    }),
    [
      cards,
      compareItem,
      corruptItemPreview,
      corruptModPreviews,
      crucibleModPreviews,
      crucibleNodes,
      cruciblePreview,
      enchantItemPreviews,
      implicitModPreviews,
      itemAffixPreviews,
      itemCard,
      itemCorruptOptions,
      itemEnchantments,
      itemImplicitOptions,
      onToggleLine,
      rankItems,
      revision,
    ],
  );
  return <ItemCards.Provider value={source}>{children}</ItemCards.Provider>;
}

export { ItemCardsProvider };
