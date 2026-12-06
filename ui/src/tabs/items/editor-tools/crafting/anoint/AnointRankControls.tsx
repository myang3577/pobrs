// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly ranking state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ANOINT_RANK_STATS } from "./use-anoint-ranking";
import type { AnointRankSettings } from "./anoint-rank-settings";
import type { AnointRankState } from "./use-anoint-ranking";
import type { JSX } from "react";
import { POWER_STAT_LABELS } from "../../../../../tree/overlay/power-report";

interface AnointRankControlsProps {
  readonly settings: AnointRankSettings;
  readonly disabled: boolean;
  readonly ranking: AnointRankState;
  readonly onChange: (settings: AnointRankSettings) => void;
}

/** Opt-in impact ranking toggle, metric selector, and status indicator for `AnointPicker`. */
function AnointRankControls({
  settings,
  disabled,
  ranking,
  onChange,
}: AnointRankControlsProps): JSX.Element {
  const { enabled, stat } = settings;
  return (
    <div className="craft-row">
      <label className="craft-checkbox">
        <input
          type="checkbox"
          aria-label="Rank anoints by impact"
          checked={enabled}
          disabled={disabled}
          onChange={(event) => {
            onChange({ ...settings, enabled: event.target.checked });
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
              onChange({ ...settings, stat: next });
            }
          }}
        >
          {ANOINT_RANK_STATS.map((entry) => (
            <option key={entry} value={entry}>
              {POWER_STAT_LABELS[entry]}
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
