// Tauri payloads use null for missing default slots; slot counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { Game, ItemRankStat, UniqueItemOption } from "../../../backend/types";
import { pickerCompareSlots } from "../card/slot-diff";
import { slotsForGame } from "../../../header/game-metadata";

const ITEM_RANK_STATS: readonly ItemRankStat[] = ["combined_dps", "full_dps", "life", "es", "ehp"];

const ITEM_RANK_STAT_LABELS: Readonly<Record<ItemRankStat, string>> = {
  combined_dps: "Combined DPS",
  ehp: "EHP",
  es: "ES",
  full_dps: "Full DPS",
  life: "Life",
};

const TWO_HANDED_TYPES = new Set([
  "Bow",
  "Crossbow",
  "Fishing Rod",
  "Staff",
  "Talisman",
  "Warstaff",
]);

const ONE_HANDED_TYPES = new Set([
  "Claw",
  "Dagger",
  "Flail",
  "Rune Dagger",
  "Sceptre",
  "Spear",
  "TrapTool",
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

function matchesPrefixSlot(game: Game, normalized: string, unique: CatalogSlotItem): boolean {
  if (normalized.startsWith("Ring ")) {
    return unique.item_type === "Ring";
  }
  if (normalized.startsWith("Graft ")) {
    return unique.item_type === "Graft";
  }
  if (normalized.startsWith("Flask ")) {
    return matchesFlaskSlot(game, normalized, unique);
  }
  if (normalized.startsWith("Charm ")) {
    return unique.item_type === "Charm";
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
  const normalized = slot.replace(/ Swap$/u, "");
  if (normalized === "Weapon 1" || normalized === "Weapon 2") {
    return matchesWeaponSlot(game, normalized, unique.item_type);
  }
  return matchesPrefixSlot(game, normalized, unique);
}

/** All item types of the uniques, sorted and without duplicates. */
function uniqueTypesOf(uniques: readonly UniqueItemOption[]): readonly string[] {
  return [...new Set(uniques.map((unique) => unique.item_type))].toSorted();
}

interface UniqueFilter {
  readonly game?: Game | undefined;
  readonly itemType: string;
  readonly query: string;
  readonly slot?: string | undefined;
}

/** The uniques matching query, item type, and optional target slot. */
function filterUniques(
  uniques: readonly UniqueItemOption[],
  filter: UniqueFilter,
): readonly UniqueItemOption[] {
  const needle = filter.query.trim().toLowerCase();
  const { game, itemType, slot = "" } = filter;
  return uniques.filter(
    (unique) =>
      (game === undefined || catalogItemMatchesSlot(game, slot, unique)) &&
      (itemType === "" || unique.item_type === itemType) &&
      (needle === "" ||
        unique.name.toLowerCase().includes(needle) ||
        unique.base_name.toLowerCase().includes(needle) ||
        unique.item_type.toLowerCase().includes(needle) ||
        unique.raw.toLowerCase().includes(needle)),
  );
}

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

/** The fields of a unique that pick its comparison slots. */
type UniqueSlotSource = Pick<UniqueItemOption, "base_name" | "default_slot" | "item_type">;

interface UniqueCompareTarget {
  readonly targetSlot: string;
  readonly useSecondWeaponSet?: boolean | undefined;
}

function unpackCompareTarget(target: string | UniqueCompareTarget): {
  readonly targetSlot: string;
  readonly useSecondWeaponSet: boolean;
} {
  if (typeof target === "string") {
    return { targetSlot: target, useSecondWeaponSet: false };
  }
  return {
    targetSlot: target.targetSlot,
    useSecondWeaponSet: target.useSecondWeaponSet ?? false,
  };
}

/**
 * Slots to compare for a previewed unique: the target slot override, else the active default slot
 * and its sibling slots, such as both rings or both active weapons.
 */
function uniqueCompareSlots(
  game: Game,
  target: string | UniqueCompareTarget,
  unique: UniqueSlotSource | undefined,
): readonly string[] {
  if (unique === undefined) {
    return [];
  }
  const { targetSlot, useSecondWeaponSet } = unpackCompareTarget(target);
  const slot = effectiveUniqueSlot(game, targetSlot, unique.default_slot);
  if (slot === null) {
    return [];
  }
  if (isEquipSlot(game, targetSlot)) {
    return [slot];
  }
  return pickerCompareSlots({
    accepts: (candidate) => catalogItemMatchesSlot(game, candidate, unique),
    defaultSlot: slot,
    game,
    useSecondWeaponSet,
  });
}

/** Infers the ranking target slot from an explicit override or a single-slot match set. */
function inferUniqueRankSlot(
  game: Game,
  targetSlot: string,
  matches: readonly UniqueItemOption[],
): string | undefined {
  if (isEquipSlot(game, targetSlot)) {
    return targetSlot;
  }
  if (targetSlot === "Jewel") {
    return undefined;
  }
  const uniqueSlots = new Set(
    matches.map((entry) => entry.default_slot).filter((slot): slot is string => slot !== null),
  );
  if (uniqueSlots.size === 1) {
    return [...uniqueSlots][0];
  }
  return undefined;
}

export {
  ITEM_RANK_STATS,
  ITEM_RANK_STAT_LABELS,
  catalogItemMatchesSlot,
  effectiveUniqueSlot,
  filterUniques,
  inferUniqueRankSlot,
  uniqueCompareSlots,
  uniqueTypesOf,
};
