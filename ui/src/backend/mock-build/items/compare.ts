// The demo comparison of an item in each slot that it fits.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Builds are read-only data; the rule still flags them.

import type { BuildView, ComparedItem, ItemComparison, StatDelta } from "../../types";
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { equipmentSlots } from "../../../tabs/items/doll/slots/equipment-slots";
import { isMockJewelText } from "../item-pool";
import { parseMockItemCraftState } from "../item-controls";
import { weaponSlotSet } from "../../../header/game-metadata";

interface ItemChangeInput {
  readonly mode: "equip" | "remove";
  readonly rawText: string;
  readonly slot: string;
}

const CONSUMABLE = /^(?:Charm|Flask) /u;

function mockItem(build: BuildView, item: ComparedItem): { id: number | undefined; raw: string } {
  if ("text" in item) {
    return { id: undefined, raw: item.text };
  }
  const raw = build.all_items.find((entry) => entry.id === item.id)?.raw;
  if (raw === undefined) {
    throw new Error(`item ${item.id} not found in the active build`);
  }
  return { id: item.id, raw };
}

function usableSlots(build: BuildView, raw: string): readonly string[] {
  const usable = equipmentSlots(build.game, build);
  return compatibleSlotsForItem({
    baseName: parseMockItemCraftState(build.game, raw).base_name,
    game: build.game,
    isJewel: isMockJewelText(raw),
    raw,
  }).filter((slot) => {
    const weaponSet = weaponSlotSet(slot);
    return usable.includes(slot) && (weaponSet === undefined || weaponSet === build.weapon_set);
  });
}

/** Empty slots come first. `deltasOf` calculates the stat changes of one change. */
function compareMockItem(
  build: BuildView,
  query: { readonly item: ComparedItem; readonly slot: string | null },
  deltasOf: (input: ItemChangeInput) => readonly StatDelta[],
): readonly ItemComparison[] {
  const { id, raw } = mockItem(build, query.item);
  const worn = new Map(build.items.map((entry) => [entry.slot, entry]));
  const slots = usableSlots(build, raw).filter(
    (slot) => query.slot === null || slot === query.slot,
  );
  if (slots.some((slot) => CONSUMABLE.test(slot))) {
    return [{ change: "activate", deltas: [], replaced: null, slot: "" }];
  }
  return [
    ...slots.filter((slot) => !worn.has(slot)),
    ...slots.filter((slot) => worn.has(slot)),
  ].map((slot) => {
    const current = worn.get(slot);
    if (current !== undefined && current.id === id) {
      const deltas = deltasOf({ mode: "remove", rawText: raw, slot });
      return { change: "remove", deltas, replaced: null, slot };
    }
    const [replaced = null] = current?.title.split(" — ") ?? [];
    return {
      change: "equip",
      deltas: deltasOf({ mode: "equip", rawText: raw, slot }),
      replaced,
      slot,
    };
  });
}

export { compareMockItem };
