// Unique items are read-only data; the rule still flags them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CharacterLimits, UniqueFilters } from "./unique-filters";
import type { Game, UniqueItemOption } from "../../../backend/types";
import { filterUniques, leagueOptionsOf, typeOptionsOf } from "./unique-filters";
import type { Changes } from "./use-item-ranking";
import { isEquipSlot } from "./unique-items";
import { useItemRanking } from "./use-item-ranking";
import { useMemo } from "react";

interface UniqueListInput {
  readonly game: Game;
  readonly items: readonly UniqueItemOption[];
  readonly character: CharacterLimits;
  readonly filters: UniqueFilters;
  readonly sortStat: string;
}

interface UniqueList {
  readonly rows: readonly UniqueItemOption[];
  /** Changes of the sort stat by item text. */
  readonly changes: Changes;
  readonly sortError: string;
  readonly sorting: boolean;
  readonly itemTypes: readonly string[];
  readonly leagues: readonly string[];
  /** The slot that the user chose. `null` compares each slot that an item fits. */
  readonly slot: string | null;
}

/** The name without the article, like the list of PoB. */
function sortName({ name }: UniqueItemOption): string {
  return name.replace(/^The /u, "");
}

/** Order of two items by the change of the sort stat. Items without a change are last. */
function byChange(changes: Changes, left: UniqueItemOption, right: UniqueItemOption): number {
  const before = changes.get(left.raw) ?? Number.NEGATIVE_INFINITY;
  const after = changes.get(right.raw) ?? Number.NEGATIVE_INFINITY;
  if (before === after) {
    return sortName(left).localeCompare(sortName(right));
  }
  return after - before;
}

/** The slot that the user chose as the target of the items. */
function targetSlot(game: Game, slot: string): string | null {
  if (isEquipSlot(game, slot)) {
    return slot;
  }
  // oxlint-disable-next-line unicorn/no-null -- The backend takes a null slot.
  return null;
}

/** The filtered and sorted items of the item database. */
function useUniqueList(input: UniqueListInput): UniqueList {
  const { character, filters, game, items, sortStat } = input;
  const matches = useMemo(
    () => filterUniques(items, filters, { ...character, game }),
    [character, filters, game, items],
  );
  const texts = useMemo(() => matches.map((item) => item.raw), [matches]);
  const slot = targetSlot(game, filters.targetSlot);
  const { changes, error } = useItemRanking({ slot, stat: sortStat, texts });
  return {
    changes,
    itemTypes: useMemo(() => typeOptionsOf(items), [items]),
    leagues: useMemo(() => leagueOptionsOf(items), [items]),
    rows: useMemo(
      () => matches.toSorted((left, right) => byChange(changes, left, right)),
      [changes, matches],
    ),
    slot,
    sortError: error,
    sorting: sortStat !== "" && error === "" && texts.some((text) => !changes.has(text)),
  };
}

export { useUniqueList };
