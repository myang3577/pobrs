import type { GemKindTag, GemSort } from "./gem-list";
import type { GemOption, RankGemsInput } from "../../../../backend/types";
import { offeredGems, orderGems } from "./gem-list";
import type { GameList } from "../../../use-game-list";
import type { GemRanker } from "../../ranking/format-rank";
import { rankInput } from "../../ranking/format-rank";
import { useGemRanking } from "../../ranking/use-gem-ranking";
import { useMemo } from "react";

interface GemSelectListInput {
  readonly gems: GameList<GemOption>;
  readonly ranker: GemRanker;
  readonly groupIndex: number;
  /** The gem slot. The gem count of the group is the slot after the last gem. */
  readonly gemIndex: number;
  /** Whether the list is open. A closed list requests no ranking. */
  readonly open: boolean;
  readonly kind: GemKindTag | undefined;
  readonly query: string;
}

interface GemSelectList {
  /** The gems that the search finds, in the order of the sort. */
  readonly list: readonly GemOption[];
  readonly sort: GemSort;
  /** Whether the stat changes of the gems still load (`Sorting`). */
  readonly sorting: boolean;
}

/** The ranking request of an open list. */
function openRequest(input: GemSelectListInput): RankGemsInput | undefined {
  if (!input.open) {
    return undefined;
  }
  const field = input.ranker.visibility.options.sort_gems_by_dps_field;
  return rankInput(input.groupIndex, input.gemIndex, field);
}

/**
 * The gems of an open gem combobox (`GemSelectControl:BuildList`). Upstream calculates the stat
 * change of each gem that can matter when the list opens (`UpdateSortCache`), so the open list
 * requests the ranking of its gem slot. The gems keep their name order until it loads.
 */
function useGemSelectList(input: GemSelectListInput): GemSelectList {
  const { gems, kind, query, ranker } = input;
  const byDps = ranker.visibility.options.sort_gems_by_dps;
  const ranking = useGemRanking(ranker, openRequest(input));
  const { result } = ranking;
  const sort = useMemo<GemSort>(
    () => ({ byDps, entries: new Map(result?.entries.map((entry) => [entry.gem_id, entry])) }),
    [byDps, result],
  );
  const offered = useMemo(
    () => offeredGems(gems.items, kind, ranker.visibility),
    [gems.items, kind, ranker.visibility],
  );
  const list = useMemo(() => orderGems(offered, query, sort), [offered, query, sort]);
  return { list, sort, sorting: ranking.loading };
}

export { useGemSelectList };
export type { GemSelectList };
