// The gems of the gem combobox and their order (`GemSelectControl:BuildList` and `SortGemList`).

// Gems and maps are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemOption, GemRankEntry } from "../../../../backend/types";
import { NO_MATCH, isListed, searchRank } from "./gem-search";
import type { GemVisibility } from "./gem-search";

/** The tag of the gems that the `A` or `S` button of the combobox shows (`sortGemsBy`). */
type GemKindTag = "grants_active_skill" | "support";

/** The fields of a gem that the list reads. */
type ListGem = Pick<GemOption, "gem_id" | "name" | "tags">;

/** The stat changes that sort the list, by gem id (`sortCache`). */
interface GemSort {
  readonly entries: ReadonlyMap<string, GemRankEntry>;
  /** Sort gems by DPS of the Gem Options. Without it, the gems after the supports sort by name. */
  readonly byDps: boolean;
}

/** The mark of a gem in the list: a check mark for a support, `+` for a global effect. */
interface GemMark {
  readonly kind: "check" | "plus";
  readonly direction: "negative" | "neutral" | "positive";
}

const NO_CHANGE = 0;

/** A sort without stat changes: by name. */
const NAME_SORT: GemSort = { byDps: false, entries: new Map() };

/**
 * The gems that the combobox offers (`PopulateGemList` and `FilterSupport`): no imbued-only gem,
 * the gems that the Gem Options list, and the gems with the tag of the `A` or `S` button.
 */
function offeredGems(
  gems: readonly GemOption[],
  kind: GemKindTag | undefined,
  visibility: GemVisibility,
): readonly GemOption[] {
  return gems.filter(
    (gem) =>
      gem.listing !== "imbued" &&
      isListed(gem, visibility) &&
      (kind === undefined || gem.tags.includes(kind)),
  );
}

function canSupport(gem: ListGem, sort: GemSort): boolean {
  return sort.entries.get(gem.gem_id)?.is_support === true;
}

/** The stat change of choosing `gem`. A gem without one does not change the stat. */
function deltaOf(gem: ListGem, sort: GemSort): number {
  return sort.entries.get(gem.gem_id)?.delta ?? NO_CHANGE;
}

/** The byte order of two names, as the `<` of Lua. */
function compareNames(left: string, right: string): number {
  return Number(left > right) - Number(left < right);
}

/**
 * The order of `SortGemList`: the supports that can support the group first, then by stat change
 * when sorting by DPS, then by name.
 */
function compareGems(left: ListGem, right: ListGem, sort: GemSort): number {
  const supports = Number(canSupport(right, sort)) - Number(canSupport(left, sort));
  if (supports !== NO_CHANGE) {
    return supports;
  }
  const deltas = deltaOf(right, sort) - deltaOf(left, sort);
  if (sort.byDps && deltas !== NO_CHANGE) {
    return deltas;
  }
  return compareNames(left.name, right.name);
}

/**
 * The gems that the search finds: the best search match first, and each match in the order of
 * `sort`. An empty search lists every gem.
 */
function orderGems<TGem extends ListGem>(
  gems: readonly TGem[],
  query: string,
  sort: GemSort,
): readonly TGem[] {
  return gems
    .map((gem) => ({ gem, rank: searchRank(gem, query) }))
    .filter(({ rank }) => rank < NO_MATCH)
    .toSorted((left, right) => left.rank - right.rank || compareGems(left.gem, right.gem, sort))
    .map(({ gem }) => gem);
}

/** A support that can support the group has a check mark. A global effect has a plus. */
function markKind(entry: GemRankEntry): GemMark["kind"] {
  if (entry.is_support) {
    return "check";
  }
  return "plus";
}

/** The mark of `gem`, once its stat change is known. */
function gemMark(gem: ListGem, sort: GemSort): GemMark | undefined {
  const entry = sort.entries.get(gem.gem_id);
  if (entry === undefined || entry.delta === null) {
    return undefined;
  }
  const kind = markKind(entry);
  if (entry.delta > NO_CHANGE) {
    return { direction: "positive", kind };
  }
  if (entry.delta < NO_CHANGE) {
    return { direction: "negative", kind };
  }
  return { direction: "neutral", kind };
}

export { NAME_SORT, gemMark, offeredGems, orderGems };
export type { GemKindTag, GemMark, GemSort };
