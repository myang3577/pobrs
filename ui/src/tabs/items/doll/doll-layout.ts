// Slot positions of the equipment grid. The grid has four columns, like the PoB item tab.

// Weapon set numbers 1..=3 and 1-based grid positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game } from "../../../backend/types";

interface DollCell {
  readonly slot: string;
  /** 1-based grid column. */
  readonly column: number;
  /** 1-based grid row. */
  readonly row: number;
}

const DOLL_CELLS: readonly DollCell[] = [
  { column: 1, row: 1, slot: "Weapon 1" },
  { column: 2, row: 1, slot: "Helmet" },
  { column: 3, row: 1, slot: "Amulet" },
  { column: 4, row: 1, slot: "Weapon 2" },
  { column: 1, row: 2, slot: "Ring 1" },
  { column: 2, row: 2, slot: "Body Armour" },
  { column: 3, row: 2, slot: "Ring 2" },
  { column: 4, row: 2, slot: "Ring 3" },
  { column: 1, row: 3, slot: "Gloves" },
  { column: 2, row: 3, slot: "Belt" },
  { column: 3, row: 3, slot: "Boots" },
];

const POE1_CONSUMABLE_SLOTS: readonly string[] = [
  "Flask 1",
  "Flask 2",
  "Flask 3",
  "Flask 4",
  "Flask 5",
];

const POE2_CONSUMABLE_SLOTS: readonly string[] = [
  "Flask 1",
  "Flask 2",
  "Charm 1",
  "Charm 2",
  "Charm 3",
];

const WEAPON_SLOTS_BY_SET: readonly (readonly [string, string])[] = [
  ["Weapon 1", "Weapon 2"],
  ["Weapon 1 Swap", "Weapon 2 Swap"],
  ["Weapon 1 Set 3", "Weapon 2 Set 3"],
];

const EXTRA_WEAPON_SLOTS: ReadonlySet<string> = new Set([
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Weapon 1 Set 3",
  "Weapon 2 Set 3",
]);

/** Fixed consumable strip slots for the game: 5 flasks in PoE 1, 2 flasks + 3 charms in PoE 2. */
function consumableSlotsForGame(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_CONSUMABLE_SLOTS;
  }
  return POE1_CONSUMABLE_SLOTS;
}

/** Suffix appended to `Weapon 1` / `Weapon 2` for `weaponSet` (1..=3). */
function weaponSetSuffix(weaponSet: number): string {
  if (weaponSet === 2) {
    return " Swap";
  }
  if (weaponSet === 3) {
    return " Set 3";
  }
  return "";
}

/** The slot that a cell shows. Weapon sets II and III show their weapons in the weapon cells. */
function cellSlot(slot: string, weaponSet: number): string {
  if (slot === "Weapon 1" || slot === "Weapon 2") {
    return `${slot}${weaponSetSuffix(weaponSet)}`;
  }
  return slot;
}

/** The standby weapon slots shown in the weapon swap strip below the main grid. */
function standbyWeaponSlots(weaponSet: number, weaponSetCount = 2): readonly string[] {
  const count = Math.max(weaponSetCount, weaponSet);
  const result: string[] = [];
  for (let set = 1; set <= count; set += 1) {
    const pair = WEAPON_SLOTS_BY_SET[set - 1];
    if (set !== weaponSet && pair !== undefined) {
      result.push(...pair);
    }
  }
  return result;
}

/** Accessible label for the consumable strip of the game. */
function consumableGroupLabel(game: Game): string {
  if (game === "poe2") {
    return "Flasks and charms";
  }
  return "Flasks";
}

/**
 * Whether the slot is rendered in the game's fixed grid, weapon swap strip, or consumable strip.
 */
function isPlacedSlot(game: Game, slot: string): boolean {
  return (
    DOLL_CELLS.some((cell) => cell.slot === slot) ||
    EXTRA_WEAPON_SLOTS.has(slot) ||
    consumableSlotsForGame(game).includes(slot)
  );
}

export {
  cellSlot,
  consumableGroupLabel,
  consumableSlotsForGame,
  DOLL_CELLS,
  isPlacedSlot,
  standbyWeaponSlots,
};
