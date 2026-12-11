// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly item views.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game } from "../../../../backend/types";
import type { JSX } from "react";
import { fitsSlot } from "../../pool/pool-slot";

interface SlotItemSelectProps {
  readonly game: Game;
  readonly slot: string;
  readonly allItems: readonly BuildItemView[];
  /** ID of the item in the slot. */
  readonly itemId: number | undefined;
  readonly onEquip: (itemId: number, slot: string) => Promise<boolean>;
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

function optionLabel({ equipped_slot: worn, title }: BuildItemView, slot: string): string {
  if (worn === null || worn === slot) {
    return title;
  }
  return `${title} (in ${worn})`;
}

/** The list of a slot: all items of the build that fit it. */
function SlotItemSelect({
  game,
  slot,
  allItems,
  itemId,
  onEquip,
  onUnequip,
}: SlotItemSelectProps): JSX.Element {
  const items = allItems.filter((item) => item.id === itemId || fitsSlot(item, game, slot));
  return (
    <label className="slot-item-select">
      <strong>{slot}</strong>
      <select
        aria-label={`Item in ${slot}`}
        value={itemId ?? ""}
        onChange={({ target }) => {
          if (target.value === "") {
            void onUnequip(slot);
          } else {
            void onEquip(Number(target.value), slot);
          }
        }}
      >
        <option value="">None</option>
        {items.map((item) => (
          <option key={item.id} value={item.id}>
            {optionLabel(item, slot)}
          </option>
        ))}
      </select>
    </label>
  );
}

export { SlotItemSelect };
