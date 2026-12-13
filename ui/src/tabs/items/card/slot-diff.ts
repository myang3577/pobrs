// Multi-slot stat-diff comparison, like the PoB item tooltip: one section per candidate slot.

// ReadonlyMap is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemComparison, ItemDiffPreview, StatDelta } from "../../../backend/types";
import { weaponSlotSet } from "../../../header/game-metadata";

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

const CHANGE_HEADINGS: Readonly<Record<ItemComparison["change"], string>> = {
  activate: "Activate",
  deactivate: "Deactivate",
  equip: "Equip in",
  remove: "Remove from",
};

function comparisonHeading({ change, replaced, slot }: ItemComparison): string {
  const heading = `${CHANGE_HEADINGS[change]} ${slot}`.trim();
  if (replaced === null) {
    return heading;
  }
  return `${heading} (replacing ${replaced})`;
}

/** Diff sections of the changes of an item. */
function comparisonSections(comparisons: readonly ItemComparison[]): readonly ItemSlotDiff[] {
  return comparisons.map((comparison) => ({
    deltas: comparison.deltas,
    heading: comparisonHeading(comparison),
  }));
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

const WEAPON_SET_1 = 1;

/** Whether `slot` belongs to an inactive weapon set. */
function isInactiveWeaponSlot(slot: string, weaponSet = WEAPON_SET_1): boolean {
  const slotSet = weaponSlotSet(slot);
  return slotSet !== undefined && slotSet !== weaponSet;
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
  comparisonSections,
};
export { useShownDiff } from "../../../shared/diff-visibility/diff-visibility";
export type { ItemSlotDiff };
