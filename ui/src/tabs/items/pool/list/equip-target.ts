// Upstream Ctrl+Click (with optional Shift -> second slot) slot targeting for item lists and DBs
// (`ItemListControl.lua:306-328`, `ItemDBControl.lua:358-381`).

const SECOND_WEAPON_SET = 2;
const THIRD_WEAPON_SET = 3;

function redirectWeaponSet(slot: string, weaponSet: number): string {
  if (slot !== "Weapon 1" && slot !== "Weapon 2") {
    return slot;
  }
  if (weaponSet === SECOND_WEAPON_SET) {
    return `${slot} Swap`;
  }
  if (weaponSet === THIRD_WEAPON_SET) {
    return `${slot} Set 3`;
  }
  return slot;
}

function applyShiftAlternate(
  slot: string,
  shiftKey: boolean,
  isValidSlot: (slot: string) => boolean,
): string {
  if (!shiftKey) {
    return slot;
  }
  const alt = slot.replace("1", "2");
  if (alt !== slot && isValidSlot(alt)) {
    return alt;
  }
  return slot;
}

/**
 * Resolves the slot targeted by Ctrl+Click (and Ctrl+Shift+Click for the second slot) on an item
 * whose primary slot is `primarySlot`. Returns `undefined` when no valid slot accepts the item.
 */
function resolveCtrlClickSlot(options: {
  readonly primarySlot: string | null | undefined;
  readonly weaponSet: number;
  readonly shiftKey: boolean;
  readonly isValidSlot: (slot: string) => boolean;
}): string | undefined {
  const { primarySlot, weaponSet, shiftKey, isValidSlot } = options;
  if (primarySlot === null || primarySlot === undefined || primarySlot === "") {
    return undefined;
  }
  const redirected = redirectWeaponSet(primarySlot, weaponSet);
  const slot = applyShiftAlternate(redirected, shiftKey, isValidSlot);
  if (!isValidSlot(slot)) {
    return undefined;
  }
  return slot;
}

/** Whether a mouse click is an upstream Ctrl+Click (or Cmd+Click on macOS), with optional Shift. */
function isCtrlEquipClick(event: {
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
}): boolean {
  return (event.ctrlKey || event.metaKey) && !event.altKey;
}

export { isCtrlEquipClick, resolveCtrlClickSlot };
