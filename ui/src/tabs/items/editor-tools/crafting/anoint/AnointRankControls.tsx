// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly ranking state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ANOINT_RANK_STATS, ANOINT_STAT_LABELS } from "./use-anoint-ranking";
import type { AnointRankState } from "./use-anoint-ranking";
import type { JSX } from "react";
import type { PowerStat } from "../../../../../backend/types";

interface AnointRankControlsProps {
  readonly enabled: boolean;
  readonly stat: PowerStat;
  readonly disabled: boolean;
  readonly ranking: AnointRankState;
  readonly onToggle: (checked: boolean) => void;
  readonly onStatChange: (stat: PowerStat) => void;
}

/** Opt-in impact ranking toggle, metric selector, and status indicator for `AnointPicker`. */
function AnointRankControls({
  enabled,
  stat,
  disabled,
  ranking,
  onToggle,
  onStatChange,
}: AnointRankControlsProps): JSX.Element {
  return (
    <div className="craft-row">
      <label className="craft-checkbox">
        <input
          type="checkbox"
          aria-label="Rank anoints by impact"
          checked={enabled}
          disabled={disabled}
          onChange={(event) => {
            onToggle(event.target.checked);
          }}
        />
        Rank by impact
      </label>
      {enabled && (
        <select
          aria-label="Anoint rank stat"
          value={stat}
          disabled={disabled}
          onChange={(event) => {
            const next = ANOINT_RANK_STATS.find((entry) => entry === event.target.value);
            if (next !== undefined) {
              onStatChange(next);
            }
          }}
        >
          {ANOINT_RANK_STATS.map((entry) => (
            <option key={entry} value={entry}>
              {ANOINT_STAT_LABELS[entry]}
            </option>
          ))}
        </select>
      )}
      {enabled && ranking.loading && (
        <span className="muted" role="status">
          Ranking anoints...
        </span>
      )}
      {enabled && ranking.error !== "" && (
        <span className="error" role="alert">
          {ranking.error}
        </span>
      )}
    </div>
  );
}

export { AnointRankControls };
