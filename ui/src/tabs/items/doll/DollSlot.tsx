// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CSSProperties, JSX } from "react";
import { allowItemDrop, takeDraggedItem } from "../pool/list/item-drag";
import type { DraggedItem } from "../pool/list/item-drag";
import type { ItemView } from "../../../backend/types";
import { SlotIcon } from "../../../assets/ui-art/SlotIcon";
import { itemRarity } from "../card/item-display";

interface DollSlotProps {
  readonly slot: string;
  /** The equipped item. An empty slot shows as a dashed button that selects the slot. */
  readonly item: ItemView | undefined;
  readonly selected: boolean;
  /** Whether the item is a disabled flask or charm. The slot shows dimmed then. */
  readonly inactive?: boolean | undefined;
  readonly style: CSSProperties;
  readonly onSelect: (slot: string) => void;
  /** Called on hover or keyboard focus. */
  readonly onPreview: (item: ItemView) => void;
  /** Called when the pointer or the focus leaves the slot. */
  readonly onPreviewEnd: () => void;
  /** Equips a pool item that the user drops on the slot. */
  readonly onDropItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
}

/** Drop handlers that equip a dragged pool item that fits `slot`. */
function dropHandlers(
  slot: string,
  onDropItem: DollSlotProps["onDropItem"],
): Pick<JSX.IntrinsicElements["button"], "onDragOver" | "onDrop"> {
  function fits(item: DraggedItem): boolean {
    return onDropItem !== undefined && item.slots.includes(slot);
  }
  return {
    onDragOver: (event) => {
      allowItemDrop(event, fits);
    },
    onDrop: (event) => {
      const item = takeDraggedItem(event, fits);
      if (item !== undefined) {
        void onDropItem?.(item.id, slot);
      }
    },
  };
}

function inactiveClass(inactive: boolean): string {
  if (inactive) {
    return " doll-slot-inactive";
  }
  return "";
}

/** A slot of the equipment grid: a button colored by item rarity, or an empty slot button. */
function DollSlot({
  slot,
  item,
  selected,
  inactive = false,
  style,
  onSelect,
  onPreview,
  onPreviewEnd,
  onDropItem,
}: DollSlotProps): JSX.Element {
  const drop = dropHandlers(slot, onDropItem);
  if (item === undefined) {
    return (
      <button
        type="button"
        className="doll-slot doll-slot-empty"
        style={style}
        aria-label={`${slot}: empty`}
        aria-pressed={selected}
        {...drop}
        onClick={() => {
          onSelect(slot);
        }}
      >
        <span className="doll-slot-header">
          <SlotIcon slot={slot} />
          <span className="doll-slot-name">{slot}</span>
        </span>
      </button>
    );
  }
  // The item card styles define the rarity colors.
  const rarityClass = `item-card-${itemRarity(item.raw).toLowerCase()}`;
  return (
    <button
      type="button"
      className={`doll-slot ${rarityClass}${inactiveClass(inactive)}`}
      style={style}
      aria-label={`${slot}: ${item.title}`}
      aria-pressed={selected}
      {...drop}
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
      <span className="doll-slot-header">
        <SlotIcon slot={slot} item={item} />
        <span className="doll-slot-name">{slot}</span>
      </span>
      <span className="doll-slot-title">{item.title}</span>
    </button>
  );
}

export { DollSlot };
