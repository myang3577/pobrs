// The equipment slot whose item the Items tab edits.

import type { BuildView, Game } from "../../../backend/types";
import { equipmentRows } from "./slot-order";
import { equipmentSlots } from "./equipment-slots";

const FIRST_WEAPON_SET = 1;
const FIRST_SLOT = 0;

/** `slot` when the build can use it. */
function selectableSlot(slot: string, slots: readonly string[]): string | undefined {
  if (slots.includes(slot)) {
    return slot;
  }
  return undefined;
}

/**
 * The items that the build can wear and the slot whose item the editor shows: the chosen slot when
 * it shows, else the first shown slot that holds an item, else the first shown slot.
 */
function selectedSlotState(
  build: BuildView | undefined,
  slot: string,
  game: Game,
): {
  readonly equipmentSlots: readonly string[];
  readonly allItems: BuildView["all_items"];
  readonly items: BuildView["items"];
  readonly selected: BuildView["items"][number] | undefined;
  readonly selectedBuildItem: BuildView["all_items"][number] | undefined;
} {
  const slots = equipmentSlots(game, build);
  // An item in a slot that the build cannot use stays in the build, and the list of all items shows
  // It.
  const items = (build?.items ?? []).filter(
    (item) => selectableSlot(item.slot, slots) !== undefined,
  );
  const allItems = build?.all_items ?? [];
  const shown = equipmentRows(game, slots, build?.weapon_set ?? FIRST_WEAPON_SET).map(
    (row) => row.slot,
  );
  const firstEquipped = items.find((item) => shown.includes(item.slot));
  const selectedSlot =
    selectableSlot(slot, shown) ?? firstEquipped?.slot ?? shown.at(FIRST_SLOT) ?? "";
  const selected = items.find((item) => item.slot === selectedSlot);
  const selectedBuildItem = allItems.find((entry) => entry.id === selected?.id);
  return {
    allItems,
    equipmentSlots: slots,
    items,
    selected,
    selectedBuildItem,
  };
}

export { selectedSlotState };
