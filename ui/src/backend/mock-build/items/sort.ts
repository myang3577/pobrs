// Mock persistent item list sorting matching upstream `ItemsTabClass:SortItemList`.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildItemView, BuildView } from "../../types";
import { slotsForGame } from "../../../header/game-metadata";

const UNLISTED = Number.MAX_SAFE_INTEGER;
const NOT_FOUND = -1;

interface SortContext {
  readonly build: BuildView;
  readonly slots: readonly string[];
}

function slotRank(slots: readonly string[], slot: string | null | undefined): number {
  if (slot === null || slot === undefined) {
    return UNLISTED;
  }
  const index = slots.indexOf(slot);
  if (index === NOT_FOUND) {
    return UNLISTED;
  }
  return index;
}

function setRank(sets: BuildView["item_sets"], setId: number): number {
  const index = sets.findIndex((set) => set.id === setId);
  if (index === NOT_FOUND) {
    return UNLISTED;
  }
  return index + 1;
}

function equippedRank(ctx: SortContext, item: BuildItemView): readonly [number, number] {
  if (item.equipped_slot !== null) {
    return [slotRank(ctx.slots, item.equipped_slot), 0];
  }
  const [otherSet] = item.used_in_sets;
  if (otherSet !== undefined) {
    return [slotRank(ctx.slots, item.compatible_slots[0]), setRank(ctx.build.item_sets, otherSet)];
  }
  return [UNLISTED, UNLISTED];
}

function compareBuildItems(ctx: SortContext, left: BuildItemView, right: BuildItemView): number {
  const primDiff =
    slotRank(ctx.slots, left.compatible_slots[0]) - slotRank(ctx.slots, right.compatible_slots[0]);
  if (primDiff !== 0) {
    return primDiff;
  }
  const [leftEqSlot, leftEqSet] = equippedRank(ctx, left);
  const [rightEqSlot, rightEqSet] = equippedRank(ctx, right);
  if (leftEqSlot !== rightEqSlot) {
    return leftEqSlot - rightEqSlot;
  }
  if (leftEqSet !== rightEqSet) {
    return leftEqSet - rightEqSet;
  }
  return left.title.localeCompare(right.title);
}

/** Sorts `build.all_items` by primary slot, equipped status/slot/set, and item title. */
function sortBuildItems(build: BuildView): readonly BuildItemView[] {
  const ctx: SortContext = { build, slots: slotsForGame(build.game) };
  return build.all_items.toSorted((left, right) => compareBuildItems(ctx, left, right));
}

export { sortBuildItems };
