// Props carry readonly item views and DOM refs.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import type { SlotItem } from "./SlotItemCard";
import { SlotItemCard } from "./SlotItemCard";
import { ViewportTooltip } from "../../../../shared/anchored-layer/ViewportTooltip";

interface SlotItemTooltipProps {
  readonly item: SlotItem;
  readonly anchorRef: RefObject<HTMLElement | null>;
}

/** The tooltip of an equipment slot row: the card of its item, clamped inside the window. */
function SlotItemTooltip({ item, anchorRef }: SlotItemTooltipProps): JSX.Element {
  return (
    <ViewportTooltip anchorRef={anchorRef} className="slot-tooltip" role="tooltip">
      <SlotItemCard item={item} />
    </ViewportTooltip>
  );
}

export { SlotItemTooltip };
