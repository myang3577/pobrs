// Slot positions of the equipment grid. The grid has four columns, like the PoB item tab.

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
  { column: 1, row: 3, slot: "Gloves" },
  { column: 2, row: 3, slot: "Belt" },
  { column: 3, row: 3, slot: "Boots" },
];

const SWAP_SLOTS: ReadonlySet<string> = new Set(["Weapon 1 Swap", "Weapon 2 Swap"]);

/** The slot that a cell shows. Weapon set II shows the swap weapons in the weapon cells. */
function cellSlot(slot: string, useSecondWeaponSet: boolean): string {
  if (useSecondWeaponSet && (slot === "Weapon 1" || slot === "Weapon 2")) {
    return `${slot} Swap`;
  }
  return slot;
}

const CONSUMABLE_SLOT = /^(?:Flask|Charm) \d+$/u;

/** Whether the slot has a fixed cell, is a swap weapon, or is a flask or charm. */
function isPlacedSlot(slot: string): boolean {
  return (
    DOLL_CELLS.some((cell) => cell.slot === slot) ||
    SWAP_SLOTS.has(slot) ||
    CONSUMABLE_SLOT.test(slot)
  );
}

export { CONSUMABLE_SLOT, DOLL_CELLS, cellSlot, isPlacedSlot };
