// Multi-slot stat-diff comparison, like the PoB item tooltip: one section per candidate slot.

// ReadonlyMap is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemDiffPreview, StatDelta } from "../../../backend/types";
import { slotsForGame } from "../../../header/game-metadata";

/** One stat-diff section of an item tooltip, such as `Equip in Ring 2 (replacing Ruby Ring)`. */
interface ItemSlotDiff {
  readonly heading: string;
  readonly deltas: readonly StatDelta[];
}

/** Upper bound of compared slots, enough for 5 flasks. */
const MAX_COMPARE_SLOTS = 5;
const TITLE_SEPARATOR = " — ";
const NO_REPLACED: ReadonlyMap<string, string> = new Map();
const FIRST = 0;
const NO_DELTAS = 0;

/** The item name part of an item title such as `Doom Bite — Steel Ring`. */
function itemNameOfTitle(title: string): string {
  return title.split(TITLE_SEPARATOR)[FIRST] ?? title;
}

function equipHeading(slot: string, replaced: string | undefined): string {
  if (replaced === undefined) {
    return `Equip in ${slot}`;
  }
  return `Equip in ${slot} (replacing ${replaced})`;
}

/**
 * Diff sections for equip previews. `replaced` maps a slot to the title of its equipped item.
 */
function equipDiffSections(
  previews: readonly ItemDiffPreview[],
  replaced: ReadonlyMap<string, string> = NO_REPLACED,
): readonly ItemSlotDiff[] {
  return previews.map((preview) => {
    const title = replaced.get(preview.slot);
    if (title === undefined) {
      return { deltas: preview.deltas, heading: equipHeading(preview.slot, title) };
    }
    return { deltas: preview.deltas, heading: equipHeading(preview.slot, itemNameOfTitle(title)) };
  });
}

/** Titles of equipped items keyed by slot, for `(replacing …)` diff headings. */
function equippedTitlesBySlot(
  items: readonly { readonly slot: string; readonly title: string }[] | undefined,
): ReadonlyMap<string, string> {
  if (items === undefined || items.length === NO_DELTAS) {
    return NO_REPLACED;
  }
  return new Map(items.map((item) => [item.slot, item.title]));
}

/** The slot family: `Ring 2` is in `Ring`, `Weapon 1 Swap` is in `Weapon`, `Belt` is in `Belt`. */
function slotFamily(slot: string): string {
  return slot.replace(/ \d+(?: Swap)?$/u, "");
}

/** Whether `slot` belongs to the inactive weapon set. */
function isInactiveWeaponSlot(slot: string, useSecondWeaponSet = false): boolean {
  if (useSecondWeaponSet) {
    return slot === "Weapon 1" || slot === "Weapon 2";
  }
  return slot.endsWith(" Swap");
}

/** Slots that PoB hides by default: the inactive weapon set and the optional third ring. */
function isOptionalCompareSlot(slot: string, useSecondWeaponSet = false): boolean {
  return isInactiveWeaponSlot(slot, useSecondWeaponSet) || slot === "Ring 3";
}

function activeDefaultSlot(defaultSlot: string, useSecondWeaponSet: boolean): string {
  if (useSecondWeaponSet && (defaultSlot === "Weapon 1" || defaultSlot === "Weapon 2")) {
    return `${defaultSlot} Swap`;
  }
  return defaultSlot;
}

interface CompareSlotsQuery {
  readonly accepts: (slot: string) => boolean;
  readonly defaultSlot: string | null;
  readonly game: Game;
  readonly useSecondWeaponSet?: boolean | undefined;
}

/**
 * Slots to compare for a catalog item: its active default slot and the other shown slots of the
 * same family that accept it, such as both rings, all flasks, or both active weapons.
 */
function pickerCompareSlots(query: CompareSlotsQuery): readonly string[] {
  if (query.defaultSlot === null) {
    return [];
  }
  const useSwap = query.useSecondWeaponSet ?? false;
  const primary = activeDefaultSlot(query.defaultSlot, useSwap);
  const family = slotFamily(primary);
  const siblings = slotsForGame(query.game).filter(
    (slot) =>
      slot !== primary &&
      slotFamily(slot) === family &&
      !isOptionalCompareSlot(slot, useSwap) &&
      query.accepts(slot),
  );
  return [primary, ...siblings].slice(FIRST, MAX_COMPARE_SLOTS);
}

/** Whether any section of `diffs` has a stat change to show. */
function hasDiffs(diffs: readonly ItemSlotDiff[] | undefined): diffs is readonly ItemSlotDiff[] {
  return diffs !== undefined && diffs.some((diff) => diff.deltas.length > NO_DELTAS);
}

export {
  MAX_COMPARE_SLOTS,
  equipDiffSections,
  equippedTitlesBySlot,
  hasDiffs,
  isInactiveWeaponSlot,
  isOptionalCompareSlot,
  pickerCompareSlots,
};
export { useShownDiff } from "../../../shared/diff-visibility";
export type { ItemSlotDiff };
