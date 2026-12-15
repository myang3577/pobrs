// Props carry readonly item views.

import { ItemCard } from "../../card/ItemCard";
import type { ItemView } from "../../../../backend/types";
import type { JSX } from "react";
import { useItemComparisons } from "../../card/computed/use-item-comparisons";

type SlotItem = Pick<ItemView, "craft_state" | "id" | "raw">;

/** The card of a worn item, with the stat changes of taking it off and of its other slots. */
function SlotItemCard({ item }: { readonly item: SlotItem }): JSX.Element {
  const diffs = useItemComparisons({ id: item.id });
  return (
    <ItemCard
      raw={item.raw}
      base={item.craft_state}
      itemId={item.id}
      diffs={diffs}
      label="Item tooltip"
    />
  );
}

export { SlotItemCard };
export type { SlotItem };
