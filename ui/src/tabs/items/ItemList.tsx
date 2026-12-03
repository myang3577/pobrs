// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { ItemView } from "../../backend/types";
import type { JSX } from "react";
import { isFlaskSlot } from "../../header/game-metadata";

interface ItemListProps {
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  readonly onSelect: (slot: string) => void;
  readonly onToggleFlask: (slot: string) => Promise<boolean>;
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

function itemRowClass(isFlask: boolean, active: boolean): string {
  if (isFlask && !active) {
    return "item-row inactive";
  }
  return "item-row";
}

/** Equipped slots. Each row selects an item, toggles an equipped flask, or unequips it. */
function ItemList({
  items,
  selected,
  onSelect,
  onToggleFlask,
  onUnequip,
}: ItemListProps): JSX.Element {
  return (
    <ul className="item-list">
      {items.map((item) => {
        const isFlask = isFlaskSlot(item.slot);
        return (
          <li key={item.slot} className={itemRowClass(isFlask, item.active)}>
            <button
              type="button"
              className="item-select"
              aria-pressed={item === selected}
              onClick={() => {
                onSelect(item.slot);
              }}
            >
              <strong>{item.slot}</strong>
              <span className="muted">{item.title}</span>
            </button>
            {isFlask && (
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
