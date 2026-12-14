// Props carry readonly item views.

import { ItemCard } from "../card/ItemCard";
import type { ItemView } from "../../../backend/types";
import type { JSX } from "react";
import { useItemComparisons } from "../card/computed/use-item-comparisons";

/** The card of a worn item, with the stat changes of taking it off and of its other slots. */
function SlotItemTooltip({ item }: { readonly item: ItemView }): JSX.Element {
  const diffs = useItemComparisons({ id: item.id });
  return (
    <div className="slot-tooltip" role="tooltip">
      <ItemCard
        raw={item.raw}
        base={item.craft_state}
        itemId={item.id}
        diffs={diffs}
        label="Item tooltip"
      />
    </div>
  );
}

export { SlotItemTooltip };
