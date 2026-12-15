// Computed content of item cards: the cards of the items of the build and of other item text.

// ReadonlyMap and IPC records are read-only; the rule still flags them.

import type {
  ComparedItem,
  ItemAffixPreviews,
  ItemCardContent,
  ItemComparison,
  ItemModDialogCommands,
} from "../../../../backend/types";
import { createContext, useContext, useEffect, useState } from "react";
import type { AffixCommands } from "../../../../backend/types/affixes";

interface ItemCardSource {
  /** Cards of the items of the build, by item ID. */
  readonly cards: Readonly<Record<string, ItemCardContent>>;
  readonly crucibleNodes?: AffixCommands["crucibleNodes"] | undefined;
  readonly cruciblePreview?: AffixCommands["cruciblePreview"] | undefined;
  readonly crucibleModPreviews?: AffixCommands["crucibleModPreviews"] | undefined;
  readonly itemEnchantments?: ItemModDialogCommands["itemEnchantments"] | undefined;
  readonly enchantItemPreviews?: ItemModDialogCommands["enchantItemPreviews"] | undefined;
  readonly itemCorruptOptions?: ItemModDialogCommands["itemCorruptOptions"] | undefined;
  readonly corruptModPreviews?: ItemModDialogCommands["corruptModPreviews"] | undefined;
  readonly corruptItemPreview?: ItemModDialogCommands["corruptItemPreview"] | undefined;
  readonly itemImplicitOptions?: ItemModDialogCommands["itemImplicitOptions"] | undefined;
  readonly implicitModPreviews?: ItemModDialogCommands["implicitModPreviews"] | undefined;
  readonly itemCard: (rawText: string) => Promise<ItemCardContent>;
  readonly compareItem: (
    item: ComparedItem,
    slot: string | null,
  ) => Promise<readonly ItemComparison[]>;
  /** The text of build item `itemId` after each affix of `affixIds`, and its compare slot. */
  readonly itemAffixPreviews: (
    itemId: number,
    affixIds: readonly string[],
  ) => Promise<ItemAffixPreviews>;
  readonly rankItems: (
    stat: string,
    texts: readonly string[],
    slot: string | null,
  ) => Promise<readonly (number | null)[]>;
  /** Changes when the build changes. */
  readonly revision: number;
  /** Turns the line at index `line` of the text of a build item off, or on when it is off. */
  readonly onToggleLine: (itemId: number, line: number) => Promise<boolean>;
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

/** The line toggle of the card of build item `itemId`, when the context can toggle lines. */
function useLineToggler(itemId: number | undefined): ((line: number) => void) | undefined {
  const toggleLine = useContext(ItemCards)?.onToggleLine;
  if (itemId === undefined || toggleLine === undefined) {
    return undefined;
  }
  return (line) => {
    void toggleLine(itemId, line);
  };
}

export { ItemCards, useItemCard, useLineToggler };
export type { ItemCardSource };
