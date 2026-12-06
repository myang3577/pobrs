// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { RANK_STAT_LABELS, filterRanked, formatCompact, rankInput } from "./format-rank";
import type { RankOptions, SupportRanker } from "./format-rank";
import type { GemFilter } from "../gem-filters";
import type { JSX } from "react";
import { RankedSupportRow } from "./RankedSupportRow";
import type { SupportRankEntry } from "../../../backend/types";
import { useMemo } from "react";
import { useSupportRanking } from "./use-support-ranking";

const MAX_SHOWN = 100;

interface RankedSupportListProps {
  readonly ranker: SupportRanker;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly options: RankOptions;
  readonly filter: GemFilter;
  /** Whether a ranked support is being added. */
  readonly adding: boolean;
  /** Adds the support to the group at the level and quality of its evaluation. */
  readonly onAdd: (entry: SupportRankEntry) => void;
}

/** The compatible supports of a group by their change of the selected stat. */
function RankedSupportList({
  ranker,
  groupIndex,
  groupTitle,
  options,
  filter,
  adding,
  onAdd,
}: RankedSupportListProps): JSX.Element {
  const ranking = useSupportRanking(ranker, rankInput(groupIndex, options));
  const { result } = ranking;
  const shown = useMemo(
    () =>
      filterRanked(result?.entries ?? [], filter, { game: ranker.game, special: options.special }),
    [filter, options.special, ranker.game, result],
  );
  const showRelative = result !== undefined && result.baseline_value > 0;
  return (
    <>
      {ranking.loading && (
        <p className="muted" role="status">
          Ranking supports…
        </p>
      )}
      {ranking.error !== "" && <p role="alert">Ranking failed: {ranking.error}</p>}
      {result !== undefined && (
        <p className="muted">
          Baseline {RANK_STAT_LABELS[result.stat]}: {formatCompact(result.baseline_value)}
        </p>
      )}
      {result !== undefined && shown.length === 0 && <p className="muted">No matching supports.</p>}
      <ul className="gem-list" aria-label={`Ranked supports for ${groupTitle}`}>
        {shown.slice(0, MAX_SHOWN).map((entry) => (
          <RankedSupportRow
            key={entry.skill_id}
            entry={entry}
            showRelative={showRelative}
            adding={adding}
            onAdd={onAdd}
          />
        ))}
      </ul>
      {shown.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {shown.length} supports. Refine the search.
        </p>
      )}
    </>
  );
}

export { RankedSupportList };
