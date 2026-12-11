import type { BaseItemOption, Game, ItemCraftPatch } from "../../../backend/types";
import { catalogItemMatchesSlot } from "../uniques/unique-items";
import { pickerCompareSlots } from "../card/slot-diff";

// Upstream crafting offers no Unique: a blank unique has no mods.
type Rarity = "Magic" | "Normal" | "Rare";

const RARITIES: readonly Rarity[] = ["Rare", "Magic", "Normal"];

/** All item types of the bases, sorted and without duplicates. */
function itemTypesOf(bases: readonly BaseItemOption[]): readonly string[] {
  return [...new Set(bases.map((base) => base.item_type))].toSorted();
}

/** The bases whose name or item type contains the query, in an item type if one is given. */
function filterBases(
  bases: readonly BaseItemOption[],
  query: string,
  itemType: string,
): readonly BaseItemOption[] {
  const needle = query.trim().toLowerCase();
  return bases.filter(
    (base) =>
      (itemType === "" || base.item_type === itemType) &&
      (needle === "" ||
        base.label.toLowerCase().includes(needle) ||
        base.item_type.toLowerCase().includes(needle)),
  );
}

/**
 * The item text of a new item of the base, with its implicit modifiers. Items without a slot, such
 * as jewels, get no quality.
 */
function itemTemplate(base: BaseItemOption, rarity: Rarity): string {
  const lines = [`Rarity: ${rarity.toUpperCase()}`];
  if (rarity === "Rare") {
    lines.push("New Item");
  }
  lines.push(base.name);
  if (base.base_type_id !== null) {
    lines.push(`Base Type Id: ${base.base_type_id}`);
  }
  if (base.default_slot !== null) {
    lines.push("Quality: 20");
  }
  lines.push(...base.lines);
  return lines.join("\n");
}

/** The crafting update that swaps an item to the base. */
function baseSwapPatch(base: BaseItemOption): ItemCraftPatch {
  if (base.base_type_id === null) {
    return { base_name: base.name };
  }
  return { base_name: base.name, base_type_id: base.base_type_id };
}

/** Slots to compare for a hovered base: its active default slot and matching sibling slots. */
function baseCompareSlots(
  target: {
    readonly game: Game;
    readonly slots: readonly string[];
    readonly useSecondWeaponSet: boolean;
  },
  base: BaseItemOption,
): readonly string[] {
  const item = { base_name: base.name, item_type: base.item_type };
  return pickerCompareSlots({
    accepts: (slot) => catalogItemMatchesSlot(target.game, slot, item),
    defaultSlot: base.default_slot,
    slots: target.slots,
    useSecondWeaponSet: target.useSecondWeaponSet,
  });
}

export { RARITIES, baseCompareSlots, baseSwapPatch, filterBases, itemTemplate, itemTypesOf };
export type { Rarity };
