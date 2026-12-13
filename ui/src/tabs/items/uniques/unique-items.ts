// Tauri payloads use null for missing default slots; slot counts read clearer as literals.
/* oxlint-disable unicorn/no-null */

import type { Game, UniqueItemOption } from "../../../backend/types";
import { slotsForGame } from "../../../header/game-metadata";

const TWO_HANDED_TYPES = new Set([
  "Bow",
  "Crossbow",
  "Fishing Rod",
  "Staff",
  "Talisman",
  "Trap",
  "Warstaff",
]);

const ONE_HANDED_TYPES = new Set([
  "Claw",
  "Dagger",
  "Flail",
  "Rune Dagger",
  "Sceptre",
  "Spear",
  "Wand",
]);

function isTwoHandedType(itemType: string): boolean {
  return itemType.startsWith("Two Hand") || TWO_HANDED_TYPES.has(itemType);
}

function isWeaponType(itemType: string): boolean {
  return (
    isTwoHandedType(itemType) || itemType.startsWith("One Hand") || ONE_HANDED_TYPES.has(itemType)
  );
}

function matchesWeaponSlot(game: Game, normalized: string, itemType: string): boolean {
  if (normalized === "Weapon 1") {
    return isWeaponType(itemType) && !(game === "poe2" && itemType === "Sceptre");
  }
  return (
    itemType === "Shield" ||
    itemType === "Quiver" ||
    itemType === "Focus" ||
    (isWeaponType(itemType) &&
      !isTwoHandedType(itemType) &&
      !(game === "poe2" && itemType === "Spear"))
  );
}

/** The fields of a catalog unique or base item that decide which slots accept it. */
type CatalogSlotItem = Pick<UniqueItemOption, "base_name" | "item_type">;

function matchesFlaskSlot(game: Game, normalized: string, unique: CatalogSlotItem): boolean {
  if (game === "poe2" && normalized === "Flask 1") {
    return unique.item_type === "Flask" && unique.base_name.endsWith("Life Flask");
  }
  if (game === "poe2" && normalized === "Flask 2") {
    return unique.item_type === "Flask" && unique.base_name.endsWith("Mana Flask");
  }
  return unique.item_type === "Flask" || unique.item_type === "Tincture";
}

const PREFIX_SLOT_TYPES: readonly (readonly [prefix: string, itemType: string])[] = [
  ["Ring ", "Ring"],
  ["Graft ", "Graft"],
  ["Charm ", "Charm"],
  ["Prospero's Coin ", "Prospero's Coin"],
];

function matchesPrefixSlot(game: Game, normalized: string, unique: CatalogSlotItem): boolean {
  if (normalized.startsWith("Flask ")) {
    return matchesFlaskSlot(game, normalized, unique);
  }
  const prefixed = PREFIX_SLOT_TYPES.find(([prefix]) => normalized.startsWith(prefix));
  if (prefixed !== undefined) {
    const [, expectedType] = prefixed;
    return unique.item_type === expectedType;
  }
  return unique.item_type === normalized;
}

/** Whether a catalog unique or base can be placed in `slot` (or `"Jewel"` for tree jewels). */
function catalogItemMatchesSlot(game: Game, slot: string, unique: CatalogSlotItem): boolean {
  if (slot === "") {
    return true;
  }
  if (slot === "Jewel") {
    return unique.item_type === "Jewel";
  }
  const normalized = slot.replace(/(?: Swap| Set 3)$/u, "");
  if (normalized === "Weapon 1" || normalized === "Weapon 2") {
    return matchesWeaponSlot(game, normalized, unique.item_type);
  }
  return matchesPrefixSlot(game, normalized, unique);
}

/** Whether `slot` is an equipment slot of the game. */
function isEquipSlot(game: Game, slot: string): boolean {
  return slot !== "" && slotsForGame(game).includes(slot);
}

/** Effective equipment slot for a unique given an optional target slot override. */
function effectiveUniqueSlot(
  game: Game,
  targetSlot: string,
  defaultSlot: string | null,
): string | null {
  if (isEquipSlot(game, targetSlot)) {
    return targetSlot;
  }
  if (targetSlot === "Jewel") {
    return null;
  }
  return defaultSlot;
}

export { catalogItemMatchesSlot, effectiveUniqueSlot, isEquipSlot };
