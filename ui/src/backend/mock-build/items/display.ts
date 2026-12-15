// The demo edits mirror the Rust commands, including their error text; weapon sets are numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildItemView, BuildView, DisplayItemView } from "../../types";
import {
  addItem,
  equipPoolItem,
  isMockJewelText,
  itemNameFromRaw,
  updateItemById,
} from "../item-pool";
import { parseMockItemControls, parseMockItemCraftState } from "../item-controls";
import { compatibleSlotsForItem } from "../../../header/item-slots";

/** ID of the display item in the item edits (`pob_app::DISPLAY_ITEM_ID`). */
const DISPLAY_ITEM_ID = 4_294_967_295;

function requireDisplayItem(build: BuildView): DisplayItemView {
  if (build.display_item === null) {
    throw new Error("display item not found in the active build");
  }
  return build.display_item;
}

function displayItemOf(build: BuildView, raw: string, savedId: number | null): DisplayItemView {
  const trimmed = raw.trim();
  if (trimmed === "") {
    throw new Error("item text is empty");
  }
  const source = build.all_items.find((item) => item.id === savedId);
  return {
    controls: parseMockItemControls(build.game, trimmed),
    craft_state: parseMockItemCraftState(build.game, trimmed),
    equipped_slot: source?.equipped_slot ?? null,
    id: DISPLAY_ITEM_ID,
    raw: trimmed,
    saved_id: source?.id ?? null,
  };
}

/** Shows a copy of build item `itemId`. */
function openBuildItem(build: BuildView, itemId: number): BuildView {
  const source = build.all_items.find((item) => item.id === itemId);
  if (source === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  return { ...build, display_item: displayItemOf(build, source.raw, itemId) };
}

/** Shows the new item `raw`. */
function openItemText(build: BuildView, raw: string): BuildView {
  return { ...build, display_item: displayItemOf(build, raw, null) };
}

/** Replaces the text of the display item. */
function setDisplayItemText(build: BuildView, raw: string): BuildView {
  const display = requireDisplayItem(build);
  return { ...build, display_item: displayItemOf(build, raw, display.saved_id) };
}

/** The build with the display item in its item list, for the edits of items by ID. */
function withDisplayEntry(build: BuildView): BuildView {
  const display = requireDisplayItem(build);
  const entry: BuildItemView = {
    compatible_slots: compatibleSlotsForItem({
      baseName: display.craft_state.base_name,
      game: build.game,
      isJewel: isMockJewelText(display.raw),
      raw: display.raw,
    }),
    controls: display.controls,
    craft_state: display.craft_state,
    equipped_slot: null,
    first_equipped: null,
    id: DISPLAY_ITEM_ID,
    is_jewel: false,
    name: itemNameFromRaw(display.raw),
    raw: display.raw,
    title: display.craft_state.name,
    used_in_sets: [],
  };
  return { ...build, all_items: [...build.all_items, entry] };
}

/** `build` with the display item of `edited`, an edit of `withDisplayEntry(build)`. */
function fromDisplayEntry(build: BuildView, edited: BuildView): BuildView {
  const display = requireDisplayItem(build);
  const entry = edited.all_items.find((item) => item.id === DISPLAY_ITEM_ID);
  if (entry === undefined) {
    return build;
  }
  return { ...build, display_item: displayItemOf(build, entry.raw, display.saved_id) };
}

/** The display item of `build` with the build item that it saves to, as the build has it now. */
function refreshDisplayItem(build: BuildView): BuildView {
  const display = build.display_item;
  if (display === null) {
    return build;
  }
  return { ...build, display_item: displayItemOf(build, display.raw, display.saved_id) };
}

/** Whether `slot` is a slot of the active weapon set, or no weapon slot. */
function inActiveWeaponSet(slot: string, weaponSet: number): boolean {
  if (!slot.startsWith("Weapon ")) {
    return true;
  }
  if (slot.endsWith(" Swap")) {
    return weaponSet === 2;
  }
  if (slot.endsWith(" Set 3")) {
    return weaponSet === 3;
  }
  return weaponSet !== 2 && weaponSet !== 3;
}

/** Writes the display item to the build: over its source, or as a new item in a free slot. */
function saveDisplayItem(build: BuildView): BuildView {
  const display = requireDisplayItem(build);
  if (display.saved_id !== null) {
    return { ...updateItemById(build, display.saved_id, display.raw), display_item: null };
  }
  const added = addItem(build, display.raw);
  const item = added.all_items.at(-1);
  const occupied = new Set(build.items.map((equipped) => equipped.slot));
  const slot = item?.compatible_slots.find(
    (candidate) =>
      added.equipment_slots.includes(candidate) &&
      !occupied.has(candidate) &&
      inActiveWeaponSet(candidate, build.weapon_set),
  );
  if (item === undefined || slot === undefined) {
    return { ...added, display_item: null };
  }
  return { ...equipPoolItem(added, item.id, slot), display_item: null };
}

export {
  DISPLAY_ITEM_ID,
  fromDisplayEntry,
  openBuildItem,
  openItemText,
  refreshDisplayItem,
  saveDisplayItem,
  setDisplayItemText,
  withDisplayEntry,
};
