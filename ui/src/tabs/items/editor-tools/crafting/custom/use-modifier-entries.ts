// The modifiers of the chosen source of "Add Modifier to Item", sorted by the change of a stat.

import type {
  AffixGroupOption,
  AffixQuery,
  AffixSource,
  Game,
  ItemAffixPool,
} from "../../../../../backend/types";
import type { ModifierEntry, ModifierSource, ModifierSourceId } from "./add-modifier";
import { modifierEntries, modifierSources, sourceQuery } from "./add-modifier";
import { useMemo, useState } from "react";
import { useAffixGroups } from "../affix/use-affix-groups";
import { useAffixSort } from "../affix/use-affix-sort";

type AvailableAffixes = (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;

interface ModifierEntriesInput {
  readonly game: Game;
  readonly itemId: number;
  readonly crafted: boolean;
  readonly availableItemAffixes: AvailableAffixes;
  /** The source that the player chose. Else the first source of the item. */
  readonly chosen: ModifierSourceId | undefined;
  readonly sortStat: string;
}

interface ModifierEntries {
  /** The sources of the item. Empty until the affix pool loads. */
  readonly sources: readonly ModifierSource[];
  readonly source: ModifierSourceId | undefined;
  readonly entries: readonly ModifierEntry[];
  readonly error: string;
}

const NO_ENTRIES: readonly ModifierEntry[] = [];
/** The dialog reads the pool once: the build does not change while it is open. */
const NO_REVISION = 0;

/** One group for each tier, so that the stat sort orders the tiers. */
function tierGroups(entries: readonly ModifierEntry[]): readonly AffixGroupOption[] {
  return entries.map(({ group, tier }) => ({ ...group, tiers: [tier] }));
}

/** The tier of a group of one tier. */
function soleTierId(group: AffixGroupOption): string {
  const [tier] = group.tiers;
  return tier?.id ?? "";
}

interface SortedEntriesInput {
  readonly itemId: number;
  readonly source: ModifierSourceId | undefined;
  readonly pool: ItemAffixPool | undefined;
  readonly sortStat: string;
}

/** The modifiers of the source in the pool, sorted by the change of the stat. */
function useSortedEntries({ itemId, source, pool, sortStat }: SortedEntriesInput): {
  readonly entries: readonly ModifierEntry[];
  readonly error: string;
} {
  const entries = useMemo(() => {
    if (source === undefined || source === "custom" || pool === undefined) {
      return NO_ENTRIES;
    }
    return modifierEntries(source, pool.groups);
  }, [pool, source]);
  const groups = useMemo(() => tierGroups(entries), [entries]);
  const sort = useAffixSort(itemId, groups, sortStat);
  const sorted = useMemo(() => {
    const byTier = new Map(entries.map((entry) => [entry.tier.id, entry]));
    return sort.groups.flatMap((group) => byTier.get(soleTierId(group)) ?? []);
  }, [entries, sort.groups]);
  return { entries: sorted, error: sort.error };
}

/** The chosen source, or else the first source. `undefined` until the sources load. */
function shownSource(
  available: readonly AffixSource[] | undefined,
  chosen: ModifierSourceId | undefined,
  sources: readonly ModifierSource[],
): ModifierSourceId | undefined {
  if (available === undefined) {
    return undefined;
  }
  const [first] = sources;
  return chosen ?? first?.id;
}

/** The sources of the item, and the modifiers of the source sorted by `sortStat`. */
function useModifierEntries(input: ModifierEntriesInput): ModifierEntries {
  const { game, itemId, crafted, availableItemAffixes, chosen, sortStat } = input;
  const [available, setAvailable] = useState<readonly AffixSource[]>();
  const sources = useMemo(
    () => modifierSources(game, available ?? [], crafted),
    [available, crafted, game],
  );
  // Until the sources load, the whole pool lists them.
  const source = shownSource(available, chosen, sources);
  const query = useMemo(() => sourceQuery(source), [source]);
  const loaded = useAffixGroups({ availableItemAffixes, itemId, query, revision: NO_REVISION });
  if (available === undefined && loaded.last !== undefined) {
    setAvailable(loaded.last.sources);
  }
  const { entries, error } = useSortedEntries({ itemId, pool: loaded.pool, sortStat, source });
  return { entries, error: loaded.error || error, source, sources };
}

export { useModifierEntries };
