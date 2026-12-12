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
  crucibleModPreviews,
  crucibleNodes,
  cruciblePreview,
  itemAffixPreviews,
  itemCard,
  rankItems,
  revision,
  onToggleLine,
}: ItemCardsProviderProps): JSX.Element {
  const source = useMemo(
    () => ({
      cards,
      compareItem,
      crucibleModPreviews,
      crucibleNodes,
      cruciblePreview,
      itemAffixPreviews,
      itemCard,
      onToggleLine,
      rankItems,
      revision,
    }),
    [
      cards,
      compareItem,
      crucibleModPreviews,
      crucibleNodes,
      cruciblePreview,
      itemAffixPreviews,
      itemCard,
      onToggleLine,
      rankItems,
      revision,
    ],
  );
  return <ItemCards.Provider value={source}>{children}</ItemCards.Provider>;
}

export { ItemCardsProvider };
