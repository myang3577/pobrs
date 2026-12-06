// Slot positions of the equipment grid. The grid has four columns, like the PoB item tab.

import type { Game } from "../../../backend/types";

interface DollCell {
  readonly slot: string;
  /** 1-based grid column. */
  readonly column: number;
  /** 1-based grid row. */
  readonly row: number;
}

const POE1_DOLL_CELLS: readonly DollCell[] = [
  { column: 1, row: 1, slot: "Weapon 1" },
  { column: 2, row: 1, slot: "Helmet" },
  { column: 3, row: 1, slot: "Amulet" },
  { column: 4, row: 1, slot: "Weapon 2" },
  { column: 1, row: 2, slot: "Ring 1" },
  { column: 2, row: 2, slot: "Body Armour" },
  { column: 3, row: 2, slot: "Ring 2" },
  { column: 1, row: 3, slot: "Gloves" },
  { column: 2, row: 3, slot: "Belt" },
  { column: 3, row: 3, slot: "Boots" },
];

const POE2_DOLL_CELLS: readonly DollCell[] = [
  ...POE1_DOLL_CELLS,
  { column: 4, row: 2, slot: "Ring 3" },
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

const PRIMARY_WEAPON_SLOTS: readonly string[] = ["Weapon 1", "Weapon 2"];
const SWAP_WEAPON_SLOTS: readonly string[] = ["Weapon 1 Swap", "Weapon 2 Swap"];

/** Main equipment grid cells for the game. PoE 2 adds Ring 3. */
function dollCellsForGame(game: Game): readonly DollCell[] {
  if (game === "poe2") {
    return POE2_DOLL_CELLS;
  }
  return POE1_DOLL_CELLS;
}

/** Fixed consumable strip slots for the game: 5 flasks in PoE 1, 2 flasks + 3 charms in PoE 2. */
function consumableSlotsForGame(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_CONSUMABLE_SLOTS;
  }
  return POE1_CONSUMABLE_SLOTS;
}

/** The slot that a cell shows. Weapon set II shows the swap weapons in the weapon cells. */
function cellSlot(slot: string, useSecondWeaponSet: boolean): string {
  if (useSecondWeaponSet && (slot === "Weapon 1" || slot === "Weapon 2")) {
    return `${slot} Swap`;
  }
  return slot;
}

/** The standby weapon slots shown in the weapon swap strip below the main grid. */
function standbyWeaponSlots(useSecondWeaponSet: boolean): readonly string[] {
  if (useSecondWeaponSet) {
    return PRIMARY_WEAPON_SLOTS;
  }
  return SWAP_WEAPON_SLOTS;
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
    dollCellsForGame(game).some((cell) => cell.slot === slot) ||
    SWAP_WEAPON_SLOTS.includes(slot) ||
    consumableSlotsForGame(game).includes(slot)
  );
}

export {
  cellSlot,
  consumableGroupLabel,
  consumableSlotsForGame,
  dollCellsForGame,
  isPlacedSlot,
  standbyWeaponSlots,
};
