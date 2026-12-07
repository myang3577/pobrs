// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView } from "../../../../backend/types";
import { isItemInUse } from "../pool-slot";
import { itemRarity } from "../../card/item-display";

/** Order of the pool list. `default` keeps the build's item order. */
type PoolSort = "base" | "default" | "name" | "rarity";

const POOL_SORT_OPTIONS: readonly { readonly id: PoolSort; readonly label: string }[] = [
  { id: "default", label: "Default" },
  { id: "name", label: "Name" },
  { id: "base", label: "Base" },
  { id: "rarity", label: "Rarity" },
];

const RARITY_RANK: Readonly<Record<ReturnType<typeof itemRarity>, number>> = {
  MAGIC: 2,
  NORMAL: 3,
  RARE: 1,
  UNIQUE: 0,
};

function byName(left: BuildItemView, right: BuildItemView): number {
  return left.title.localeCompare(right.title);
}

function byBase(left: BuildItemView, right: BuildItemView): number {
  return (
    left.craft_state.base_name.localeCompare(right.craft_state.base_name) || byName(left, right)
  );
}

/** Unique, then rare, magic, and normal items. */
function byRarity(left: BuildItemView, right: BuildItemView): number {
  return (
    RARITY_RANK[itemRarity(left.raw)] - RARITY_RANK[itemRarity(right.raw)] || byName(left, right)
  );
}

const COMPARATORS: Readonly<
  Record<Exclude<PoolSort, "default">, (left: BuildItemView, right: BuildItemView) => number>
> = { base: byBase, name: byName, rarity: byRarity };

/** Pool items in the selected order. */
function sortPoolItems(items: readonly BuildItemView[], sort: PoolSort): readonly BuildItemView[] {
  if (sort === "default") {
    return items;
  }
  return items.toSorted(COMPARATORS[sort]);
}

/**
 * IDs of the items that no item set uses and no tree jewel socket holds, like PoB's
 * `Del Unused`.
 */
function unusedItemIds(
  items: readonly BuildItemView[],
  socketedIds: ReadonlySet<number>,
): readonly number[] {
  return items.filter((item) => !isItemInUse(item, socketedIds)).map((item) => item.id);
}

export { POOL_SORT_OPTIONS, sortPoolItems, unusedItemIds };
export type { PoolSort };
