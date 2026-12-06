// Inline handlers are idiomatic React; DOM events are mutable types.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ITEM_RANK_STATS, ITEM_RANK_STAT_LABELS } from "./unique-items";
import type { ItemRankStat } from "../../../backend/types";
import type { JSX } from "react";

interface UniqueRankBarProps {
  readonly enabled: boolean;
  readonly stat: ItemRankStat;
  readonly hasRankSlot: boolean;
  readonly loading: boolean;
  readonly error: string;
  readonly truncated: boolean;
  readonly evaluatedCount: number;
  readonly totalCandidates: number;
  readonly onToggle: (enabled: boolean) => void;
  readonly onStatChange: (stat: ItemRankStat) => void;
}

/**
 * Opt-in impact ranking toggle, metric selector, and loading/error/truncation status for uniques.
 */
function UniqueRankBar({
  enabled,
  stat,
  hasRankSlot,
  loading,
  error,
  truncated,
  evaluatedCount,
  totalCandidates,
  onToggle,
  onStatChange,
}: UniqueRankBarProps): JSX.Element {
  return (
    <div className="form-row">
      <label className="craft-checkbox">
        <input
          type="checkbox"
          aria-label="Rank uniques by impact"
          checked={enabled}
          onChange={(event) => {
            onToggle(event.target.checked);
          }}
        />
        Rank by impact
      </label>
      {enabled && (
        <select
          aria-label="Unique rank stat"
          value={stat}
          onChange={(event) => {
            const next = ITEM_RANK_STATS.find((entry) => entry === event.target.value);
            if (next !== undefined) {
              onStatChange(next);
            }
          }}
        >
          {ITEM_RANK_STATS.map((entry) => (
            <option key={entry} value={entry}>
              {ITEM_RANK_STAT_LABELS[entry]}
            </option>
          ))}
        </select>
      )}
      {enabled && !hasRankSlot && (
        <span className="muted" role="status">
          Select a target equipment slot to rank uniques by impact.
        </span>
      )}
      {enabled && loading && (
        <span className="muted" role="status">
          Ranking uniques...
        </span>
      )}
      {enabled && error !== "" && (
        <span className="error" role="alert">
          {error}
        </span>
      )}
      {enabled && !loading && error === "" && truncated && (
        <span className="muted" role="status">
          Ranked top {evaluatedCount} of {totalCandidates} matching uniques. Refine search to rank
          others.
        </span>
      )}
    </div>
  );
}

export { UniqueRankBar };
