// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, ItemView } from "../../backend/types";
import type { JSX } from "react";
import { SlotIcon } from "../../assets/ui-art/SlotIcon";
import { isToggleableConsumableSlot } from "../../header/game-metadata";

interface ItemListProps {
  readonly game: Game;
  readonly items: readonly ItemView[];
  readonly selectedSlot: string;
  readonly onSelect: (slot: string) => void;
  readonly onToggleFlask: (slot: string) => Promise<boolean>;
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

function itemRowClass(isConsumable: boolean, active: boolean): string {
  if (isConsumable && !active) {
    return "item-row inactive";
  }
  return "item-row";
}

/** Equipped slots. Each row selects an item, toggles an equipped flask or charm, or unequips it. */
function ItemList({
  game,
  items,
  selectedSlot,
  onSelect,
  onToggleFlask,
  onUnequip,
}: ItemListProps): JSX.Element {
  return (
    <ul className="item-list">
      {items.map((item) => {
        const isToggleable = isToggleableConsumableSlot(game, item.slot);
        return (
          <li key={item.slot} className={itemRowClass(isToggleable, item.active)}>
            <button
              type="button"
              className="item-select"
              aria-pressed={item.slot === selectedSlot}
              onClick={() => {
                onSelect(item.slot);
              }}
            >
              <span className="item-select-header">
                <SlotIcon slot={item.slot} item={item} />
                <strong>{item.slot}</strong>
              </span>
              <span className="muted">{item.title}</span>
            </button>
            {isToggleable && (
              <label className="check item-flask-toggle">
                <input
                  type="checkbox"
                  checked={item.active}
                  aria-label={`Active ${item.slot}`}
                  onChange={() => {
                    void onToggleFlask(item.slot);
                  }}
                />
                Active
              </label>
            )}
            <button
              type="button"
              className="item-unequip"
              aria-label={`Unequip ${item.slot}`}
              onClick={() => {
                void onUnequip(item.slot);
              }}
            >
              Unequip
            </button>
          </li>
        );
      })}
    </ul>
  );
}

export { ItemList };
