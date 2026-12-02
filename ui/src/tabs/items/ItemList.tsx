// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { ItemView } from "../../backend/types";
import type { JSX } from "react";

interface ItemListProps {
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  readonly onSelect: (slot: string) => void;
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

/** Equipped slots. Each row selects an item or unequips it. */
function ItemList({ items, selected, onSelect, onUnequip }: ItemListProps): JSX.Element {
  return (
    <ul className="item-list">
      {items.map((item) => (
        <li key={item.slot} className="item-row">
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
      ))}
    </ul>
  );
}

export { ItemList };
