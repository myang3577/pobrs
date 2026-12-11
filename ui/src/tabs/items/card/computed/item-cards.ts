// Computed content of item cards: the cards of the items of the build and of other item text.

// ReadonlyMap and IPC records are read-only; the rule still flags them.

import { createContext, useContext, useEffect, useState } from "react";
import type { ItemCardContent } from "../../../../backend/types";

interface ItemCardSource {
  /** Cards of the items of the build, by item ID. */
  readonly cards: Readonly<Record<string, ItemCardContent>>;
  readonly itemCard: (rawText: string) => Promise<ItemCardContent>;
}

const ItemCards = createContext<ItemCardSource | undefined>(undefined);

const PREVIEW_DELAY_MS = 100;
/** Not the ID of an item. Item IDs start at 1. */
const NO_ITEM = 0;

/** Asks the backend for the card of `raw`. `undefined` until it answers or when it cannot. */
function usePreviewCard(
  source: ItemCardSource | undefined,
  raw: string,
  skip: boolean,
): ItemCardContent | undefined {
  const [preview, setPreview] = useState<{
    readonly card: ItemCardContent;
    readonly raw: string;
  }>();
  const itemCard = source?.itemCard;
  useEffect(() => {
    let active = true;
    async function load(text: string, query: ItemCardSource["itemCard"]): Promise<void> {
      try {
        const card = await query(text);
        if (active) {
          setPreview({ card, raw: text });
        }
      } catch {
        // The card shows the item text without computed values.
      }
    }
    const timer = globalThis.setTimeout(() => {
      if (!skip && itemCard !== undefined) {
        void load(raw, itemCard);
      }
    }, PREVIEW_DELAY_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [itemCard, raw, skip]);
  if (preview?.raw !== raw) {
    return undefined;
  }
  return preview.card;
}

/** The computed card of an item of the build, or of `raw` when the text is not of such an item. */
function useItemCard(raw: string, itemId: number | undefined): ItemCardContent | undefined {
  const source = useContext(ItemCards);
  const known = source?.cards[itemId ?? NO_ITEM];
  const preview = usePreviewCard(source, raw, known !== undefined);
  return known ?? preview;
}

export { ItemCards, useItemCard };
export type { ItemCardSource };
