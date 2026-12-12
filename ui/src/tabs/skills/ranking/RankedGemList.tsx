// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemRanker, RankOptions } from "./format-rank";
import { RANK_STAT_LABELS, filterRanked, formatCompact, rankInput } from "./format-rank";
import type { GemFilter } from "../picker/gem-filters";
import type { GemRankEntry } from "../../../backend/types";
import type { GemSortField } from "../../../backend/types/gems";
import type { JSX } from "react";
import { RankedGemRow } from "./RankedGemRow";
import { useGemRanking } from "./use-gem-ranking";
import { useMemo } from "react";

const MAX_SHOWN = 100;

interface RankedGemListProps {
  readonly ranker: GemRanker;
  readonly groupIndex: number;
  readonly groupTitle: string;
  /** The sort field of the Gem Options. */
  readonly field: GemSortField;
  readonly options: RankOptions;
  readonly filter: GemFilter;
  /** Gem IDs that the Gem Options hide. */
  readonly hidden: ReadonlySet<string>;
  /** Whether a ranked gem is being added. */
  readonly adding: boolean;
  /** Adds the gem to the group at the level and quality of its evaluation. */
  readonly onAdd: (entry: GemRankEntry) => void;
}

/** The gems that can change the selected stat of a group, by their change. */
function RankedGemList({
  ranker,
  groupIndex,
  groupTitle,
  field,
  options,
  filter,
  hidden,
  adding,
  onAdd,
}: RankedGemListProps): JSX.Element {
  const ranking = useGemRanking(ranker, rankInput(groupIndex, field, options));
  const { result } = ranking;
  const shown = useMemo(
    () =>
      filterRanked(result?.entries ?? [], filter, {
        game: ranker.game,
        hidden,
        special: options.special,
      }),
    [filter, hidden, options.special, ranker.game, result],
  );
  const showRelative = result !== undefined && result.baseline_value > 0;
  return (
    <>
      {ranking.loading && (
        <p className="muted" role="status">
          Ranking gems…
        </p>
      )}
      {ranking.error !== "" && <p role="alert">Ranking failed: {ranking.error}</p>}
      {result !== undefined && (
        <p className="muted">
          Baseline {RANK_STAT_LABELS[result.stat]}: {formatCompact(result.baseline_value)}
        </p>
      )}
      {result !== undefined && shown.length === 0 && <p className="muted">No matching gems.</p>}
      <ul className="gem-list" aria-label={`Ranked gems for ${groupTitle}`}>
        {shown.slice(0, MAX_SHOWN).map((entry) => (
          <RankedGemRow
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
          Showing {MAX_SHOWN} of {shown.length} gems. Refine the search.
        </p>
      )}
    </>
  );
}

export { RankedGemList };
