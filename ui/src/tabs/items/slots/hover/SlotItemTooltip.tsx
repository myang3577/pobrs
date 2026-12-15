// Props carry readonly item views.

import type { JSX } from "react";
import type { SlotItem } from "./SlotItemCard";
import { SlotItemCard } from "./SlotItemCard";

/** The tooltip of an equipment slot row: the card of its item. */
function SlotItemTooltip({ item }: { readonly item: SlotItem }): JSX.Element {
  return (
    <div className="slot-tooltip" role="tooltip">
      <SlotItemCard item={item} />
    </div>
  );
}

export { SlotItemTooltip };
