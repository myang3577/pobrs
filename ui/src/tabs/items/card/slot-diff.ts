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

/** The slot family: `Ring 2` is in `Ring`, `Flask 4` is in `Flask`, `Belt` is in `Belt`. */
function slotFamily(slot: string): string {
  return slot.replace(/ \d+$/u, "");
}

/** Slots that PoB hides by default: the inactive weapon set and the optional third ring. */
function isOptionalCompareSlot(slot: string): boolean {
  return slot.endsWith(" Swap") || slot === "Ring 3";
}

/**
 * Slots to compare for a catalog item: its default slot and the other shown slots of the same
 * family that accept it, such as both rings, all flasks, or both weapons for a one-handed weapon.
 */
function pickerCompareSlots(
  game: Game,
  defaultSlot: string | null,
  accepts: (slot: string) => boolean,
): readonly string[] {
  if (defaultSlot === null) {
    return [];
  }
  const family = slotFamily(defaultSlot);
  const siblings = slotsForGame(game).filter(
    (slot) =>
      slot !== defaultSlot &&
      slotFamily(slot) === family &&
      !isOptionalCompareSlot(slot) &&
      accepts(slot),
  );
  return [defaultSlot, ...siblings].slice(FIRST, MAX_COMPARE_SLOTS);
}

/** Whether any section of `diffs` has a stat change to show. */
function hasDiffs(diffs: readonly ItemSlotDiff[] | undefined): diffs is readonly ItemSlotDiff[] {
  return diffs !== undefined && diffs.some((diff) => diff.deltas.length > NO_DELTAS);
}

export {
  MAX_COMPARE_SLOTS,
  equipDiffSections,
  hasDiffs,
  isOptionalCompareSlot,
  pickerCompareSlots,
};
export type { ItemSlotDiff };
