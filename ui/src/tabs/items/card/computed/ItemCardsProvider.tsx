import type { JSX, ReactNode } from "react";
import type { ItemCardSource } from "./item-cards";
import { ItemCards } from "./item-cards";
import { useMemo } from "react";

interface ItemCardsProviderProps extends ItemCardSource {
  readonly children: ReactNode;
}

/** Gives the item cards below it the values that the backend computes. */
function ItemCardsProvider({ cards, children, itemCard }: ItemCardsProviderProps): JSX.Element {
  const source = useMemo(() => ({ cards, itemCard }), [cards, itemCard]);
  return <ItemCards.Provider value={source}>{children}</ItemCards.Provider>;
}

export { ItemCardsProvider };
