// Props carry readonly build data.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game } from "../../backend/types";
import { compareSlots, slotLabel } from "../items/slots/slot-order";
import type { JSX } from "react";

const NO_SLOTS: Readonly<Record<string, number>> = {};
const NO_LINES = 0;

/** PoE 1 lists the items by slot label, PoE 2 by slot name. */
function tooltipSlotName(game: Game, slot: string): string {
  if (game === "poe2") {
    return slot;
  }
  return slotLabel(slot);
}

/**
 * The equipped items of an item set, as upstream `ItemsTab:AddItemSetTooltip` lists them, or
 * `undefined` when the set is empty.
 */
function itemSetTooltip(build: BuildView, setId: number): JSX.Element | undefined {
  const slotItems = build.item_set_slots[setId] ?? NO_SLOTS;
  const titles = new Map(build.all_items.map((item) => [item.id, item.title]));
  const lines = Object.entries(slotItems)
    .toSorted(([left], [right]) => compareSlots(build.game, left, right))
    .flatMap(([slot, itemId]) => {
      const title = titles.get(itemId);
      if (title === undefined) {
        return [];
      }
      return [
        <div key={slot}>
          {tooltipSlotName(build.game, slot)}: {title}
        </div>,
      ];
    });
  if (lines.length === NO_LINES) {
    return undefined;
  }
  return <div>{lines}</div>;
}

export { itemSetTooltip };
