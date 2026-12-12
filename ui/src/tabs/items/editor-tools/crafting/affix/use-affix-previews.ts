// The texts of the edited item with one more affix, which the affix sort and hover compare use.

// The backend has null for an affix that cannot be added and for no slot.
/* oxlint-disable unicorn/no-null */

import { useContext, useEffect, useState } from "react";
import { ItemCards } from "../../../card/computed/item-cards";

interface AffixPreviews {
  /** The item text by affix tier ID. `null` when the affix cannot be added. */
  readonly texts: ReadonlyMap<string, string | null>;
  /** The slot that compares the texts. `null`: each place that the item fits compares it. */
  readonly slot: string | null;
}

interface LoadedPreviews extends AffixPreviews {
  readonly key: string;
}

const NO_PREVIEWS: AffixPreviews = { slot: null, texts: new Map() };
const NO_TIERS = 0;

/** The texts of build item `itemId` after each affix of `tierIds`. Empty until they load. */
function useAffixPreviews(itemId: number, tierIds: readonly string[]): AffixPreviews {
  const source = useContext(ItemCards);
  const [loaded, setLoaded] = useState<LoadedPreviews>();
  const key = JSON.stringify([source?.revision, itemId, tierIds]);
  const query = source?.itemAffixPreviews;
  useEffect(() => {
    let active = true;
    async function load(previews: NonNullable<typeof query>): Promise<void> {
      try {
        const { slot, texts } = await previews(itemId, tierIds);
        if (active) {
          const byTier = new Map(tierIds.map((id, index) => [id, texts[index] ?? null]));
          setLoaded({ key, slot, texts: byTier });
        }
      } catch {
        // Without previews, the affixes keep their order and show no stat changes.
      }
    }
    if (query !== undefined && tierIds.length > NO_TIERS) {
      void load(query);
    }
    return (): void => {
      active = false;
    };
  }, [itemId, key, query, tierIds]);
  if (loaded?.key !== key) {
    return NO_PREVIEWS;
  }
  return loaded;
}

export { useAffixPreviews };
