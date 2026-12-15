// Order and labels of the equipment slots, as upstream `ItemsTab` lists them.

import type { Game } from "../../../backend/types";
import { parseGearSocketSlot } from "./gear-sockets";
import { slotsForGame } from "../../../header/game-metadata";

const FIRST_WEAPON_SET = 1;
const SECOND_WEAPON_SET = 2;
const THIRD_WEAPON_SET = 3;
/** Suffixes of the weapon slots of weapon sets II and III. */
const WEAPON_SET_SUFFIXES: readonly (readonly [number, string])[] = [
  [SECOND_WEAPON_SET, " Swap"],
  [THIRD_WEAPON_SET, " Set 3"],
];
const WEAPON_SLOTS: ReadonlySet<string> = new Set(["Weapon 1", "Weapon 2"]);
/** The rank of a slot before the rank of its gear sockets. */
const SLOT_ITSELF = 0;
const SAME_PLACE = 0;

interface EquipmentRow {
  readonly slot: string;
  readonly label: string;
}

/** The slot without the weapon set suffix, and the weapon set (1 for other slots). */
function weaponSetSlot(slot: string): { readonly base: string; readonly set: number } {
  for (const [set, suffix] of WEAPON_SET_SUFFIXES) {
    const base = slot.slice(SLOT_ITSELF, slot.length - suffix.length);
    if (slot.endsWith(suffix) && WEAPON_SLOTS.has(base)) {
      return { base, set };
    }
  }
  return { base: slot, set: FIRST_WEAPON_SET };
}

/**
 * Upstream's label of a slot: "Weapon 1" for the first weapon of every weapon set, and
 * "Abyssal #N" or "Jewel #N" for gear sockets.
 */
function slotLabel(slot: string): string {
  const socket = parseGearSocketSlot(slot);
  if (socket === undefined) {
    return weaponSetSlot(slot).base;
  }
  if (slot.includes(" Abyssal Socket ")) {
    return `Abyssal #${socket.index}`;
  }
  return `Jewel #${socket.index}`;
}

/** Sort key of a slot in upstream's `orderedSlots`: base slot, weapon set, then gear socket. */
function slotRank(game: Game, slot: string): readonly number[] {
  const socket = parseGearSocketSlot(slot);
  const { base, set } = weaponSetSlot(socket?.parent ?? slot);
  return [slotsForGame(game).indexOf(base), set, socket?.index ?? SLOT_ITSELF];
}

/** Compares 2 slots by their place in upstream's `orderedSlots`. */
function compareSlots(game: Game, left: string, right: string): number {
  const leftRank = slotRank(game, left);
  const rightRank = slotRank(game, right);
  for (const [at, value] of leftRank.entries()) {
    const other = rightRank[at] ?? value;
    if (value !== other) {
      return value - other;
    }
  }
  return SAME_PLACE;
}

/** The slot rows of the active weapon set, each followed by the gear sockets of its item. */
function equipmentRows(
  game: Game,
  slots: readonly string[],
  weaponSet: number,
): readonly EquipmentRow[] {
  const known = slotsForGame(game);
  return slots
    .filter((slot) => {
      const { base, set } = weaponSetSlot(parseGearSocketSlot(slot)?.parent ?? slot);
      return known.includes(base) && (!WEAPON_SLOTS.has(base) || set === weaponSet);
    })
    .toSorted((left, right) => compareSlots(game, left, right))
    .map((slot) => ({ label: slotLabel(slot), slot }));
}

export { compareSlots, equipmentRows, slotLabel };
