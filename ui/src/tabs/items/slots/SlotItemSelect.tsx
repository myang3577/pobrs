// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, ItemView } from "../../../backend/types";
import type { JSX, ReactNode } from "react";
import { allowItemDrop, takeDraggedItem } from "../pool/list/item-drag";
import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../card/clipboard/item-clipboard";
import type { DraggedItem } from "../pool/list/item-drag";
import type { SlotChoice } from "./SlotSelectRow";
import { SlotItemTooltip } from "./SlotItemTooltip";
import { SlotSelectRow } from "./SlotSelectRow";
import { catalogItemMatchesSlot } from "../uniques/unique-items";
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { parseItemDisplay } from "../card/item-display";
import { useOpenKey } from "./use-open-key";
import { useState } from "react";

interface SlotItemSelectProps {
  readonly slot: string;
  readonly label: string;
  readonly allItems: readonly BuildItemView[];
  /** Items in the jewel sockets of the passive tree. */
  readonly socketedIds: ReadonlySet<number>;
  readonly item: ItemView | undefined;
  readonly before?: ReactNode;
  readonly after?: ReactNode;
  /** Shows a copy of the item of the slot as the display item (the E key over the slot). */
  readonly onOpenItem: (itemId: number) => void;
  readonly onEquip: (itemId: number, slot: string) => Promise<boolean>;
  readonly onEquipCustom?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onUnequip: (slot: string) => Promise<boolean>;
}

/** "None" is not in the list: `SlotSelectRow` adds it. Items worn elsewhere get "(equipped)". */
function slotChoices(
  slot: string,
  allItems: readonly BuildItemView[],
  { item, socketedIds }: Pick<SlotItemSelectProps, "item" | "socketedIds">,
): readonly SlotChoice[] {
  return allItems
    .filter((choice) => choice.id === item?.id || choice.compatible_slots.includes(slot))
    .map(({ equipped_slot, id, title }) => {
      const wornElsewhere = id !== item?.id && (equipped_slot !== null || socketedIds.has(id));
      if (wornElsewhere) {
        return { id, title: `${title} (equipped)` };
      }
      return { id, title };
    });
}

/** The text of the hovered item, which the copy shortcut copies. */
function hoveredText(hovered: boolean, item: ItemView | undefined): string | undefined {
  if (hovered) {
    return item?.raw;
  }
  return undefined;
}

function draggedItemFitsSlot(slot: string, dragged: DraggedItem, canEquipCustom: boolean): boolean {
  if (dragged.kind === "pool") {
    return dragged.slots.includes(slot);
  }
  if (!canEquipCustom) {
    return false;
  }
  if (dragged.kind === "catalog") {
    return catalogItemMatchesSlot(dragged.game, slot, {
      base_name: dragged.baseName,
      default_slot: dragged.defaultSlot,
      item_type: dragged.itemType,
    });
  }
  const { baseType, name } = parseItemDisplay(dragged.raw);
  const baseName = baseType ?? name;
  return compatibleSlotsForItem({
    baseName,
    game: dragged.game,
    isJewel: /\bjewel\b/iu.test(baseName),
    raw: dragged.raw,
  }).includes(slot);
}

/** The labelled item drop-down of one equipment slot, with the card of its item on hover. */
function SlotItemSelect({
  slot,
  label,
  allItems,
  socketedIds,
  item,
  before,
  after,
  onOpenItem,
  onEquip,
  onEquipCustom,
  onUnequip,
}: SlotItemSelectProps): JSX.Element {
  const [hovered, setHovered] = useState(false);
  useHoveredItemCleanup(hoveredText(hovered, item));
  useOpenKey(hovered, item?.id, onOpenItem);

  function change(value: string): void {
    if (value === "") {
      void onUnequip(slot);
    } else {
      void onEquip(Number(value), slot);
    }
  }
  function fits(dragged: DraggedItem): boolean {
    return draggedItemFitsSlot(slot, dragged, onEquipCustom !== undefined);
  }
  function hover(entered: boolean): void {
    setHovered(entered);
    if (item === undefined) {
      return;
    }
    if (entered) {
      setHoveredItemText(item.raw);
    } else {
      clearHoveredItemText(item.raw);
    }
  }

  return (
    <div
      className="slot-row"
      onMouseEnter={() => {
        hover(true);
      }}
      onMouseLeave={() => {
        hover(false);
      }}
      onDragOver={(event) => {
        allowItemDrop(event, fits);
      }}
      onDrop={(event) => {
        const dragged = takeDraggedItem(event, fits);
        if (dragged === undefined) {
          return;
        }
        if (dragged.kind === "pool") {
          change(String(dragged.id));
        } else {
          void onEquipCustom?.(slot, dragged.raw);
        }
      }}
    >
      <SlotSelectRow
        label={label}
        name={`Item in ${slot}`}
        itemId={item?.id}
        items={slotChoices(slot, allItems, { item, socketedIds })}
        before={before}
        after={after}
        onChange={change}
      />
      {hovered && item !== undefined && <SlotItemTooltip item={item} />}
    </div>
  );
}

export { SlotItemSelect };
