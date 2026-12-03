// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CSSProperties, JSX } from "react";
import type { ItemView } from "../../../backend/types";
import { itemRarity } from "../card/item-display";

interface DollSlotProps {
  readonly slot: string;
  /** The equipped item. An empty slot shows as a dashed cell. */
  readonly item: ItemView | undefined;
  readonly selected: boolean;
  readonly style: CSSProperties;
  readonly onSelect: (slot: string) => void;
  /** Called on hover or keyboard focus. */
  readonly onPreview: (item: ItemView) => void;
  /** Called when the pointer or the focus leaves the slot. */
  readonly onPreviewEnd: () => void;
}

/** A slot of the equipment grid: a button colored by item rarity, or an empty cell. */
function DollSlot({
  slot,
  item,
  selected,
  style,
  onSelect,
  onPreview,
  onPreviewEnd,
}: DollSlotProps): JSX.Element {
  if (item === undefined) {
    return (
      <div className="doll-slot doll-slot-empty" style={style}>
        <span className="doll-slot-name">{slot}</span>
      </div>
    );
  }
  // The item card styles define the rarity colors.
  const rarityClass = `item-card-${itemRarity(item.raw).toLowerCase()}`;
  return (
    <button
      type="button"
      className={`doll-slot ${rarityClass}`}
      style={style}
      aria-label={`${slot}: ${item.title}`}
      aria-pressed={selected}
      onClick={() => {
        onSelect(slot);
      }}
      onMouseEnter={() => {
        onPreview(item);
      }}
      onMouseLeave={onPreviewEnd}
      onFocus={() => {
        onPreview(item);
      }}
      onBlur={onPreviewEnd}
    >
      <span className="doll-slot-name">{slot}</span>
      <span className="doll-slot-title">{item.title}</span>
    </button>
  );
}

export { DollSlot };
