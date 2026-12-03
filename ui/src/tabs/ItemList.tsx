// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemView } from "../backend/types";
import type { JSX } from "react";

interface ItemListProps {
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  readonly onSelect: (slot: string) => void;
}

/** Equipped slots. Each one selects an item. */
function ItemList({ items, selected, onSelect }: ItemListProps): JSX.Element {
  return (
    <ul className="item-list">
      {items.map((item) => (
        <li key={item.slot}>
          <button
            type="button"
            aria-pressed={item === selected}
            onClick={() => {
              onSelect(item.slot);
            }}
          >
            <strong>{item.slot}</strong>
            <span className="muted">{item.title}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

export { ItemList };
