import type { BaseItemOption, Game } from "../../../backend/types";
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
        base.name.toLowerCase().includes(needle) ||
        base.item_type.toLowerCase().includes(needle)),
  );
}

/**
 * The item text of a new item of the base. Items without a slot, such as jewels, get no
 * quality.
 */
function itemTemplate(base: BaseItemOption, rarity: Rarity): string {
  const lines = [`Rarity: ${rarity.toUpperCase()}`];
  if (rarity === "Rare") {
    lines.push("New Item");
  }
  lines.push(base.name);
  if (base.default_slot !== null) {
    lines.push("Quality: 20");
  }
  return lines.join("\n");
}

/** Slots to compare for a hovered base: its active default slot and matching sibling slots. */
function baseCompareSlots(
  game: Game,
  base: BaseItemOption,
  useSecondWeaponSet = false,
): readonly string[] {
  const item = { base_name: base.name, item_type: base.item_type };
  return pickerCompareSlots({
    accepts: (slot) => catalogItemMatchesSlot(game, slot, item),
    defaultSlot: base.default_slot,
    game,
    useSecondWeaponSet,
  });
}

export { RARITIES, baseCompareSlots, filterBases, itemTemplate, itemTypesOf };
export type { Rarity };
